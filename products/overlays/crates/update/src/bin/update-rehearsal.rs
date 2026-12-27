//! Plays the parts of an update that need a process of their own, for this
//! crate's tests and the packaging rehearsals. It is never shipped.
//!
//! ```text
//! update-rehearsal promote <feed> <package> <version>
//! update-rehearsal withdraw <feed> <package name>
//! update-rehearsal publish <feed> [<seconds until it expires>]
//! update-rehearsal serve <feed> <port> [--cut]
//! update-rehearsal stage <feed> <pc> <install> <installed version>
//! update-rehearsal install <feed> <pc> <install> <installed version> [--linger] [--restart]
//! ```
//!
//! `serve` is the feed's web server, until its standard input ends. It prints its
//! address, then each path it is asked for. Port 0 is any free one. `--cut` hangs
//! up half-way through each package.
//!
//! `stage` and `install` are the installed app: they print the version they
//! staged or handed over, or `none`. `--linger` keeps the app running until its
//! standard input ends. Copied to `Update.exe`, it stands in for Velopack's
//! updater, which starts it with `apply`.

use std::error::Error;
use std::path::Path;
use std::time::Duration;

use fennec_update::testing::{Feed, Manner, Server};
use fennec_update::{Config, Release, Updater};
use url::Url;

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args[..] {
        ["promote", feed, package, version] => {
            let release = Release::full(version.parse()?);
            Feed::open(Path::new(feed)).promote(Path::new(package), &release);
        }
        ["withdraw", feed, name] => Feed::open(Path::new(feed)).withdraw(name),
        ["publish", feed] => Feed::open(Path::new(feed)).publish(),
        ["publish", feed, seconds] => {
            Feed::open(Path::new(feed)).publish_for(Duration::from_secs(seconds.parse()?));
        }
        ["serve", feed, port, ref options @ ..] => {
            let server = Server::start(Path::new(feed), port.parse()?)?;
            if options.contains(&"--cut") {
                server.now(Manner::CutsPackagesShort);
            }
            println!("{}", server.url());
            std::thread::spawn(move || {
                let mut printed = 0;
                loop {
                    for path in &server.requests()[printed..] {
                        println!("{path}");
                        printed += 1;
                    }
                    std::thread::sleep(Duration::from_millis(50));
                }
            });
            std::io::copy(&mut std::io::stdin(), &mut std::io::sink())?;
        }
        ["stage", feed, pc, install, installed] => {
            print(updater(feed, pc, install, installed)?.stage()?);
        }
        #[cfg(windows)]
        ["install", feed, pc, install, installed, ref options @ ..] => {
            use fennec_update::Then;
            let then = if options.contains(&"--restart") {
                Then::Restart
            } else {
                Then::Stop
            };
            print(updater(feed, pc, install, installed)?.install_on_exit(then)?);
            if options.contains(&"--linger") {
                std::io::copy(&mut std::io::stdin(), &mut std::io::sink())?;
            }
        }
        ["apply", ref options @ ..] => apply(options)?,
        _ => return Err("see the top of update-rehearsal.rs".into()),
    }
    Ok(())
}

fn updater(
    feed: &str,
    pc: &str,
    install: &str,
    installed: &str,
) -> Result<Updater, Box<dyn Error>> {
    let (feed, pc) = (Path::new(feed), Path::new(pc));
    let url = |folder| Url::from_directory_path(feed.join(folder)).map_err(|()| "a full path");
    Ok(Updater::new(Config {
        root: std::fs::read(feed.join("metadata").join("1.root.json"))?,
        metadata: url("metadata")?,
        targets: url("targets")?,
        installed: installed.parse()?,
        trust: pc.join("trust"),
        staging: pc.join("staged"),
        install: install.into(),
        log: pc.join("update.log"),
        attempt: pc.join("attempt"),
    }))
}

fn print(version: Option<semver::Version>) {
    match version {
        Some(version) => println!("{version}"),
        None => println!("none"),
    }
}

/// Does with the package what Velopack's updater does, which is to open it by
/// its path once the app is gone. The test says when, by making `go` beside the
/// log. The arguments and then the bytes read go in the log.
fn apply(options: &[&str]) -> Result<(), Box<dyn Error>> {
    let value = |name| {
        let at = options.iter().position(|option| *option == name);
        at.and_then(|at| options.get(at + 1))
            .ok_or_else(|| format!("no {name}"))
    };
    let log = Path::new(value("--log")?);
    let go = log.with_file_name("go");
    for _ in 0..200 {
        if go.exists() {
            let mut report = format!("{}\n", options.join(" ")).into_bytes();
            report.extend(std::fs::read(value("--package")?)?);
            let unfinished = log.with_extension("partial");
            std::fs::write(&unfinished, report)?;
            std::fs::rename(unfinished, log)?;
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Err("nobody said go".into())
}
