//! Handing a staged package to Velopack's updater. The real updater is tried in
//! `packaging/check-update.mjs`; here one that waits to be told stands in for
//! it, or there is none, so an updater that shouldn't start fails the test.

#![cfg(windows)]

mod common;

use std::fs::{self, OpenOptions};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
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
    wait_for_the_updater(pc);
    let (arguments, bytes) = report.split_once('\n').unwrap();
    (arguments.to_owned(), bytes.to_owned())
}

/// The executable and the staged package must both be free before reuse.
fn wait_for_the_updater(pc: &Pc) {
    fennec_update::testing::wait_for_updater(&pc.install());
    let staged = pc.staging().join(package("0.2.0"));
    for _ in 0..600 {
        if OpenOptions::new().write(true).open(&staged).is_ok() {
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    panic!("the updater still holds the package");
}

#[test]
fn cleanup_waits_for_the_running_updater() {
    let pc = pc("cleanup");
    hand_over(&pc, &[]);
    let folder = pc.folder.clone();
    // Hold the package open across teardown, even on a fast machine.
    let go = folder.join("go");
    let release = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(150));
        fs::write(go, b"").unwrap();
    });
    drop(pc);
    release.join().unwrap();
    assert!(!folder.exists(), "the updater folder survived teardown");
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
            matches!(result, Err(Error::Changed { .. })),
            "{what}: {result:.200?}"
        );
    }
}

/// A refused package is deleted, so the log is all there is to look into.
#[test]
fn a_changed_package_is_named_by_what_it_is_and_what_was_approved() {
    let pc = pc("named");
    fs::write(pc.staging().join(package("0.2.0")), b"bad").unwrap();

    let error = pc.updater().install_on_exit(Then::Stop).err().unwrap();

    // From `printf bad | sha256sum`, and the same for `two`.
    let bad = "2f05d4b689d270cafb02285f35f44866f7dc8a2d368a3f9d1124373eeab31fb1";
    let two = "3fc4ccfe745870e2c0d99f71f30ff0656c8dedd41cc1d7d3d376b0dbe685e2f3";
    let expected = format!("its SHA-256 is {bad}, and {two} was approved");
    let message = error.to_string();
    assert!(message.contains(&expected), "{message}");

    // A check replaces it without failing, so it has to log it.
    let check = Command::new(REHEARSAL)
        .arg("stage")
        .args([pc.folder.join("feed"), pc.folder.clone(), pc.install()])
        .arg("0.1.0")
        .output()
        .unwrap();
    assert_eq!(String::from_utf8_lossy(&check.stdout).trim(), "0.2.0");
    let log = String::from_utf8_lossy(&check.stderr);
    assert!(log.contains(&expected), "{log}");
    assert_eq!(pc.read_staged("0.2.0"), b"two");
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

/// The updater starts the old version again when it fails, which would hand the
/// same package over again, for ever.
#[test]
fn a_version_that_did_not_install_is_not_restarted_into_again() {
    let mut pc = pc("again");
    hand_over(&pc, &["--restart"]);
    let_it_install(&pc);

    let result = pc.updater().install_on_exit(Then::Restart);
    assert!(
        matches!(&result, Err(Error::TriedBefore(v)) if *v == version("0.2.0")),
        "{result:.200?}"
    );

    pc.updater().try_again().unwrap();
    hand_over(&pc, &["--restart"]);
    wait_for_the_updater(&pc);

    pc.promote("0.3.0", b"three");
    pc.feed.publish();
    pc.updater().stage().unwrap();
    // Reaches the next check, having no updater to start.
    fs::rename(pc.install(), pc.folder.join("moved")).unwrap();
    fs::create_dir(pc.install()).unwrap();
    let result = pc.updater().install_on_exit(Then::Restart);
    assert!(matches!(result, Err(Error::UpdateExe(_))), "{result:.200?}");
}

/// As an installed copy and an unpacked ZIP, which keep their state together.
#[test]
fn a_version_that_did_not_install_in_one_folder_is_tried_in_another() {
    let pc = pc("two-copies");
    hand_over(&pc, &["--restart"]);
    let_it_install(&pc);
    let other = pc.folder.join("other-copy");
    fs::create_dir(&other).unwrap();

    let result = pc.updater_of(other).install_on_exit(Then::Restart);

    // Reaches the next check, having no updater to start.
    assert!(matches!(result, Err(Error::UpdateExe(_))), "{result:.200?}");
}

/// As when a live session starts while the approval is being fetched.
#[test]
fn nothing_is_handed_over_once_told_to_stop() {
    let pc = pc("told");
    fs::copy(REHEARSAL, pc.install().join("Update.exe")).unwrap();
    let asked = AtomicBool::new(false);
    let updater = pc
        .updater()
        .stopping_when(move || asked.swap(true, Ordering::Relaxed));

    let result = updater.install_on_exit(Then::Restart);

    assert!(matches!(result, Err(Error::Stopped)), "{result:.200?}");
    // A held package can't be deleted.
    fs::remove_file(pc.staging().join(package("0.2.0"))).unwrap();
}

#[test]
fn an_updater_that_did_not_start_can_be_tried_again() {
    let pc = pc("not-started");
    for _ in 0..2 {
        let result = pc.updater().install_on_exit(Then::Restart);
        assert!(matches!(result, Err(Error::UpdateExe(_))), "{result:.200?}");
    }
}

/// Velopack's updater would ask for administrator rights.
#[test]
fn a_folder_the_driver_cannot_write_to_is_left_alone() {
    let pc = pc("read-only");
    let icacls = |change: &[&str]| {
        let done = Command::new("icacls")
            .arg(pc.install())
            .args(change)
            .output()
            .unwrap();
        assert!(done.status.success(), "{done:?}");
    };
    // "WD" is creating files, for everyone.
    icacls(&["/deny", "*S-1-1-0:(WD)"]);
    let result = pc.updater().install_on_exit(Then::Restart);
    icacls(&["/remove:d", "*S-1-1-0"]);

    assert!(matches!(result, Err(Error::ReadOnly(..))), "{result:.200?}");
    assert_eq!(fs::read_dir(pc.install()).unwrap().count(), 0);
}
