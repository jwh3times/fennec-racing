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
    let digest = desk.approval();
    desk.succeed(&desk.promote(&release.version, &[("--approve", &digest)]));
}

/// Copies this desk's feed, as somebody might who then goes on working.
fn copy_feed(desk: &Desk, to: &str) {
    for part in ["metadata", "targets"] {
        let copy = desk.path(to).join(part);
        fs::create_dir_all(&copy).unwrap();
        for name in names(&desk.path("feed").join(part)) {
            fs::copy(desk.path("feed").join(part).join(&name), copy.join(&name)).unwrap();
        }
    }
}

fn put(desk: &Desk, release: &Release) {
    let _ = fs::remove_dir_all(desk.path("release"));
    release.write(&desk.path("release"));
}

/// A desk whose feed offers 0.2.0.
fn published() -> Desk {
    let desk = Desk::with_feed();
    promote(&desk, &desk.release("0.2.0"));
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
    let older = desk.release("0.1.9");
    put(&desk, &older);

    let why = desk.refuse(&desk.promote("0.1.9", &[("--approve", &desk.approval())]));

    assert!(why.contains("isn't higher than 0.2.0"), "{why}");
}

/// Build metadata doesn't make a version newer, and installed copies skip it.
#[test]
fn a_version_with_build_metadata_is_refused() {
    let desk = published();
    let release = desk.release("0.3.0+1");
    put(&desk, &release);

    let why = desk.refuse(&desk.promote("0.3.0+1", &[("--approve", &desk.approval())]));

    assert!(why.contains("build metadata"), "{why}");
}

/// Copies that installed a version never look at it again, so another package
/// can't take its number.
#[test]
fn a_version_only_ever_means_one_package() {
    let desk = published();
    let mut rebuilt = desk.release("0.2.0");
    rebuilt.app.insert("LICENSE".into(), b"rebuilt".to_vec());
    put(&desk, &rebuilt);

    let why = desk.refuse(&desk.promote("0.2.0", &[("--approve", &desk.approval())]));

    assert!(why.contains("isn't higher than 0.2.0"), "{why}");
}

/// What replaces a withdrawn release has to be higher, because copies that
/// already have it are offered nothing else.
#[test]
fn a_withdrawn_version_never_comes_back() {
    let desk = published();
    promote(&desk, &desk.release("0.4.0"));
    desk.succeed(&desk.withdraw("0.4.0", &[]));
    desk.succeed(&desk.withdraw("0.2.0", &[]));

    for version in ["0.4.0", "0.2.0", "0.3.0"] {
        put(&desk, &desk.release(version));
        let why = desk.refuse(&desk.promote(version, &[("--approve", &desk.approval())]));
        assert!(why.contains("isn't higher than 0.4.0"), "{version}: {why}");
    }

    promote(&desk, &desk.release("0.4.1"));
    desk.succeed(&desk.publish(&[]));
    assert_eq!(offered(&desk).as_deref(), Some("0.4.1"));
}

/// Whatever stopped a promotion, or damaged what it wrote, running it again
/// mends it.
#[test]
fn promoting_a_release_again_finishes_it() {
    let desk = published();
    let digest = desk.release("0.2.0").digest();
    let copy = desk
        .path("feed/targets")
        .join(format!("{digest}.{}", package("0.2.0")));
    fs::write(&copy, b"damaged").unwrap();
    desk.succeed(&desk.renew(&[("--days", "0")]));

    promote(&desk, &desk.release("0.2.0"));

    desk.succeed(&desk.publish(&[]));
    assert_eq!(offered(&desk).as_deref(), Some("0.2.0"));
}

/// An installed copy accepts metadata of a version it has seen, so going on
/// from an old copy of the feed would bring a withdrawn release back.
#[test]
fn an_older_copy_of_the_feed_is_refused() {
    let desk = published();
    copy_feed(&desk, "old");
    desk.succeed(&desk.withdraw("0.2.0", &[]));
    desk.succeed(&desk.publish(&[]));
    put(&desk, &desk.release("0.3.0"));
    let digest = desk.approval();

    let old = ("--feed", "old");
    let before = names(&desk.path("old/metadata"));
    for args in [
        desk.renew(&[old]),
        desk.withdraw("0.2.0", &[old]),
        desk.promote("0.3.0", &[old, ("--approve", &digest)]),
        desk.publish(&[old]),
    ] {
        let why = desk.refuse(&args);
        assert!(why.contains("isn't the current feed"), "{args:?}: {why}");
    }

    assert_eq!(names(&desk.path("old/metadata")), before);
}

/// Two feeds can be as new as each other and still differ.
#[test]
fn a_feed_that_went_another_way_is_refused() {
    let desk = published();
    copy_feed(&desk, "other");
    for file in ["promotion.key", "promotion.key.last"] {
        fs::copy(desk.path(file), desk.path(&format!("other/{file}"))).unwrap();
    }
    desk.succeed(&desk.withdraw("0.2.0", &[]));
    desk.succeed(&desk.renew(&[("--feed", "other"), ("--key", "other/promotion.key")]));

    let why = desk.refuse(&desk.renew(&[("--feed", "other")]));

    assert!(why.contains("isn't the current feed"), "{why}");
}

/// Without its record a key can't tell an old feed from the current one, and
/// only a person can.
#[test]
fn a_key_that_lost_its_record_signs_nothing_until_it_has_one() {
    let desk = published();
    let record = desk.path("promotion.key.last");
    let kept = fs::read_to_string(&record).unwrap();
    fs::remove_file(&record).unwrap();

    let why = desk.refuse(&desk.renew(&[]));

    assert!(why.contains(kept.trim()), "{why}");
    assert!(!record.exists());
    fs::write(&record, "nonsense").unwrap();
    let why = desk.refuse(&desk.renew(&[]));
    assert!(why.contains("promotion.key.last"), "{why}");
    fs::write(&record, kept).unwrap();
    desk.succeed(&desk.renew(&[]));
}

/// The record is written last, so it can be one behind.
#[test]
fn a_record_that_was_not_updated_does_not_stop_the_feed() {
    let desk = published();
    let record = desk.path("promotion.key.last");
    let kept = fs::read_to_string(&record).unwrap();
    desk.succeed(&desk.renew(&[]));
    assert_ne!(fs::read_to_string(&record).unwrap(), kept);
    fs::write(&record, kept).unwrap();

    desk.succeed(&desk.renew(&[]));
    desk.succeed(&desk.publish(&[]));
}

#[test]
fn a_withdrawn_release_is_not_offered_any_more() {
    let desk = published();
    promote(&desk, &desk.release("0.3.0"));
    desk.succeed(&desk.publish(&[]));
    assert_eq!(offered(&desk).as_deref(), Some("0.3.0"));

    desk.succeed(&desk.withdraw("0.3.0", &[]));
    desk.succeed(&desk.publish(&[]));
    assert_eq!(offered(&desk).as_deref(), Some("0.2.0"));

    desk.succeed(&desk.withdraw("0.2.0", &[]));
    desk.succeed(&desk.publish(&[]));
    assert_eq!(offered(&desk), None);
    desk.succeed(&desk.check(&[]));

    let why = desk.refuse(&desk.withdraw("0.2.0", &[]));
    assert!(why.contains("isn't approved"), "{why}");
}

#[test]
fn each_key_signs_only_for_its_own_role() {
    let desk = published();
    let release = desk.release("0.3.0");
    put(&desk, &release);
    let digest = desk.approval();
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
        promote(&impostor, &impostor.release(version));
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
    let release = expired.release("0.2.0");
    put(&expired, &release);
    let approval = expired.approval();
    let lapsed = [("--approve", approval.as_str()), ("--days", "0")];
    expired.succeed(&expired.promote("0.2.0", &lapsed));
    let why = expired.refuse(&expired.publish(&[]));
    assert!(why.contains("would refuse"), "{why}");
    assert!(!expired.path("feed/metadata/timestamp.json").exists());
    expired.succeed(&expired.renew(&[]));
    expired.succeed(&expired.publish(&[]));
    assert_eq!(offered(&expired).as_deref(), Some("0.2.0"));

    let desk = published();
    let before = timestamp(&desk);
    let why = desk.refuse(&desk.publish(&[("--days", "0")]));
    assert!(why.contains("would refuse"), "{why}");

    let digest = desk.release("0.2.0").digest();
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
    let digest = desk.release("0.2.0").digest();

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

    let digest = desk.release("0.2.0").digest();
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
