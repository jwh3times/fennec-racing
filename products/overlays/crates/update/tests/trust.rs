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
    fs::write(pc.seen(), b"{ not json").unwrap();

    assert_eq!(pc.updater().stage().unwrap(), Some(version("0.2.0")));
}

/// What was seen is saved in one step, so a PC that stops at any moment leaves
/// the old or the new, and what it left half-written is no trouble.
#[test]
fn a_save_that_was_cut_off_forgets_nothing() {
    let mut pc = pc("cut-off");
    let before = pc.feed.timestamp();
    pc.feed.withdraw(&package("0.2.0"));
    pc.feed.publish();
    pc.updater().stage().unwrap();
    let whole = fs::read(pc.seen()).unwrap();
    fs::write(pc.seen().with_added_extension("new"), &whole[..99]).unwrap();
    let now = pc.feed.timestamp();

    pc.feed.replay(&before);
    assert_unconfirmed(&pc);

    pc.feed.replay(&now);
    assert_eq!(pc.updater().stage().unwrap(), None);
}

/// The old file is never opened for writing: another takes its name.
#[test]
fn a_save_never_touches_the_file_it_replaces() {
    let mut pc = pc("whole");
    pc.updater().stage().unwrap();
    let old = pc.folder.join("old");
    fs::hard_link(pc.seen(), &old).unwrap();
    let before = fs::read(&old).unwrap();
    pc.feed.publish();

    pc.updater().stage().unwrap();

    assert_eq!(fs::read(&old).unwrap(), before);
    assert_ne!(fs::read(pc.seen()).unwrap(), before);
}

/// Only the saved file counts. What the client left in its folder may be from a
/// check that never finished, here one with the clock far ahead.
#[test]
fn what_is_left_of_an_unfinished_check_is_not_believed() {
    let pc = pc("unfinished");
    pc.updater().stage().unwrap();
    fs::remove_file(pc.seen()).unwrap();
    let mut spoiled = 0;
    for left in fs::read_dir(pc.trust()).unwrap() {
        let time = left.unwrap().path().join("latest_known_time.json");
        fs::write(time, "\"2999-01-01T00:00:00Z\"").unwrap();
        spoiled += 1;
    }
    assert_eq!(spoiled, 1, "it left no folder to spoil");

    assert_eq!(pc.updater().stage().unwrap(), Some(version("0.2.0")));
}

/// Nobody but the app writes the saved file, but it says which files to make.
#[test]
fn a_saved_name_that_leads_elsewhere_is_ignored() {
    let pc = pc("elsewhere");
    pc.updater().stage().unwrap();
    pc.add_seen("../planted", "anything");

    pc.updater().stage().unwrap();

    assert!(!pc.trust().join("planted").exists());
}

/// The time is remembered to notice a clock that goes back, which could make an
/// expired approval look fresh.
#[test]
fn a_clock_that_goes_back_confirms_nothing() {
    let pc = pc("clock-back");
    pc.updater().stage().unwrap();
    pc.edit_seen("latest_known_time.json", "\"2999-01-01T00:00:00Z\"");

    assert_unconfirmed(&pc);
}

/// A clock that is far ahead finds every approval expired. Remembering that time
/// would refuse updates until it really came, long after the clock was put
/// right.
#[test]
fn the_time_is_remembered_only_when_the_feed_was_believed() {
    let mut pc = pc("clock-ahead");
    pc.updater().stage().unwrap();
    let time = pc.read_seen("latest_known_time.json");
    pc.feed.publish_for(Duration::ZERO);

    assert_unconfirmed(&pc);
    assert_eq!(pc.read_seen("latest_known_time.json"), time);

    pc.feed.publish();
    pc.updater().stage().unwrap();
    assert_ne!(pc.read_seen("latest_known_time.json"), time);
}

/// The kept root is believed for its own keys' signature, not for its version.
#[test]
fn a_kept_root_that_was_edited_falls_back_to_the_root_the_app_shipped() {
    let pc = pc("edited");
    pc.updater().stage().unwrap();
    let root = String::from_utf8(pc.feed.root()).unwrap();
    let edited = root.replacen("\"version\": 1,", "\"version\": 9,", 1);
    assert_ne!(edited, root);
    pc.edit_seen("root.json", &edited);

    assert_eq!(pc.updater().stage().unwrap(), Some(version("0.2.0")));
}

/// Every key can be replaced while the root key still works, and copies follow
/// from the root they shipped with.
#[test]
fn replacing_every_key_is_followed_and_still_remembered() {
    let mut pc = pc("every-key");
    pc.updater().stage().unwrap();
    pc.feed.change_every_key();
    pc.promote("0.3.0", b"three");
    pc.feed.publish();
    assert_eq!(pc.updater().stage().unwrap(), Some(version("0.3.0")));
    let before = pc.feed.timestamp();
    pc.feed.withdraw(&package("0.3.0"));
    pc.feed.publish();
    assert_eq!(pc.updater().stage().unwrap(), Some(version("0.2.0")));

    pc.feed.replay(&before);

    assert_unconfirmed(&pc);
    // As after an update whose app ships the new root.
    pc.trusted_root = pc.feed.root();
    assert_unconfirmed(&pc);
}

/// The app that an update installs can ship a root older than the newest one a
/// copy has followed, and with another root key than the app before it did.
#[test]
fn an_update_that_ships_a_new_root_key_forgets_nothing() {
    let mut pc = pc("new-root-key");
    pc.feed.change_every_key();
    let shipped = pc.feed.root();
    pc.feed.change_online_key();
    pc.promote("0.3.0", b"three");
    pc.feed.publish();
    assert_eq!(pc.updater().stage().unwrap(), Some(version("0.3.0")));
    let before = pc.feed.timestamp();
    pc.feed.withdraw(&package("0.3.0"));
    pc.feed.publish();
    pc.updater().stage().unwrap();
    pc.trusted_root = shipped;

    pc.feed.replay(&before);

    assert_unconfirmed(&pc);
}

/// An installed copy and an older one from the ZIP share what they have seen.
/// Each goes on from where it was, though the root key changed between them.
#[test]
fn two_versions_of_the_app_forget_nothing_between_them() {
    let mut pc = pc("two-versions");
    let old = pc.trusted_root.clone();
    pc.feed.change_every_key();
    let new = pc.feed.root();
    pc.promote("0.3.0", b"three");
    pc.feed.publish();
    let stage_with = |pc: &mut Pc, root: &[u8]| {
        pc.trusted_root = root.to_vec();
        pc.updater().stage().unwrap()
    };
    for root in [&old, &new] {
        assert_eq!(stage_with(&mut pc, root), Some(version("0.3.0")));
    }
    let before = pc.feed.timestamp();
    pc.feed.withdraw(&package("0.3.0"));
    pc.feed.publish();
    for root in [&old, &new] {
        assert_eq!(stage_with(&mut pc, root), Some(version("0.2.0")));
    }

    pc.feed.replay(&before);

    for root in [&old, &new, &old] {
        pc.trusted_root = root.clone();
        assert_unconfirmed(&pc);
    }
}

/// As when a copy hasn't been started for long, and is updated by hand.
#[test]
fn a_newer_root_the_app_ships_replaces_the_one_kept() {
    let mut pc = pc("shipped-newer");
    pc.updater().stage().unwrap();
    pc.feed.change_online_key();
    let between = pc.feed.metadata().join("2.root.json");
    pc.feed.change_online_key();
    pc.promote("0.3.0", b"three");
    pc.feed.publish();
    fs::remove_file(between).unwrap();
    pc.trusted_root = pc.feed.root();

    assert_eq!(pc.updater().stage().unwrap(), Some(version("0.3.0")));
}

/// Whoever stole the root key can have copies follow roots of their own, as far
/// ahead as they like. Reinstalling ships a root with another root key, and
/// that has to be enough.
#[test]
fn a_root_the_app_ships_replaces_one_signed_with_a_stolen_key() {
    let mut pc = pc("stolen");
    for _ in 0..5 {
        pc.feed.change_online_key();
    }
    pc.feed.skip_to(1_000);
    pc.updater().stage().unwrap();
    let mut recovered = self::pc("recovered");
    recovered.promote("0.3.0", b"three");
    recovered.feed.publish();
    pc.trusted_root = recovered.feed.first_root();
    std::mem::swap(&mut pc.feed, &mut recovered.feed);

    assert_eq!(pc.updater().stage().unwrap(), Some(version("0.3.0")));

    let before = pc.feed.timestamp();
    pc.feed.withdraw(&package("0.3.0"));
    pc.feed.publish();
    pc.updater().stage().unwrap();
    pc.feed.replay(&before);
    assert_unconfirmed(&pc);
}

/// With the root key lost, one feed serves the copies that trust the old root
/// and those whose app ships the new one.
#[test]
fn a_lost_root_is_replaced_by_an_update() {
    let mut pc = pc("lost");
    pc.updater().stage().unwrap();
    pc.feed.replace_lost_root();
    pc.promote("0.3.0", b"three");
    pc.feed.publish();
    assert_eq!(pc.updater().stage().unwrap(), Some(version("0.3.0")));

    let before = pc.feed.timestamp();
    pc.feed.withdraw(&package("0.3.0"));
    pc.feed.publish();
    pc.updater().stage().unwrap();
    pc.trusted_root = pc.feed.root();
    let now = pc.feed.timestamp();
    pc.feed.replay(&before);
    assert_unconfirmed(&pc);
    pc.feed.replay(&now);

    pc.feed.change_online_key();
    pc.promote("0.4.0", b"four");
    pc.feed.publish();

    assert_eq!(pc.updater().stage().unwrap(), Some(version("0.4.0")));
}

/// A thief with the promotion and online keys can approve anything, and number
/// it so high that nothing after it is newer. Replacing both keys undoes that.
#[test]
fn copies_recover_from_stolen_promotion_and_online_keys() {
    let mut pc = pc("thief");
    pc.promote("9.0.0", b"bad");
    pc.feed.skip_to(1_000_000);
    assert_eq!(pc.updater().stage().unwrap(), Some(version("9.0.0")));

    pc.feed.change_every_key();
    pc.feed.withdraw(&package("9.0.0"));
    pc.promote("0.3.0", b"three");
    pc.feed.skip_to(3);

    assert_eq!(pc.updater().stage().unwrap(), Some(version("0.3.0")));
    assert_eq!(pc.staged(), [package("0.3.0")]);
}
