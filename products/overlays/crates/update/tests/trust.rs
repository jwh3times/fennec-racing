//! Which metadata an updater believes. Each `updater()` is a new one, as after
//! a restart, so what it remembers is what it kept on disk.

mod common;

use std::fs;
use std::time::Duration;

use common::{Pc, package, version};
use fennec_update::Error;

/// A PC whose feed approves 0.2.0, not yet asked.
fn pc(name: &str) -> Pc {
    let mut pc = Pc::new(name);
    pc.promote("0.2.0", b"two");
    pc.feed.publish();
    pc
}

/// Asks the feed, and expects no answer it can act on.
#[track_caller]
fn assert_unconfirmed(pc: &Pc) {
    let result = pc.updater().stage();
    assert!(
        matches!(result, Err(Error::Unconfirmed(_))),
        "{result:.200?}"
    );
}

#[test]
fn an_expired_approval_is_refused() {
    let mut pc = pc("expired");
    pc.feed.publish_for(Duration::ZERO);

    assert_unconfirmed(&pc);
    assert!(pc.staged().is_empty());
}

#[test]
fn an_approval_signed_with_other_keys_is_refused() {
    let mut pc = pc("keys");
    let impostor = self::pc("impostor");
    pc.trusted_root = impostor.feed.first_root();

    assert_unconfirmed(&pc);
    assert!(pc.staged().is_empty());
}

#[test]
fn an_unreachable_feed_confirms_nothing() {
    let pc = pc("offline");
    pc.updater().stage().unwrap();
    fs::remove_dir_all(pc.feed.metadata()).unwrap();

    assert_unconfirmed(&pc);
    assert_eq!(pc.staged(), [package("0.2.0")], "it is kept for later");
}

#[test]
fn an_older_approval_is_refused_after_a_newer_one() {
    let mut pc = pc("replayed");
    let before = pc.feed.timestamp();
    pc.feed.withdraw(&package("0.2.0"));
    pc.feed.publish();
    assert_eq!(pc.updater().stage().unwrap(), None);

    pc.feed.replay(&before);

    assert_unconfirmed(&pc);
}

#[test]
fn a_changed_key_is_followed_from_the_root_the_app_shipped() {
    let mut pc = pc("rotated");
    pc.updater().stage().unwrap();
    pc.feed.change_online_key();
    pc.promote("0.3.0", b"three");
    pc.feed.publish();

    assert_eq!(pc.updater().stage().unwrap(), Some(version("0.3.0")));
}

#[test]
fn an_older_approval_is_refused_after_a_key_changed_too() {
    let mut pc = pc("rotated-replay");
    pc.feed.change_online_key();
    pc.feed.publish();
    pc.updater().stage().unwrap();
    let before = pc.feed.timestamp();
    pc.feed.withdraw(&package("0.2.0"));
    pc.feed.publish();
    assert_eq!(pc.updater().stage().unwrap(), None);

    pc.feed.replay(&before);

    assert_unconfirmed(&pc);
}

#[test]
fn a_damaged_trust_folder_falls_back_to_the_root_the_app_shipped() {
    let pc = pc("damaged");
    pc.updater().stage().unwrap();
    for file in fs::read_dir(pc.trust()).unwrap() {
        fs::write(file.unwrap().path(), b"{ not json").unwrap();
    }

    assert_eq!(pc.updater().stage().unwrap(), Some(version("0.2.0")));
}

/// The kept root is believed for its own keys' signature, not for its version.
#[test]
fn a_kept_root_that_was_edited_falls_back_to_the_root_the_app_shipped() {
    let pc = pc("edited");
    pc.updater().stage().unwrap();
    let root = String::from_utf8(pc.feed.root()).unwrap();
    let edited = root.replacen("\"version\": 1,", "\"version\": 9,", 1);
    assert_ne!(edited, root);
    fs::write(pc.trust().join("root.json"), edited).unwrap();

    assert_eq!(pc.updater().stage().unwrap(), Some(version("0.2.0")));
}

/// How an install recovers when the old root can't sign a new one: reinstalling
/// ships the replacement, whose version has to be higher than any kept.
#[test]
fn a_newer_root_the_app_ships_replaces_the_one_kept() {
    let mut pc = pc("replaced");
    pc.updater().stage().unwrap();
    let mut replacement = self::pc("replacement");
    replacement.feed.change_online_key();
    replacement.promote("0.3.0", b"three");
    replacement.feed.publish();
    pc.trusted_root = replacement.feed.root();
    std::mem::swap(&mut pc.feed, &mut replacement.feed);

    assert_eq!(pc.updater().stage().unwrap(), Some(version("0.3.0")));
}
