//! When this copy looks for updates, downloads them and installs them.
//! `fennec-update` decides what may be installed.
//!
//! Nothing here runs while a sim is connected, and nothing the widgets do waits
//! for it. A check happens at start and every four hours. What it finds waits
//! until the next start, which asks the feed again and then restarts into it.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, ensure};
use fennec_update::{Config, Confirmed, Error, Then, Updater, Version};
use serde::Deserialize;

use crate::sim::Sim;
use crate::versioned;

/// The shipped default settings.
pub const DEFAULT: &str = include_str!("../../../data/updates.toml");

/// The settings file's name in the settings folder.
pub const FILE: &str = "updates.toml";

/// The settings format this build reads.
pub const VERSION: i64 = 1;

/// How long after one automatic check the next one is due.
const EVERY: Duration = Duration::from_secs(4 * 60 * 60);

/// How long a sim has to have been gone. It can disconnect for a moment while
/// it changes sessions.
const SETTLE: Duration = Duration::from_secs(30);

/// Whether the settings file in `text` turns automatic checks on.
pub fn parse(text: &str) -> Result<bool, versioned::Error> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct File {
        #[serde(rename = "version")]
        _version: i64,
        automatic: bool,
    }
    Ok(versioned::parse::<File>(text, VERSION)?.automatic)
}

/// Saves whether checks are automatic in the settings file at `path`.
pub fn save(path: &Path, automatic: bool) -> io::Result<()> {
    let line = |on| format!("\nautomatic = {on}\n");
    fs::write(path, DEFAULT.replace(&line(true), &line(automatic)))
}

/// What `packaging/pack.mjs` puts beside the app: where its updates come from,
/// and whose approvals to believe.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Source {
    feed: url::Url,
    /// The signed root, exactly as it was signed.
    root: String,
}

/// The name of the file that holds a [`Source`].
const SOURCE: &str = "update-feed.json";

/// How the copy whose program is `exe` updates itself, keeping what it needs in
/// `folder`, this app's in `%LOCALAPPDATA%`. An error says why it can't.
pub fn find(exe: &Path, folder: &Path) -> Result<Config> {
    let current = exe.parent().context("the app has no folder")?;
    let install = current.parent().context("the app's folder has no parent")?;
    ensure!(
        install.join("Update.exe").is_file(),
        "it wasn't installed, or unpacked from the ZIP"
    );
    let source = match fs::read(current.join(SOURCE)) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            anyhow::bail!("this build has no update feed")
        }
        read => read.with_context(|| format!("reading {SOURCE}"))?,
    };
    let source: Source = serde_json::from_slice(&source).with_context(|| format!("in {SOURCE}"))?;
    let updates = folder.join("updates");
    Ok(Config {
        root: source.root.into_bytes(),
        metadata: source.feed.join("metadata/")?,
        targets: source.feed.join("targets/")?,
        installed: installed(&current.join("sq.version"))?,
        trust: updates.join("trust"),
        staging: updates.join("staged"),
        attempt: updates.join("attempt"),
        install: install.to_owned(),
        log: folder.join("logs").join("update.log"),
    })
}

/// The version Velopack installed, from the manifest it leaves beside the app.
fn installed(manifest: &Path) -> Result<Version> {
    let text =
        fs::read_to_string(manifest).with_context(|| format!("reading {}", manifest.display()))?;
    let version = text
        .split_once("<version>")
        .and_then(|(_, rest)| rest.split_once("</version>"))
        .map(|(version, _)| version.trim())
        .with_context(|| format!("{} has no version", manifest.display()))?;
    Ok(version.parse()?)
}

/// What the app has to do.
#[derive(Debug, PartialEq, Eq)]
pub enum Event {
    /// Exit now: the updater is waiting to install this version and start it.
    Restart(Version),
    /// Tell the driver.
    Notify(String),
}

/// What the tray menu shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// This copy can't update itself.
    Unavailable,
    Idle,
    Checking,
    /// The driver asked for a check, which waits for the session to end.
    Waiting,
}

/// Runs the checks, one at a time, each on a thread of its own.
pub struct Updates {
    /// `None` when this copy can't update itself.
    config: Option<Config>,
    sim: Arc<Sim>,
    /// Whether nothing has been done yet, so that a restart is still part of
    /// starting.
    starting: bool,
    /// When the next automatic check is due. At once, before the first.
    due: Option<Instant>,
    /// Whether the driver asked for a check that hasn't started.
    asked: bool,
    /// The connections counted when `away_since` was set.
    connections: u32,
    /// When the sim was first seen to have gone.
    away_since: Option<Instant>,
    job: Option<Job>,
    /// What the driver hasn't been told, because a session was live.
    untold: Option<String>,
    /// Whether a problem has been shown since the start. The rest are only
    /// logged.
    told_of_problem: bool,
}

struct Job {
    thread: JoinHandle<Report>,
    updater: Arc<Updater>,
    /// Whether the driver asked for it, and is told how it went.
    asked: bool,
    /// Whether the driver asked for it in this run or for the update in an
    /// earlier one, so that it goes on when automatic checks are off.
    requested: bool,
    cancel: Arc<AtomicBool>,
}

/// What a job has to do.
struct Todo {
    /// Install the package that is waiting.
    install: bool,
    /// Look for an update, and download it.
    check: bool,
    /// As in [`Job`].
    requested: bool,
}

/// What a job did.
struct Report {
    /// Why the package that was waiting wasn't installed.
    not_installed: Option<Error>,
    outcome: Result<Done, Error>,
}

enum Done {
    /// The package that was waiting can be handed to the updater.
    Confirmed(Confirmed),
    Staged(Version),
    /// There is nothing to update to.
    UpToDate,
    /// It only had a waiting package to install, and that is no longer approved.
    NotChecked,
}

impl Updates {
    /// `config` as [`find`] gives it. Without one, it never checks or installs.
    pub fn new(config: Option<Config>, sim: Arc<Sim>) -> Self {
        if let Some(config) = &config {
            forget_wanted_once_installed(config);
        }
        Self {
            config,
            sim,
            starting: true,
            due: None,
            asked: false,
            connections: 0,
            away_since: None,
            job: None,
            untold: None,
            told_of_problem: false,
        }
    }

    pub fn status(&self) -> Status {
        match (&self.config, &self.job) {
            (None, _) => Status::Unavailable,
            (_, Some(_)) => Status::Checking,
            _ if self.asked => Status::Waiting,
            _ => Status::Idle,
        }
    }

    /// Checks as soon as no sim is connected, whether or not checks are
    /// automatic.
    pub fn check_now(&mut self) {
        self.asked = self.config.is_some();
    }

    /// Has the driver told `what`, once no session is live.
    pub fn tell(&mut self, what: String) {
        self.untold = Some(what);
    }

    /// Starts what is due and answers what has come of it. Call it a few times
    /// a second, with the time and whether checks are automatic.
    pub fn poll(&mut self, now: Instant, automatic: bool) -> Option<Event> {
        let settled = self.has_settled(now);
        if let Some(job) = &self.job {
            if !automatic && !job.requested {
                job.cancel.store(true, Ordering::SeqCst);
            }
            if job.thread.is_finished()
                && let Some(event) = self.finish(now)
            {
                return Some(event);
            }
        } else {
            self.start_due(now, automatic, settled);
        }
        if self.sim.is_away() {
            return self.untold.take().map(Event::Notify);
        }
        None
    }

    /// Whether no sim is connected, and none has been for a while.
    fn has_settled(&mut self, now: Instant) -> bool {
        let connections = self.sim.connections();
        if connections != self.connections || !self.sim.is_away() {
            self.connections = connections;
            self.away_since = None;
        }
        if !self.sim.is_away() {
            return false;
        }
        let since = *self.away_since.get_or_insert(now);
        connections == 0 || now.duration_since(since) >= SETTLE
    }

    fn start_due(&mut self, now: Instant, automatic: bool, settled: bool) {
        let Some(config) = &self.config else {
            return;
        };
        if self.connections > 0 {
            self.starting = false;
        }
        if !settled {
            return;
        }
        let asked = self.asked;
        // The driver who turned automatic checks off may still have asked for
        // the version that is waiting.
        let starting = std::mem::take(&mut self.starting);
        let updater = Updater::new(config.clone());
        let waiting = updater.staged().filter(|_| starting);
        let wanted = waiting.is_some() && read_wanted(config) == waiting;
        let install = wanted || automatic && waiting.is_some();
        let check = asked || automatic && self.due.is_none_or(|due| now >= due);
        if !install && !check {
            return;
        }
        if asked {
            self.asked = false;
            // Asking is how a driver tries again after a failure.
            if let Err(e) = updater.try_again() {
                eprintln!("fennec-overlays: {e}");
            }
        }

        let cancel = Arc::new(AtomicBool::new(false));
        let (cancelled, sim, connections) = (cancel.clone(), self.sim.clone(), self.connections);
        let updater = Arc::new(updater.stopping_when(move || {
            cancelled.load(Ordering::SeqCst) || !sim.is_away() || sim.connections() != connections
        }));
        let config = config.clone();
        let requested = asked || wanted;
        let todo = Todo {
            install,
            check,
            requested,
        };
        let worker = updater.clone();
        let thread = std::thread::Builder::new()
            .name("fennec-updates".into())
            .spawn(move || work(&worker, &config, &todo));
        match thread {
            Ok(thread) => {
                self.job = Some(Job {
                    thread,
                    updater,
                    asked,
                    requested,
                    cancel,
                });
            }
            Err(e) => {
                eprintln!("fennec-overlays: starting an update check: {e}");
                self.due = Some(now + EVERY);
            }
        }
    }

    /// Takes in what the finished job did.
    fn finish(&mut self, now: Instant) -> Option<Event> {
        let job = self.job.take()?;
        let Ok(report) = job.thread.join() else {
            eprintln!("fennec-overlays: the update check panicked");
            self.due = Some(now + EVERY);
            return None;
        };
        if let Some(e) = &report.not_installed {
            log("the update that was waiting wasn't installed", e);
            self.tell_of_problem(match e {
                Error::TriedBefore(version) => format!(
                    "Version {version} couldn't be installed. Choose Check for updates to try \
                     again at the next start."
                ),
                Error::Changed { .. } => REFUSED.to_owned(),
                _ => NOT_INSTALLED.to_owned(),
            });
        }
        if !matches!(report.outcome, Err(Error::Stopped)) {
            self.due = Some(now + EVERY);
        }
        match report.outcome {
            // This is as late as it can be, so that a session, **Quit** or
            // turning automatic checks off still stops it until now.
            Ok(Done::Confirmed(package)) => match job.updater.hand_over(package) {
                Ok(version) => return Some(Event::Restart(version)),
                Err(Error::Stopped) => {
                    eprintln!("fennec-overlays: the update waits for another start");
                }
                Err(e) => {
                    log("the update that was waiting wasn't installed", &e);
                    self.tell_of_problem(NOT_INSTALLED.to_owned());
                }
            },
            Ok(Done::Staged(version)) => {
                eprintln!(
                    "fennec-overlays: version {version} is ready, and installs at the next start"
                );
                if job.asked {
                    self.untold = Some(format!(
                        "Version {version} is ready. It installs the next time Fennec Overlays \
                         starts."
                    ));
                }
            }
            Ok(Done::UpToDate) => {
                eprintln!("fennec-overlays: there is no update");
                if job.asked {
                    self.untold = Some("You have the newest version.".to_owned());
                }
            }
            Ok(Done::NotChecked) => {}
            Err(Error::Stopped) => {
                eprintln!("fennec-overlays: the update check was put off");
                self.asked |= job.asked;
            }
            Err(e) => {
                log("the update check failed", &e);
                if e.is_refusal() && job.asked {
                    self.untold = Some(REFUSED.to_owned());
                } else if e.is_refusal() {
                    self.tell_of_problem(REFUSED.to_owned());
                } else if job.asked {
                    self.untold = Some(
                        "Updates couldn't be checked just now. Try again later. The log says why."
                            .to_owned(),
                    );
                }
            }
        }
        None
    }

    fn tell_of_problem(&mut self, what: String) {
        if !std::mem::replace(&mut self.told_of_problem, true) {
            self.untold = Some(what);
        }
    }
}

const NOT_INSTALLED: &str = "An update couldn't be installed. The log says why.";

const REFUSED: &str =
    "An update was refused because it couldn't be verified. Nothing was installed.";

impl Drop for Updates {
    /// Stops what is running, which takes a moment at most.
    fn drop(&mut self) {
        if let Some(job) = self.job.take() {
            job.cancel.store(true, Ordering::SeqCst);
            let _ = job.thread.join();
        }
    }
}

fn work(updater: &Updater, config: &Config, todo: &Todo) -> Report {
    let mut report = Report {
        not_installed: None,
        outcome: Ok(Done::NotChecked),
    };
    let mut check = todo.check;
    if todo.install {
        match updater.confirm(Then::Restart) {
            Ok(Some(package)) => {
                report.outcome = Ok(Done::Confirmed(package));
                return report;
            }
            // What the driver asked for is no longer approved, or isn't what is
            // here. With automatic checks off, nothing else would look again.
            Ok(None) => check |= todo.requested,
            Err(e @ Error::Changed { .. }) => {
                check |= todo.requested;
                report.not_installed = Some(e);
            }
            // Neither gets better by asking again now.
            Err(e @ (Error::Stopped | Error::Unconfirmed(_))) => {
                report.outcome = Err(e);
                return report;
            }
            Err(e) => report.not_installed = Some(e),
        }
    }
    if check {
        report.outcome = updater.stage().and_then(|version| {
            let Some(version) = version else {
                return Ok(Done::UpToDate);
            };
            if todo.requested {
                write_wanted(config, &version)?;
            }
            Ok(Done::Staged(version))
        });
    }
    report
}

/// The file that names the version the driver asked for.
fn wanted_file(config: &Config) -> PathBuf {
    config.attempt.with_file_name("wanted")
}

fn read_wanted(config: &Config) -> Option<Version> {
    fs::read_to_string(wanted_file(config))
        .ok()?
        .trim()
        .parse()
        .ok()
}

fn write_wanted(config: &Config, version: &Version) -> io::Result<()> {
    fs::write(wanted_file(config), version.to_string())
}

/// Forgets what the driver asked for once they have it. If they go back to an
/// older version, they didn't ask for it again.
fn forget_wanted_once_installed(config: &Config) {
    if read_wanted(config).is_some_and(|wanted| wanted <= config.installed)
        && let Err(e) = fs::remove_file(wanted_file(config))
    {
        eprintln!("fennec-overlays: {}: {e}", wanted_file(config).display());
    }
}

/// Logs an error with what caused it, which says what caused that.
fn log(what: &str, error: &Error) {
    match std::error::Error::source(error) {
        Some(cause) => eprintln!("fennec-overlays: {what}: {error}: {cause}"),
        None => eprintln!("fennec-overlays: {what}: {error}"),
    }
}

#[cfg(test)]
mod tests;
