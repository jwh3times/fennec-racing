//! Updates as the app runs them, over HTTP from a feed signed for the test, with
//! a sim that connects when the test says. Time is what the test says too.
//! `packaging/check-update.mjs` does it with the packed app and the real
//! updater.

use fennec_model::Poll;
use fennec_update::Release;
use fennec_update::testing::{Feed, Manner, Server};

use super::*;

const MINUTE: Duration = Duration::from_secs(60);
const HOUR: Duration = Duration::from_secs(60 * 60);
/// How long a sim has to have been gone, as the driver is told.
const A_WHILE: Duration = Duration::from_secs(30);

/// A PC with 0.1.0 installed, whose feed approves nothing yet.
struct Pc {
    folder: tempfile::TempDir,
    feed: Feed,
    server: Server,
    now: Instant,
    /// Whether checks are automatic.
    automatic: bool,
}

impl Drop for Pc {
    fn drop(&mut self) {
        fennec_update::testing::wait_for_updater(&self.folder.path().join("install"));
    }
}

/// The app, running on a [`Pc`].
struct App {
    sim: Arc<Sim>,
    updates: Updates,
}

impl Pc {
    fn new() -> Self {
        let folder = tempfile::TempDir::with_prefix("fennec-updates-").unwrap();
        let mut feed = Feed::open(&folder.path().join("feed"));
        feed.publish();
        let server = Server::start(&folder.path().join("feed"), 0).unwrap();
        let current = folder.path().join("install").join("current");
        fs::create_dir_all(&current).unwrap();
        let source = serde_json::json!({
            "feed": server.url(),
            "root": String::from_utf8(feed.first_root()).unwrap(),
        });
        fs::write(current.join(SOURCE), source.to_string()).unwrap();
        // It stands in for Velopack's updater, and ends at once.
        let windows = PathBuf::from(std::env::var_os("SystemRoot").unwrap());
        fs::copy(
            windows.join("System32").join("hostname.exe"),
            folder.path().join("install").join("Update.exe"),
        )
        .unwrap();
        let pc = Self {
            folder,
            feed,
            server,
            now: Instant::now(),
            automatic: true,
        };
        pc.install("0.1.0");
        pc
    }

    /// Has the installed app be `version`, whichever it was.
    fn install(&self, version: &str) {
        fs::write(
            self.exe().with_file_name("sq.version"),
            format!("<package><metadata><version>{version}</version></metadata></package>"),
        )
        .unwrap();
    }

    /// The same, once the feed approves 0.2.0.
    fn with_update() -> Self {
        let mut pc = Self::new();
        pc.promote("0.2.0");
        pc
    }

    /// The same, once an earlier run has downloaded 0.2.0.
    fn with_update_waiting() -> Self {
        let pc = Self::with_update();
        assert_eq!(pc.run(&mut pc.start()), []);
        assert!(pc.is_staged("0.2.0"));
        pc
    }

    /// The same, when automatic checks are off and the driver asked for it.
    fn with_update_asked_for() -> Self {
        let mut pc = Self::with_update();
        pc.automatic = false;
        let mut app = pc.start();
        app.updates.check_now();
        assert_told(&pc.run(&mut app), "Version 0.2.0 is ready");
        pc
    }

    fn promote(&mut self, version: &str) {
        let release = Release::full(version.parse().unwrap());
        let built = self.folder.path().join(release.file_name());
        fs::write(&built, [7; 200_000]).unwrap();
        self.feed.promote(&built, &release);
        self.feed.publish();
    }

    fn exe(&self) -> PathBuf {
        self.folder
            .path()
            .join(r"install\current\fennec-overlays.exe")
    }

    /// Starts the app, which hasn't looked for a sim yet.
    fn launch(&self) -> App {
        let sim = Arc::new(Sim::default());
        let config = find(&self.exe(), &self.folder.path().join("local")).unwrap();
        App {
            updates: Updates::new(Some(config), sim.clone()),
            sim,
        }
    }

    /// Starts the app with no sim running.
    fn start(&self) -> App {
        let app = self.launch();
        app.sim.heard(Poll::Disconnected);
        app
    }

    /// Lets the app do what is due now, to the end.
    fn run(&self, app: &mut App) -> Vec<Event> {
        let mut events = Vec::new();
        loop {
            events.extend(app.updates.poll(self.now, self.automatic));
            if app.updates.job.is_none() {
                // What is left to tell comes with the next look.
                events.extend(app.updates.poll(self.now, self.automatic));
                return events;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Lets the app do what is due now up to where it has only to take in how
    /// that went, which it does at its next look.
    fn run_to_the_last_look(&self, app: &mut App) {
        assert_eq!(app.updates.poll(self.now, self.automatic), None);
        while !app.updates.job.as_ref().unwrap().thread.is_finished() {
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn staged(&self, version: &str) -> PathBuf {
        let name = Release::full(version.parse().unwrap()).file_name();
        self.folder.path().join(r"local\updates\staged").join(name)
    }

    /// Lets the app start what is due now, and waits until it is half-way
    /// through downloading a package.
    fn run_into_a_stall(&self, app: &mut App) {
        self.server.now(Manner::Stalls);
        let started = Instant::now();
        while !self.server.requests().iter().any(|r| r.contains("nupkg")) {
            assert!(started.elapsed() < MINUTE, "it never asked for the package");
            assert_eq!(app.updates.poll(self.now, self.automatic), None);
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn is_staged(&self, version: &str) -> bool {
        self.staged(version).exists()
    }

    fn requests(&self) -> usize {
        self.server.requests().len()
    }
}

fn restart(version: &str) -> Vec<Event> {
    vec![Event::Restart(version.parse().unwrap())]
}

#[track_caller]
fn assert_told(events: &[Event], expected: &str) {
    match events {
        [Event::Notify(text)] => assert!(text.contains(expected), "{text}"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_restart_leaves_no_updater_folder() {
    let pc = Pc::with_update_waiting();
    let folder = pc.folder.path().to_owned();
    assert_eq!(pc.run(&mut pc.start()), restart("0.2.0"));
    drop(pc);
    assert!(
        !folder.exists(),
        "the stand-in updater outlived its fixture"
    );
}

#[test]
fn an_update_is_downloaded_silently_and_installed_at_the_next_start() {
    let pc = Pc::with_update();

    let mut app = pc.start();
    assert_eq!(pc.run(&mut app), [], "it downloads without a word");
    assert!(pc.is_staged("0.2.0"));
    drop(app);

    assert_eq!(pc.run(&mut pc.start()), restart("0.2.0"));
}

/// The first look can come before the sim has been looked for.
#[test]
fn an_update_is_still_installed_when_the_sim_is_looked_for_late() {
    let pc = Pc::with_update_waiting();
    let mut app = pc.launch();
    assert_eq!(pc.run(&mut app), []);

    app.sim.heard(Poll::Disconnected);

    assert_eq!(pc.run(&mut app), restart("0.2.0"));
}

#[test]
fn it_checks_again_every_four_hours() {
    let mut pc = Pc::new();
    let mut app = pc.start();
    pc.run(&mut app);
    let after_start = pc.requests();
    assert!(after_start > 0, "it checks at start");

    pc.promote("0.2.0");
    pc.now += 4 * HOUR - MINUTE;
    pc.run(&mut app);
    assert_eq!(pc.requests(), after_start, "too early");

    pc.now += MINUTE;
    assert_eq!(pc.run(&mut app), [], "and never restarts by itself");
    assert!(pc.is_staged("0.2.0"));
}

#[test]
fn it_asks_nothing_during_a_session_or_before_it_knows_there_is_none() {
    let mut pc = Pc::with_update_waiting();
    let before = pc.requests();
    let mut app = pc.launch();
    assert_eq!(pc.run(&mut app), []);
    assert_eq!(pc.requests(), before, "it hasn't looked for the sim yet");

    app.sim.heard(Poll::Unchanged);
    pc.now += 10 * HOUR;
    assert_eq!(pc.run(&mut app), []);
    assert_eq!(pc.requests(), before);
}

/// Restarting is part of starting, not of a session ending.
#[test]
fn an_update_waits_for_another_start_when_the_app_starts_during_a_session() {
    let mut pc = Pc::with_update_waiting();
    let mut app = pc.launch();
    app.sim.heard(Poll::Unchanged);
    pc.run(&mut app);
    app.sim.heard(Poll::Disconnected);
    pc.now += HOUR;
    pc.run(&mut app);
    pc.now += HOUR;
    assert_eq!(pc.run(&mut app), []);
    drop(app);

    assert_eq!(pc.run(&mut pc.start()), restart("0.2.0"));
}

#[test]
fn a_session_stops_a_download_which_goes_on_once_it_has_been_over_a_while() {
    let mut pc = Pc::with_update();
    let mut app = pc.start();
    pc.run_into_a_stall(&mut app);

    app.sim.heard(Poll::Unchanged);
    assert_eq!(pc.run(&mut app), []);
    assert!(!pc.is_staged("0.2.0"));
    pc.server.now(Manner::Serves);
    let before = pc.requests();

    app.sim.heard(Poll::Disconnected);
    pc.run(&mut app);
    pc.now += A_WHILE - Duration::from_secs(1);
    pc.run(&mut app);
    assert_eq!(pc.requests(), before, "it may only be changing sessions");
    pc.now += Duration::from_secs(1);
    pc.run(&mut app);
    assert!(pc.is_staged("0.2.0"));
}

/// A connection too short to be seen between two looks.
#[test]
fn a_session_that_came_and_went_still_stops_a_download() {
    let pc = Pc::with_update();
    let mut app = pc.start();
    pc.run_into_a_stall(&mut app);

    app.sim.heard(Poll::Unchanged);
    app.sim.heard(Poll::Disconnected);

    assert_eq!(pc.run(&mut app), []);
    assert!(!pc.is_staged("0.2.0"));
}

/// The same, with no download to stop when it happens.
#[test]
fn a_check_waits_a_while_after_a_session_that_came_and_went() {
    let mut pc = Pc::new();
    let mut app = pc.start();
    pc.run(&mut app);
    let before = pc.requests();
    pc.now += 4 * HOUR;

    app.sim.heard(Poll::Unchanged);
    app.sim.heard(Poll::Disconnected);

    pc.run(&mut app);
    assert_eq!(pc.requests(), before, "it may only be changing sessions");
    pc.promote("0.2.0");
    pc.now += A_WHILE;
    pc.run(&mut app);
    assert!(pc.is_staged("0.2.0"));
}

#[test]
fn a_check_the_driver_asked_for_goes_on_after_a_session_stops_it() {
    let mut pc = Pc::with_update();
    pc.automatic = false;
    let mut app = pc.start();
    app.updates.check_now();
    pc.run_into_a_stall(&mut app);

    app.sim.heard(Poll::Unchanged);
    assert_eq!(pc.run(&mut app), []);
    assert_eq!(app.updates.status(), Status::Waiting);
    pc.server.now(Manner::Serves);

    app.sim.heard(Poll::Disconnected);
    pc.run(&mut app);
    pc.now += A_WHILE;
    assert_told(&pc.run(&mut app), "Version 0.2.0 is ready");
}

#[test]
fn with_automatic_checks_off_it_only_checks_when_asked() {
    let mut pc = Pc::with_update();
    pc.automatic = false;
    let mut app = pc.start();
    pc.run(&mut app);
    pc.now += 10 * HOUR;
    pc.run(&mut app);
    assert_eq!(pc.requests(), 0);

    app.updates.check_now();
    assert_told(&pc.run(&mut app), "Version 0.2.0 is ready");
    drop(app);

    assert_eq!(pc.run(&mut pc.start()), restart("0.2.0"), "they asked");
}

#[test]
fn an_update_nobody_asked_for_is_left_alone_once_automatic_checks_are_off() {
    let mut pc = Pc::with_update_waiting();
    let before = pc.requests();
    pc.automatic = false;

    let mut app = pc.start();
    assert_eq!(app.updates.poll(pc.now, pc.automatic), None);

    assert_eq!(app.updates.status(), Status::Idle, "it started something");
    assert_eq!(pc.requests(), before);
}

/// Asking for one version isn't asking for the next.
#[test]
fn an_update_found_by_itself_after_the_one_asked_for_is_left_alone_too() {
    let mut pc = Pc::with_update();
    pc.automatic = false;
    let mut app = pc.start();
    app.updates.check_now();
    assert_told(&pc.run(&mut app), "Version 0.2.0 is ready");
    pc.promote("0.3.0");
    pc.automatic = true;
    pc.now += 4 * HOUR;
    assert_eq!(pc.run(&mut app), []);
    assert!(pc.is_staged("0.3.0"));
    drop(app);

    pc.automatic = false;

    assert_eq!(pc.run(&mut pc.start()), []);
}

#[test]
fn turning_automatic_checks_off_stops_one_that_is_running() {
    let mut pc = Pc::with_update();
    let mut app = pc.start();
    pc.run_into_a_stall(&mut app);

    pc.automatic = false;

    assert_eq!(pc.run(&mut app), []);
    assert!(!pc.is_staged("0.2.0"));
}

#[test]
fn a_check_asked_for_during_a_session_waits_until_it_ends() {
    let mut pc = Pc::new();
    let mut app = pc.launch();
    app.sim.heard(Poll::Unchanged);
    app.updates.check_now();
    assert_eq!(pc.run(&mut app), []);
    assert_eq!(app.updates.status(), Status::Waiting);
    app.sim.heard(Poll::Disconnected);
    assert_eq!(pc.run(&mut app), []);
    assert_eq!(pc.requests(), 0, "it may only be changing sessions");

    pc.now += A_WHILE;
    assert_told(&pc.run(&mut app), "newest version");
    assert_eq!(app.updates.status(), Status::Idle);
}

#[test]
fn a_driver_who_asked_is_told_what_went_wrong() {
    let pc = Pc::with_update();
    let mut app = pc.start();
    pc.server.now(Manner::HangsUp);
    assert_eq!(pc.run(&mut app), [], "nobody asked");

    app.updates.check_now();
    assert_told(&pc.run(&mut app), "couldn't be checked");
}

#[test]
fn an_update_waits_while_the_feed_cannot_be_reached() {
    let pc = Pc::with_update_waiting();
    pc.server.now(Manner::HangsUp);
    assert_eq!(pc.run(&mut pc.start()), []);

    pc.server.now(Manner::Serves);
    assert_eq!(pc.run(&mut pc.start()), restart("0.2.0"));
}

/// As when the menu is open, which holds up the next look, and the driver
/// chooses **Quit** there.
#[test]
fn quitting_just_before_the_restart_installs_nothing() {
    let pc = Pc::with_update_waiting();
    let mut app = pc.start();
    pc.run_to_the_last_look(&mut app);
    drop(app);

    // It would say so if it had been handed over before.
    assert_eq!(pc.run(&mut pc.start()), restart("0.2.0"));
}

#[test]
fn quitting_does_not_wait_for_a_download() {
    let pc = Pc::with_update();
    let mut app = pc.start();
    pc.run_into_a_stall(&mut app);

    let quit = Instant::now();
    drop(app);

    // The server is quiet for 20 seconds.
    assert!(quit.elapsed() < Duration::from_secs(10));
}

/// Nothing failed, so there is nothing to tell once it is over.
#[test]
fn a_session_that_starts_while_an_update_is_confirmed_is_not_a_failure() {
    let pc = Pc::with_update_waiting();
    let mut app = pc.start();
    assert_eq!(app.updates.poll(pc.now, pc.automatic), None);
    app.sim.heard(Poll::Unchanged);
    assert_eq!(pc.run(&mut app), []);

    app.sim.heard(Poll::Disconnected);
    assert_eq!(pc.run(&mut app), []);
}

#[test]
fn what_happens_just_before_the_restart_still_stops_it() {
    let mut pc = Pc::with_update_waiting();
    let mut app = pc.start();
    pc.run_to_the_last_look(&mut app);
    app.sim.heard(Poll::Unchanged);
    assert_eq!(pc.run(&mut app), [], "a session started");
    drop(app);

    let mut app = pc.start();
    pc.run_to_the_last_look(&mut app);
    pc.automatic = false;
    assert_eq!(pc.run(&mut app), [], "automatic checks were turned off");
}

/// A driver with automatic checks off has nothing else to put it right.
#[test]
fn an_update_the_driver_asked_for_gives_way_to_a_newer_one() {
    let mut pc = Pc::with_update_asked_for();
    pc.promote("0.3.0");

    assert_eq!(pc.run(&mut pc.start()), []);
    assert!(!pc.is_staged("0.2.0"));

    assert_eq!(pc.run(&mut pc.start()), restart("0.3.0"));
}

#[test]
fn an_update_the_driver_asked_for_is_fetched_again_if_it_changed() {
    let pc = Pc::with_update_asked_for();
    fs::write(pc.staged("0.2.0"), b"bad").unwrap();

    assert_told(&pc.run(&mut pc.start()), "couldn't be verified");

    assert_eq!(pc.run(&mut pc.start()), restart("0.2.0"));
}

#[test]
fn a_withdrawn_update_is_not_installed() {
    let mut pc = Pc::with_update_waiting();
    let name = Release::full("0.2.0".parse().unwrap()).file_name();
    pc.feed.withdraw(&name);
    pc.feed.publish();

    assert_eq!(pc.run(&mut pc.start()), []);
    assert!(!pc.is_staged("0.2.0"));
}

/// Taking the feed's `timestamp.json` down stops every install at once, what
/// was downloaded before included, and putting it back lets them go on.
#[test]
fn a_suspended_feed_installs_nothing_until_it_is_back() {
    let pc = Pc::with_update_waiting();
    let current = pc.feed.metadata().join("timestamp.json");
    let timestamp = fs::read(&current).unwrap();
    fs::remove_file(&current).unwrap();

    assert_eq!(pc.run(&mut pc.start()), [], "and the driver isn't bothered");
    assert!(pc.is_staged("0.2.0"));

    fs::write(&current, timestamp).unwrap();
    assert_eq!(pc.run(&mut pc.start()), restart("0.2.0"));
}

#[test]
fn what_the_driver_has_to_know_waits_for_the_session_to_end() {
    let pc = Pc::new();
    let mut app = pc.launch();
    app.updates.tell("Your layout was kept.".to_owned());
    app.sim.heard(Poll::Unchanged);
    assert_eq!(pc.run(&mut app), []);

    app.sim.heard(Poll::Disconnected);

    assert_told(&pc.run(&mut app), "Your layout was kept.");
    assert_eq!(pc.run(&mut app), []);
}

#[test]
fn a_refused_update_is_mentioned_once_and_never_during_a_session() {
    let mut pc = Pc::with_update();
    for file in fs::read_dir(pc.feed.targets()).unwrap() {
        fs::write(file.unwrap().path(), [8; 200_000]).unwrap();
    }
    let mut app = pc.start();
    // The check finishes, and then a session starts before the next look.
    pc.run_to_the_last_look(&mut app);
    app.sim.heard(Poll::Unchanged);
    assert_eq!(pc.run(&mut app), []);

    app.sim.heard(Poll::Disconnected);
    assert_told(&pc.run(&mut app), "couldn't be verified");
    assert!(!pc.is_staged("0.2.0"));

    pc.now += 5 * HOUR;
    pc.run(&mut app);
    let before = pc.requests();
    pc.now += 5 * HOUR;
    assert_eq!(pc.run(&mut app), [], "once is enough");
    assert!(pc.requests() > before, "though it checked again");
}

/// The updater starts the old version again when it fails.
#[test]
fn a_failed_install_is_mentioned_and_not_repeated_until_asked() {
    let pc = Pc::with_update_waiting();
    assert_eq!(pc.run(&mut pc.start()), restart("0.2.0"));

    let mut app = pc.start();
    let expected = "Version 0.2.0 couldn't be installed. Choose Check for updates";
    assert_told(&pc.run(&mut app), expected);
    app.updates.check_now();
    assert_told(&pc.run(&mut app), "Version 0.2.0 is ready");
    drop(app);

    assert_eq!(pc.run(&mut pc.start()), restart("0.2.0"));
}

/// A driver who asked for a version, got it, and went back because of it.
#[test]
fn a_version_the_driver_asked_for_and_then_left_does_not_come_back() {
    let pc = Pc::with_update_asked_for();
    assert_eq!(pc.run(&mut pc.start()), restart("0.2.0"));
    pc.install("0.2.0");
    assert_eq!(pc.run(&mut pc.start()), []);

    pc.install("0.1.0");

    assert_eq!(pc.run(&mut pc.start()), []);
}

#[test]
fn a_copy_that_cannot_update_itself_says_why_and_does_nothing() {
    let pc = Pc::with_update();
    let why = |pc: &Pc| {
        let found = find(&pc.exe(), &pc.folder.path().join("local"));
        format!("{:#}", found.err().unwrap())
    };
    fs::remove_file(pc.folder.path().join(r"install\current\update-feed.json")).unwrap();
    assert_eq!(why(&pc), "this build has no update feed");
    fs::remove_file(pc.folder.path().join(r"install\Update.exe")).unwrap();
    assert!(why(&pc).contains("wasn't installed"), "{}", why(&pc));

    let mut app = pc.start_without_updates();
    app.updates.check_now();
    assert_eq!(pc.run(&mut app), []);
    assert_eq!(app.updates.status(), Status::Unavailable);
}

impl Pc {
    fn start_without_updates(&self) -> App {
        let sim = Arc::new(Sim::default());
        sim.heard(Poll::Disconnected);
        App {
            updates: Updates::new(None, sim.clone()),
            sim,
        }
    }
}

#[test]
fn checks_are_automatic_until_the_driver_says_otherwise() {
    assert!(parse(DEFAULT).unwrap());

    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join(FILE);
    for automatic in [false, true] {
        save(&path, automatic).unwrap();
        let text = fs::read_to_string(&path).unwrap();
        assert_eq!(parse(&text).unwrap(), automatic);
        assert!(text.starts_with("# Fennec Overlays' updates."), "{text}");
    }
    assert!(parse("version = 1\nautomatic = false\nevery = 1\n").is_err());
    assert!(parse("version = 2\nautomatic = false\n").is_err());
}
