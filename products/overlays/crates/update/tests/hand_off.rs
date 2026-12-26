//! Handing a staged package to Velopack's updater. The real updater is tried in
//! `packaging/check-update.mjs`; here one that waits to be told stands in for
//! it, or there is none, so an updater that shouldn't start fails the test.

#![cfg(windows)]

mod common;

use std::fs::{self, OpenOptions};
use std::process::{Command, Stdio};
use std::time::Duration;

use common::{Pc, package, version};
use fennec_update::{Error, Then};

const REHEARSAL: &str = env!("CARGO_BIN_EXE_update-rehearsal");

/// A PC with 0.2.0 approved and staged.
fn pc(name: &str) -> Pc {
    let mut pc = Pc::new(name);
    pc.promote("0.2.0", b"two");
    pc.feed.publish();
    assert_eq!(pc.updater().stage().unwrap(), Some(version("0.2.0")));
    pc
}

/// Runs an app that hands 0.2.0 to the stand-in updater and exits. Answers the
/// app's process ID. The app is given its folders from where it runs, and the
/// updater runs elsewhere, so it only finds them if it is given them in full.
fn hand_over(pc: &Pc, options: &[&str]) -> u32 {
    fs::copy(REHEARSAL, pc.install().join("Update.exe")).unwrap();
    let app = Command::new(REHEARSAL)
        .arg("install")
        .arg(pc.folder.join("feed"))
        .args([".", "install", "0.1.0"])
        .args(options)
        .current_dir(&pc.folder)
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let id = app.id();
    let app = app.wait_with_output().unwrap();
    assert!(app.status.success(), "{app:?}");
    assert_eq!(String::from_utf8(app.stdout).unwrap().trim(), "0.2.0");
    id
}

/// Lets the stand-in updater carry on. Answers the arguments it was given and
/// the bytes it read.
fn let_it_install(pc: &Pc) -> (String, String) {
    fs::write(pc.folder.join("go"), b"").unwrap();
    let report = pc.wait_for_log();
    let (arguments, bytes) = report.split_once('\n').unwrap();
    (arguments.to_owned(), bytes.to_owned())
}

/// After the app has exited and before the updater opens the package, nothing
/// can put other bytes in its place.
#[test]
fn the_updater_reads_the_approved_bytes_after_the_app_exits() {
    let pc = pc("exits");
    let app = hand_over(&pc, &[]);

    let staged = pc.staging().join(package("0.2.0"));
    let other = pc.folder.join("other");
    fs::write(&other, b"bad").unwrap();
    assert!(OpenOptions::new().write(true).open(&staged).is_err());
    assert!(fs::remove_file(&staged).is_err());
    assert!(fs::rename(&staged, pc.folder.join("moved")).is_err());
    assert!(fs::rename(&other, &staged).is_err());
    assert!(fs::rename(pc.staging(), pc.folder.join("elsewhere")).is_err());

    let (arguments, bytes) = let_it_install(&pc);
    assert_eq!(bytes, "two");
    assert!(
        arguments.contains(&format!("--waitPid {app} ")),
        "{arguments}"
    );
}

#[test]
fn the_new_version_starts_only_when_asked() {
    for (options, stays_closed) in [(&[][..], true), (&["--restart"], false)] {
        let pc = pc("restart");
        hand_over(&pc, options);

        let (arguments, _) = let_it_install(&pc);

        assert_eq!(
            arguments.contains("--norestart"),
            stays_closed,
            "{arguments}"
        );
    }
}

#[test]
fn a_package_withdrawn_after_staging_is_not_installed() {
    let mut pc = pc("withdrawn");
    pc.feed.withdraw(&package("0.2.0"));
    pc.feed.publish();

    assert_eq!(pc.updater().install_on_exit(Then::Stop).unwrap(), None);
}

#[test]
fn a_package_replaced_by_a_newer_one_is_not_installed() {
    let mut pc = pc("superseded");
    pc.promote("0.3.0", b"three");
    pc.feed.publish();

    assert_eq!(pc.updater().install_on_exit(Then::Stop).unwrap(), None);
}

#[test]
fn a_package_changed_after_staging_is_not_installed() {
    for (what, bytes) in [("changed", &b"bad"[..]), ("cut short", b"tw")] {
        let pc = pc("changed");
        fs::write(pc.staging().join(package("0.2.0")), bytes).unwrap();

        let result = pc.updater().install_on_exit(Then::Stop);

        assert!(
            matches!(result, Err(Error::Changed(_))),
            "{what}: {result:.200?}"
        );
    }
}

#[test]
fn nothing_is_installed_without_a_fresh_approval() {
    let mut expired = pc("stale");
    expired.feed.publish_for(Duration::ZERO);
    let offline = pc("offline");
    fs::remove_dir_all(offline.feed.metadata()).unwrap();

    for pc in [expired, offline] {
        let result = pc.updater().install_on_exit(Then::Stop);

        assert!(
            matches!(result, Err(Error::Unconfirmed(_))),
            "{result:.200?}"
        );
        assert_eq!(pc.staged(), [package("0.2.0")], "it is kept for later");
    }
}

#[test]
fn a_missing_updater_is_reported() {
    let pc = pc("no-updater");

    let result = pc.updater().install_on_exit(Then::Stop);

    assert!(matches!(result, Err(Error::UpdateExe(_))), "{result:.200?}");
}
