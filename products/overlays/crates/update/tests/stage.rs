//! Staging: which package is downloaded, and what may stop it.

mod common;

use std::fs;

use common::{Pc, package, version};
use fennec_update::{Error, Release};

#[test]
fn the_newest_approved_package_is_staged() {
    let mut pc = Pc::new("newest");
    pc.promote("0.2.0", b"two");
    pc.promote("0.3.0", b"three");
    pc.promote("0.1.5", b"one and a half");
    pc.feed.publish();

    assert_eq!(pc.updater().stage().unwrap(), Some(version("0.3.0")));

    assert_eq!(pc.staged(), ["FennecRacing.Overlays-0.3.0-full.nupkg"]);
    assert_eq!(pc.read_staged("0.3.0"), b"three");
}

#[test]
fn only_a_higher_version_is_an_update() {
    let mut pc = Pc::new("higher");
    pc.promote("0.0.9", b"older");
    pc.promote("0.1.0", b"the same");
    pc.promote("0.1.0+1", b"the same, built again");
    pc.feed.publish();

    assert_eq!(pc.updater().stage().unwrap(), None);
    assert!(pc.staged().is_empty());
}

/// Everything here is signed by the right key, and still isn't this app's
/// update.
#[test]
fn a_package_for_something_else_is_not_an_update() {
    let ours = Release::full(version("0.2.0"));
    let other = |change: fn(&mut Release)| {
        let mut release = ours.clone();
        change(&mut release);
        release
    };
    let name = package("0.2.0");
    for (what, name, release) in [
        (
            "package",
            &name,
            other(|r| r.package = "FennecRacing.Insights".into()),
        ),
        ("channel", &name, other(|r| r.channel = "beta".into())),
        ("os", &name, other(|r| r.os = "linux".into())),
        ("arch", &name, other(|r| r.arch = "aarch64".into())),
        ("a delta", &name, other(|r| r.kind = "delta".into())),
        (
            "a delta's file",
            &"FennecRacing.Overlays-0.2.0-delta.nupkg".into(),
            ours.clone(),
        ),
        ("another version's file", &package("0.3.0"), ours.clone()),
        // Here the file's name agrees with the approval.
        (
            "another product",
            &"FennecRacing.Insights-0.2.0-full.nupkg".into(),
            other(|r| r.package = "FennecRacing.Insights".into()),
        ),
        (
            "an approved delta",
            &"FennecRacing.Overlays-0.2.0-delta.nupkg".into(),
            other(|r| r.kind = "delta".into()),
        ),
    ] {
        let mut pc = Pc::new("other");
        pc.promote_as(name, b"not ours", &release);
        pc.feed.publish();

        assert_eq!(pc.updater().stage().unwrap(), None, "{what}");
        assert!(pc.staged().is_empty(), "{what}");
    }
}

#[test]
fn a_package_already_staged_is_not_downloaded_again() {
    let mut pc = Pc::new("again");
    pc.promote("0.2.0", b"two");
    pc.feed.publish();
    pc.updater().stage().unwrap();
    fs::remove_dir_all(pc.feed.targets()).unwrap();

    assert_eq!(pc.updater().stage().unwrap(), Some(version("0.2.0")));

    assert_eq!(pc.read_staged("0.2.0"), b"two");
}

#[test]
fn a_staged_package_that_changed_is_downloaded_again() {
    let mut pc = Pc::new("changed");
    pc.promote("0.2.0", b"two");
    pc.feed.publish();
    pc.updater().stage().unwrap();
    fs::write(pc.staging().join(package("0.2.0")), b"bad").unwrap();

    assert_eq!(pc.updater().stage().unwrap(), Some(version("0.2.0")));

    assert_eq!(pc.read_staged("0.2.0"), b"two");
}

#[test]
fn a_staged_package_that_changed_is_discarded_even_if_it_cannot_be_replaced() {
    let mut pc = Pc::new("discarded");
    pc.promote("0.2.0", b"two");
    pc.feed.publish();
    pc.updater().stage().unwrap();
    fs::write(pc.staging().join(package("0.2.0")), b"bad").unwrap();
    fs::remove_dir_all(pc.feed.targets()).unwrap();

    let result = pc.updater().stage();

    assert!(matches!(result, Err(Error::Download(_))), "{result:?}");
    assert!(pc.staged().is_empty(), "{:?}", pc.staged());
}

#[test]
fn a_package_that_differs_on_the_server_is_not_staged() {
    for (what, bytes) in [
        ("changed", &b"bad"[..]),
        ("cut short", b"tw"),
        ("longer", b"two and more"),
    ] {
        let mut pc = Pc::new("server");
        pc.promote("0.2.0", b"two");
        pc.feed.publish();
        for file in fs::read_dir(pc.feed.targets()).unwrap() {
            fs::write(file.unwrap().path(), bytes).unwrap();
        }

        let result = pc.updater().stage();

        assert!(
            matches!(result, Err(Error::Download(_))),
            "{what}: {result:?}"
        );
        assert!(pc.staged().is_empty(), "{what}: {:?}", pc.staged());
    }
}

/// What is waiting is known without asking the feed.
#[test]
fn a_staged_version_is_known_offline_until_it_is_installed() {
    let mut pc = Pc::new("waiting");
    assert_eq!(pc.updater().staged(), None);
    pc.promote("0.2.0", b"two");
    pc.feed.publish();
    pc.updater().stage().unwrap();
    fs::remove_dir_all(pc.feed.metadata()).unwrap();
    // Half a download, and what an earlier update leaves.
    fs::write(pc.staging().join(".tmp1234"), b"half").unwrap();
    fs::write(pc.staging().join(package("0.1.0")), b"one").unwrap();

    assert_eq!(pc.updater().staged(), Some(version("0.2.0")));

    fs::remove_file(pc.staging().join(package("0.2.0"))).unwrap();
    assert_eq!(pc.updater().staged(), None);
}

#[test]
fn a_folder_left_in_staging_is_cleared_out() {
    let mut pc = Pc::new("folder");
    pc.promote("0.2.0", b"two");
    pc.feed.publish();
    fs::create_dir_all(pc.staging().join("left").join("behind")).unwrap();

    assert_eq!(pc.updater().stage().unwrap(), Some(version("0.2.0")));
    assert_eq!(pc.staged(), [package("0.2.0")]);
}

#[test]
fn what_is_no_longer_approved_is_cleared_out() {
    let mut pc = Pc::new("cleared");
    pc.promote("0.2.0", b"two");
    pc.feed.publish();
    pc.updater().stage().unwrap();
    fs::write(pc.staging().join(".tmp1234"), b"half a download").unwrap();

    pc.promote("0.3.0", b"three");
    pc.feed.publish();
    pc.updater().stage().unwrap();
    assert_eq!(pc.staged(), [package("0.3.0")]);

    pc.feed.withdraw(&package("0.3.0"));
    pc.feed.withdraw(&package("0.2.0"));
    pc.feed.publish();
    assert_eq!(pc.updater().stage().unwrap(), None);
    assert!(pc.staged().is_empty());
}
