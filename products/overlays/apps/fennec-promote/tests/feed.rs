//! The feed over time: which versions may join it, who may sign, how long it is
//! believed, and that nothing an installed copy would refuse is published.

mod common;

use std::fs;

use common::release::{INSTALLER, Release};
use common::{Desk, names, package};
use fennec_update::testing;

/// Puts `release` in the folder that is promoted, in place of any other, and
/// promotes it.
#[track_caller]
fn promote(desk: &Desk, release: &Release) {
    put(desk, release);
    let digest = release.digest();
    desk.succeed(&desk.promote(&release.version, &[("--approve", &digest)]));
}

fn put(desk: &Desk, release: &Release) {
    let _ = fs::remove_dir_all(desk.path("release"));
    release.write(&desk.path("release"));
}

/// A desk whose feed offers 0.2.0.
fn published() -> Desk {
    let desk = Desk::with_feed();
    promote(&desk, &Release::new("0.2.0"));
    desk.succeed(&desk.publish(&[]));
    desk
}

/// The version an installed 0.1.0 is offered.
fn offered(desk: &Desk) -> Option<String> {
    desk.offered("0.1.0").map(|(version, _)| version)
}

fn timestamp(desk: &Desk) -> Vec<u8> {
    fs::read(desk.path("feed/metadata/timestamp.json")).unwrap()
}

#[test]
fn only_a_higher_version_can_be_promoted() {
    let desk = published();
    let older = Release::new("0.1.9");
    put(&desk, &older);

    let why = desk.refuse(&desk.promote("0.1.9", &[("--approve", &older.digest())]));

    assert!(why.contains("isn't higher than 0.2.0"), "{why}");
}

/// Build metadata doesn't make a version newer, and installed copies skip it.
#[test]
fn a_version_with_build_metadata_is_refused() {
    let desk = published();
    let release = Release::new("0.3.0+1");
    put(&desk, &release);

    let why = desk.refuse(&desk.promote("0.3.0+1", &[("--approve", &release.digest())]));

    assert!(why.contains("build metadata"), "{why}");
}

/// Copies that installed a version never look at it again, so another package
/// can't take its number, even after it is withdrawn.
#[test]
fn a_version_only_ever_means_one_package() {
    let desk = published();
    let mut rebuilt = Release::new("0.2.0");
    rebuilt.app.insert("LICENSE".into(), b"rebuilt".to_vec());
    let digest = rebuilt.digest();
    let promote_again = desk.promote("0.2.0", &[("--approve", &digest)]);

    put(&desk, &rebuilt);
    let why = desk.refuse(&promote_again);
    assert!(why.contains("another package"), "{why}");

    desk.succeed(&desk.withdraw("0.2.0"));
    let why = desk.refuse(&promote_again);
    assert!(why.contains("another package"), "{why}");
}

/// A promotion that stopped half way is finished by running it again.
#[test]
fn promoting_a_release_again_signs_no_new_approval() {
    let desk = published();
    let before = names(&desk.path("feed/metadata"));

    promote(&desk, &Release::new("0.2.0"));

    assert_eq!(names(&desk.path("feed/metadata")), before);
}

#[test]
fn a_withdrawn_release_is_not_offered_any_more() {
    let desk = published();
    promote(&desk, &Release::new("0.3.0"));
    desk.succeed(&desk.publish(&[]));
    assert_eq!(offered(&desk).as_deref(), Some("0.3.0"));

    desk.succeed(&desk.withdraw("0.3.0"));
    desk.succeed(&desk.publish(&[]));
    assert_eq!(offered(&desk).as_deref(), Some("0.2.0"));

    desk.succeed(&desk.withdraw("0.2.0"));
    desk.succeed(&desk.publish(&[]));
    assert_eq!(offered(&desk), None);
    desk.succeed(&desk.check(&[]));

    let why = desk.refuse(&desk.withdraw("0.2.0"));
    assert!(why.contains("isn't approved"), "{why}");
}

#[test]
fn each_key_signs_only_for_its_own_role() {
    let desk = published();
    let release = Release::new("0.3.0");
    put(&desk, &release);
    let digest = release.digest();
    let approve = ("--approve", digest.as_str());
    let before = timestamp(&desk);

    for key in ["online.key", "root.key"] {
        let why = desk.refuse(&desk.promote("0.3.0", &[approve, ("--key", key)]));
        assert!(why.contains("can't sign the targets role"), "{key}: {why}");
    }
    for key in ["promotion.key", "root.key"] {
        let why = desk.refuse(&desk.publish(&[("--key", key)]));
        assert!(why.contains("can't sign the snapshot role"), "{key}: {why}");
    }

    assert_eq!(timestamp(&desk), before);
    assert_eq!(offered(&desk).as_deref(), Some("0.2.0"));
}

/// Somebody who can write to the feed's folder still can't approve anything.
#[test]
fn an_approval_from_another_key_is_never_published() {
    let desk = published();
    let impostor = Desk::with_feed();
    for version in ["0.3.0", "0.4.0"] {
        promote(&impostor, &Release::new(version));
    }
    fs::copy(
        impostor.path("feed/metadata/2.targets.json"),
        desk.path("feed/metadata/2.targets.json"),
    )
    .unwrap();
    let before = timestamp(&desk);

    let why = desk.refuse(&desk.publish(&[]));

    assert!(why.contains("isn't signed by the promotion key"), "{why}");
    assert_eq!(timestamp(&desk), before);
}

/// Each refusal leaves the last good publication in place.
#[test]
fn nothing_an_installed_copy_would_refuse_is_published() {
    let expired = Desk::with_feed();
    let release = Release::new("0.2.0");
    put(&expired, &release);
    let digest = release.digest();
    let lapsed = [("--approve", digest.as_str()), ("--days", "0")];
    expired.succeed(&expired.promote("0.2.0", &lapsed));
    let why = expired.refuse(&expired.publish(&[]));
    assert!(why.contains("would refuse"), "{why}");
    assert!(!expired.path("feed/metadata/timestamp.json").exists());
    expired.succeed(&expired.renew());
    expired.succeed(&expired.publish(&[]));
    assert_eq!(offered(&expired).as_deref(), Some("0.2.0"));

    let desk = published();
    let before = timestamp(&desk);
    let why = desk.refuse(&desk.publish(&[("--days", "0")]));
    assert!(why.contains("would refuse"), "{why}");

    let copy = desk
        .path("feed/targets")
        .join(format!("{digest}.{}", package("0.2.0")));
    fs::write(&copy, b"changed").unwrap();
    let why = desk.refuse(&desk.publish(&[]));
    assert!(why.contains(&package("0.2.0")), "{why}");
    fs::remove_file(&copy).unwrap();
    let why = desk.refuse(&desk.publish(&[]));
    assert!(why.contains(&package("0.2.0")), "{why}");

    assert_eq!(timestamp(&desk), before);
}

#[test]
fn a_feed_with_nothing_approved_is_not_published() {
    let desk = Desk::with_feed();

    let why = desk.refuse(&desk.publish(&[]));

    assert!(why.contains("nothing has been approved"), "{why}");
}

/// The feed holds what installed copies need, and nothing a website offers.
#[test]
fn the_feed_holds_only_metadata_and_approved_packages() {
    let desk = published();
    let digest = Release::new("0.2.0").digest();

    assert_eq!(names(&desk.path("feed")), ["metadata", "targets"]);
    assert_eq!(
        names(&desk.path("feed/targets")),
        [format!("{digest}.{}", package("0.2.0"))]
    );
    assert_eq!(
        names(&desk.path("feed/metadata")),
        [
            "1.root.json",
            "1.snapshot.json",
            "1.targets.json",
            "timestamp.json"
        ]
    );
    assert!(desk.path("release").join(INSTALLER).exists());
}

#[test]
fn a_check_says_what_is_approved() {
    let desk = published();

    let report = desk.succeed(&desk.check(&[]));

    let digest = Release::new("0.2.0").digest();
    assert!(report.contains(&format!("0.2.0  {digest}")), "{report}");
}

/// How long each signature is believed, as ADR 0005 decides, and that a check
/// says so. Installed copies stop updating when one of them lapses.
#[test]
fn signatures_last_as_long_as_was_decided() {
    let desk = published();

    let report = desk.succeed(&desk.check(&[]));

    for (what, days) in [
        ("Publish again before", 7),
        ("Renew approvals before", 90),
        ("Replace the root before", 365),
    ] {
        let line = report.lines().find_map(|line| line.strip_prefix(what));
        let until: jiff::Timestamp = line.unwrap().trim().parse().unwrap();
        let left = until.as_second() - jiff::Timestamp::now().as_second();
        let whole = days * 24 * 60 * 60;
        assert!((whole - 600..=whole).contains(&left), "{what}: {report}");
    }
}

#[test]
fn a_check_refuses_what_an_installed_copy_would() {
    let desk = published();
    let other = Desk::with_feed();
    fs::copy(other.path("root.json"), desk.path("other-root.json")).unwrap();
    let why = desk.refuse(&desk.check(&[("--root", "other-root.json")]));
    assert!(why.contains("would refuse"), "{why}");

    let root = fs::read_to_string(desk.path("root.json")).unwrap();
    fs::write(
        desk.path("edited.json"),
        root.replacen("\"version\": 1,", "\"version\": 9,", 1),
    )
    .unwrap();
    let why = desk.refuse(&desk.check(&[("--root", "edited.json")]));
    assert!(why.contains("isn't a signed root"), "{why}");

    for file in fs::read_dir(desk.path("feed/targets")).unwrap() {
        fs::write(file.unwrap().path(), b"changed").unwrap();
    }
    let why = desk.refuse(&desk.check(&[]));
    assert!(why.contains(&package("0.2.0")), "{why}");
}

/// An approval signed by the right key, some other way than by promoting, is
/// still held to the package's own manifest.
#[test]
fn a_check_notices_an_approval_that_misdescribes_its_package() {
    let ours = || fennec_update::Release::full("0.2.0".parse().unwrap());
    let mut renumbered = Release::new("0.3.0");
    renumbered.version = "0.2.0".into();
    let (name, other_name) = (package("0.2.0"), package("0.3.0"));
    let misnamed = Release::new("0.2.0");
    for (what, name, contents, signed, expected) in [
        ("as it is", &name, Release::new("0.2.0"), ours(), None),
        (
            "another version",
            &name,
            renumbered,
            ours(),
            Some("manifest"),
        ),
        (
            "another name",
            &other_name,
            misnamed,
            ours(),
            Some("isn't approved as"),
        ),
        (
            "another channel",
            &name,
            Release::new("0.2.0"),
            fennec_update::Release {
                channel: "beta".into(),
                ..ours()
            },
            Some("isn't approved as"),
        ),
    ] {
        let desk = Desk::new();
        let mut feed = testing::Feed::open(&desk.path("feed"));
        let built = desk.path(name);
        fs::write(&built, contents.package()).unwrap();
        feed.promote(&built, &signed);
        feed.publish();
        fs::write(desk.path("root.json"), feed.root()).unwrap();

        match expected {
            None => drop(desk.succeed(&desk.check(&[]))),
            Some(expected) => {
                let why = desk.refuse(&desk.check(&[]));
                assert!(why.contains(expected), "{what}: {why}");
            }
        }
    }
}
