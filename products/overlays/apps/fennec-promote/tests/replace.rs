//! Replacing the root and its keys: on time, after a theft and after a loss.
//! What matters each time is what the copies already installed do.

mod common;

use std::fs;

use common::{Desk, names, package, with};
use fennec_update::Error;

/// A desk whose feed offers 0.2.0, with a second set of keys ready.
fn published() -> Desk {
    let desk = Desk::with_feed();
    promote(&desk, "0.2.0", &[]);
    desk.succeed(&desk.publish(&[]));
    for key in ["root", "promotion", "online"] {
        desk.succeed(&["make-key", &format!("new-{key}.key")]);
    }
    fs::copy(desk.path("new-root.key"), desk.path("safe/new-root.key")).unwrap();
    desk
}

#[track_caller]
fn promote(desk: &Desk, version: &str, changes: &[(&str, &str)]) {
    let _ = fs::remove_dir_all(desk.path("release"));
    desk.release(version).write(&desk.path("release"));
    promote_again(desk, version, changes);
}

/// Promotes what is in the release's folder already.
#[track_caller]
fn promote_again(desk: &Desk, version: &str, changes: &[(&str, &str)]) {
    let digest = desk.approval();
    let changes = [&[("--approve", digest.as_str())], changes].concat();
    desk.succeed(&desk.promote(version, &changes));
}

/// The arguments that replace the root, with some options added.
fn change_root<'a>(options: &[(&'a str, &'a str)]) -> Vec<&'a str> {
    let usual = [
        ("--feed", "feed"),
        ("--root", "root.json"),
        ("--root-key", "root.key"),
    ];
    [vec!["change-root"], with(&usual, options)].concat()
}

const NEW_PROMOTION_KEY: [(&str, &str); 2] = [
    ("--promotion-key", "new-promotion.key.pub"),
    ("--reference", "new-release-key.txt"),
];
const SIGN_AGAIN: [(&str, &str); 2] = [
    ("--key", "new-promotion.key"),
    ("--previous-root", "old-root.json"),
];
const NEW_ROOT_KEY: [(&str, &str); 2] = [
    ("--new-root-key", "new-root.key"),
    ("--backup", "safe/new-root.key"),
];

/// Keeps the root the first release shipped as `old-root.json`, and has the
/// next one ship the feed's version `version`.
fn ship_root(desk: &Desk, version: u32) {
    fs::rename(desk.path("root.json"), desk.path("old-root.json")).unwrap();
    let newest = format!("feed/metadata/{version}.root.json");
    fs::copy(desk.path(&newest), desk.path("root.json")).unwrap();
}

/// A new key has no record of the feed. The maintainer makes it from what the
/// command says, once they know that the feed is the current one.
#[track_caller]
fn make_record(desk: &Desk, args: &[&str], key: &str) {
    let why = desk.refuse(args);
    assert!(why.contains(&format!("{key}.last is missing")), "{why}");
    let record = why.trim().lines().last().unwrap();
    fs::write(desk.path(&format!("{key}.last")), record).unwrap();
}

/// Has the new promotion key sign what the old one approved, once the
/// maintainer has read what that is and named it.
#[track_caller]
fn sign_again(desk: &Desk) {
    let why = desk.refuse(&desk.renew(&SIGN_AGAIN));
    let digest = why.split("--approve ").nth(1).unwrap();
    let digest = digest.split_whitespace().next().unwrap();
    let approve = [&SIGN_AGAIN[..], &[("--approve", digest)]].concat();
    desk.succeed(&desk.renew(&approve));
}

/// Copies a feed's folder, as the maintainer does from and to the server.
fn copy_feed(desk: &Desk, from: &str, to: &str) {
    for folder in ["metadata", "targets"] {
        let (from, to) = (desk.path(from).join(folder), desk.path(to).join(folder));
        fs::create_dir_all(&to).unwrap();
        for name in names(&from) {
            fs::copy(from.join(&name), to.join(&name)).unwrap();
        }
    }
}

/// What an installed 0.1.0 is offered, on a PC called `pc` whose app ships
/// `root`.
#[track_caller]
fn offered(desk: &Desk, pc: &str, root: &str) -> Option<String> {
    desk.stage(pc, root, "0.1.0")
        .unwrap()
        .map(|v| v.to_string())
}

/// The root lapses in a year, and this is all it takes to go on.
#[test]
fn a_root_is_renewed_before_it_lapses() {
    let desk = published();
    assert_eq!(offered(&desk, "pc", "root.json").as_deref(), Some("0.2.0"));

    desk.succeed(&change_root(&[("--days", "300")]));
    ship_root(&desk, 2);

    desk.succeed(&desk.publish(&[]));
    let report = desk.succeed(&desk.check(&[]));
    let until = report
        .lines()
        .find_map(|line| line.strip_prefix("Replace the root before"));
    let until: jiff::Timestamp = until.unwrap().trim().parse().unwrap();
    let days = (until.as_second() - jiff::Timestamp::now().as_second()) / (24 * 60 * 60);
    assert!((299..=300).contains(&days), "{report}");
    promote(&desk, "0.3.0", &[]);
    desk.succeed(&desk.publish(&[]));
    for (pc, root) in [("pc", "old-root.json"), ("new", "root.json")] {
        assert_eq!(offered(&desk, pc, root).as_deref(), Some("0.3.0"), "{pc}");
    }
}

/// Every key at once, as after a theft from the maintainer's PC.
#[test]
fn installed_copies_follow_to_new_keys_and_the_old_ones_stop_working() {
    let desk = published();
    offered(&desk, "pc", "root.json");

    let new_keys = [
        &NEW_ROOT_KEY[..],
        &NEW_PROMOTION_KEY,
        &[("--online-key", "new-online.key.pub")],
    ]
    .concat();
    let printed = desk.succeed(&change_root(&new_keys));
    let public = fs::read_to_string(desk.path("new-promotion.key.pub")).unwrap();
    let key = public.split_whitespace().nth(1).unwrap();
    assert_eq!(
        fs::read_to_string(desk.path("new-release-key.txt")).unwrap(),
        format!("fennec-racing ssh-ed25519 {key}\n")
    );
    let openssh = desk.ssh_keygen(&["-l", "-f", "new-promotion.key.pub"]);
    let fingerprint = openssh.split(' ').nth(1).unwrap();
    assert!(printed.contains(fingerprint), "{printed}");
    ship_root(&desk, 2);

    let promotion = ("--key", "new-promotion.key");
    let online = ("--key", "new-online.key");
    let why = desk.refuse(&desk.publish(&[online]));
    assert!(why.contains("new-online.key.last is missing"), "{why}");
    sign_again(&desk);
    make_record(&desk, &desk.publish(&[online]), "new-online.key");
    desk.succeed(&desk.publish(&[online]));
    promote(&desk, "0.3.0", &[promotion]);
    desk.succeed(&desk.publish(&[online]));

    for (pc, root) in [("pc", "old-root.json"), ("new", "root.json")] {
        assert_eq!(offered(&desk, pc, root).as_deref(), Some("0.3.0"), "{pc}");
    }
    let why = desk.refuse(&desk.renew(&[]));
    assert!(why.contains("can't sign the targets role"), "{why}");
    let why = desk.refuse(&desk.publish(&[]));
    assert!(why.contains("can't sign the snapshot role"), "{why}");
    let why = desk.refuse(&change_root(&[]));
    assert!(why.contains("can't sign the root role"), "{why}");
    desk.succeed(&change_root(&[("--root-key", "new-root.key")]));
}

/// Until they are signed again, what the replaced key approved isn't published.
#[test]
fn approvals_by_a_replaced_key_are_renewed_only_when_asked() {
    let desk = published();
    desk.succeed(&change_root(&NEW_PROMOTION_KEY));
    ship_root(&desk, 2);

    let why = desk.refuse(&desk.publish(&[]));
    assert!(why.contains("--previous-root"), "{why}");
    let key = ("--key", "new-promotion.key");
    make_record(&desk, &desk.renew(&[key]), "new-promotion.key");
    let why = desk.refuse(&desk.renew(&[key]));
    assert!(why.contains("--previous-root"), "{why}");
    let other = Desk::with_feed();
    fs::copy(other.path("root.json"), desk.path("other-root.json")).unwrap();
    let why = desk.refuse(&desk.renew(&[key, ("--previous-root", "other-root.json")]));
    assert!(why.contains("isn't signed by the promotion key"), "{why}");

    let digest = "0".repeat(64);
    let wrong = [&SIGN_AGAIN[..], &[("--approve", digest.as_str())]].concat();
    let why = desk.refuse(&desk.renew(&wrong));
    assert!(why.contains("aren't the approvals you named"), "{why}");

    sign_again(&desk);
    // Stopped before it was recorded, it goes on with the same command.
    fs::remove_file(desk.path("new-promotion.key.last")).unwrap();
    make_record(&desk, &desk.renew(&SIGN_AGAIN), "new-promotion.key");
    desk.succeed(&desk.renew(&SIGN_AGAIN));
    desk.succeed(&desk.publish(&[]));
    assert_eq!(
        offered(&desk, "pc", "old-root.json").as_deref(),
        Some("0.2.0")
    );
}

/// A thief with the promotion and online keys, who can also write to the
/// server. The maintainer goes on from their own copy of the feed, and sees
/// what they are about to sign.
#[test]
fn what_a_thief_approved_is_not_signed_again() {
    let desk = published();
    copy_feed(&desk, "feed", "mine");
    let record = fs::read_to_string(desk.path("promotion.key.last")).unwrap();
    let last = record.split_whitespace().nth(1).unwrap();
    promote(&desk, "0.9.0", &[]);
    desk.succeed(&desk.publish(&[]));
    assert_eq!(offered(&desk, "pc", "root.json").as_deref(), Some("0.9.0"));

    let new_keys = [
        &NEW_PROMOTION_KEY[..],
        &[("--online-key", "new-online.key.pub")],
    ]
    .concat();
    let mine = [&new_keys[..], &[("--feed", "mine")]].concat();
    desk.succeed(&change_root(&mine));
    fs::rename(desk.path("root.json"), desk.path("old-root.json")).unwrap();
    fs::copy(
        desk.path("mine/metadata/2.root.json"),
        desk.path("root.json"),
    )
    .unwrap();
    let why = desk.refuse(&desk.renew(&SIGN_AGAIN));
    assert!(why.contains(&package("0.9.0")), "{why}");
    assert!(why.contains("ever approved is 0.9.0"), "{why}");
    assert!(!why.contains(last), "{why}");
    let mine = [&SIGN_AGAIN[..], &[("--feed", "mine")]].concat();
    let why = desk.refuse(&desk.renew(&mine));
    assert!(why.contains(&package("0.2.0")), "{why}");
    assert!(why.contains("ever approved is 0.2.0"), "{why}");
    assert!(why.contains(&format!("--approve {last}")), "{why}");
    let mine = [&mine[..], &[("--approve", last)]].concat();
    desk.succeed(&desk.renew(&mine));
    fs::remove_dir_all(desk.path("feed")).unwrap();
    fs::rename(desk.path("mine"), desk.path("feed")).unwrap();
    let online = ("--key", "new-online.key");
    make_record(&desk, &desk.publish(&[online]), "new-online.key");
    desk.succeed(&desk.publish(&[online]));

    for (pc, root) in [("pc", "old-root.json"), ("new", "root.json")] {
        assert_eq!(offered(&desk, pc, root).as_deref(), Some("0.2.0"), "{pc}");
    }
}

/// A thief with the root key can publish roots of their own, and no copy gets
/// past one of them. The guide says to take them off the server.
#[test]
fn a_thiefs_roots_have_to_be_taken_off_the_server() {
    let desk = published();
    copy_feed(&desk, "feed", "mine");
    desk.succeed(&["make-key", "thief.key"]);
    fs::copy(desk.path("thief.key"), desk.path("safe/thief.key")).unwrap();
    desk.succeed(&change_root(&[
        ("--new-root-key", "thief.key"),
        ("--backup", "safe/thief.key"),
    ]));
    let thiefs = [
        ("--root", "feed/metadata/2.root.json"),
        ("--root-key", "thief.key"),
    ];
    desk.succeed(&change_root(&thiefs));

    let mine = [&NEW_ROOT_KEY[..], &[("--feed", "mine")]].concat();
    desk.succeed(&change_root(&mine));
    copy_feed(&desk, "mine", "feed");
    ship_root(&desk, 2);
    let stuck = desk.stage("new", "root.json", "0.1.0");
    assert!(matches!(stuck, Err(Error::Unconfirmed(_))), "{stuck:?}");
    fs::remove_file(desk.path("feed/metadata/3.root.json")).unwrap();

    assert_eq!(offered(&desk, "new", "root.json").as_deref(), Some("0.2.0"));
}

/// After a bad release, new installs go back to the one before it. Its files
/// are the same, and its description is signed again with the key drivers are
/// told to use now.
#[test]
fn the_previous_download_is_promoted_again_after_the_keys_changed() {
    let desk = published();
    fs::rename(desk.path("release"), desk.path("good")).unwrap();
    let before = fs::read(desk.path("good/release.json")).unwrap();
    promote(&desk, "0.3.0", &[]);
    desk.succeed(&desk.withdraw("0.3.0", &[]));
    desk.succeed(&change_root(&NEW_PROMOTION_KEY));
    ship_root(&desk, 2);
    let key = ("--key", "new-promotion.key");
    sign_again(&desk);

    fs::remove_dir_all(desk.path("release")).unwrap();
    fs::rename(desk.path("good"), desk.path("release")).unwrap();
    promote_again(&desk, "0.2.0", &[key]);

    let description = fs::read(desk.path("release/release.json")).unwrap();
    let files = |json: &[u8]| {
        let described: serde_json::Value = serde_json::from_slice(json).unwrap();
        described["files"].clone()
    };
    assert_eq!(files(&description), files(&before));
    let verify = |reference| {
        desk.verify_download(
            &desk.path("release/release.json"),
            &desk.path("release/release.json.sig"),
            &desk.path(reference),
        )
    };
    assert!(verify("new-release-key.txt"));
    assert!(!verify("release-key.txt"));
    desk.succeed(&desk.publish(&[]));
    assert_eq!(
        offered(&desk, "pc", "old-root.json").as_deref(),
        Some("0.2.0")
    );
}

/// With both copies of the root key gone nobody can sign the next root, so a
/// new one starts again. The other keys go on signing for both, and installed
/// copies come to trust it by updating.
#[test]
fn a_lost_root_key_is_replaced_by_the_next_release() {
    let desk = published();
    offered(&desk, "pc", "root.json");
    let replace = desk.make_root(&[
        ("--replaces", "root.json"),
        ("--root-key", "new-root.key"),
        ("--backup", "safe/new-root.key"),
    ]);
    desk.succeed(&replace);
    assert!(!desk.path("feed/metadata/2.root.json").exists());
    // A release that shipped the old root would never follow the new key.
    fs::rename(desk.path("release"), desk.path("good")).unwrap();
    desk.release("0.3.0").write(&desk.path("release"));
    let digest = desk.approval();
    let why = desk.refuse(&desk.promote("0.3.0", &[("--approve", &digest)]));
    assert!(why.contains("isn't the newest root"), "{why}");
    ship_root(&desk, 3);

    promote(&desk, "0.3.0", &[]);
    desk.succeed(&desk.publish(&[]));

    for (pc, root) in [
        ("pc", "old-root.json"),
        ("pc", "root.json"),
        ("new", "root.json"),
    ] {
        assert_eq!(offered(&desk, pc, root).as_deref(), Some("0.3.0"), "{pc}");
    }
    // Nor can the release before it be the download again.
    fs::remove_dir_all(desk.path("release")).unwrap();
    fs::rename(desk.path("good"), desk.path("release")).unwrap();
    let digest = desk.approval();
    let why = desk.refuse(&desk.promote("0.2.0", &[("--approve", &digest)]));
    assert!(why.contains("doesn't believe the root"), "{why}");
    let why = desk.refuse(&change_root(&[]));
    assert!(why.contains("can't sign the root role"), "{why}");
    desk.succeed(&change_root(&[("--root-key", "new-root.key")]));
    desk.succeed(&desk.publish(&[("--root", "feed/metadata/4.root.json")]));
    assert_eq!(offered(&desk, "pc", "root.json").as_deref(), Some("0.3.0"));
}

/// Each refusal leaves the feed's roots as they were.
#[test]
fn a_root_is_not_replaced_by_mistake() {
    let desk = published();
    let other = Desk::with_feed();
    fs::copy(other.path("root.json"), desk.path("other-root.json")).unwrap();
    let missing_backup = [("--new-root-key", "new-root.key")];
    let same_file = [
        ("--new-root-key", "new-root.key"),
        ("--backup", "new-root.key"),
    ];
    for (what, args, expected) in [
        (
            "another key",
            change_root(&[("--root-key", "new-root.key")]),
            "can't sign the root role",
        ),
        (
            "a key with two roles",
            change_root(&[("--online-key", "promotion.key.pub")]),
            "key of its own",
        ),
        ("no second copy", change_root(&missing_backup), "--backup"),
        ("the same file", change_root(&same_file), "the same file"),
        (
            "nowhere to say who promotes",
            change_root(&NEW_PROMOTION_KEY[..1]),
            "--reference",
        ),
        (
            "another feed's root",
            desk.make_root(&[
                ("--replaces", "other-root.json"),
                ("--root-key", "new-root.key"),
                ("--backup", "safe/new-root.key"),
            ]),
            "isn't the newest root",
        ),
        (
            "a root key that isn't lost",
            desk.make_root(&[("--replaces", "root.json")]),
            "change-root",
        ),
        (
            "another online key, which installed copies don't know",
            desk.make_root(&[
                ("--replaces", "root.json"),
                ("--root-key", "new-root.key"),
                ("--backup", "safe/new-root.key"),
                ("--online-key", "new-online.key.pub"),
            ]),
            "keep the promotion and online keys",
        ),
        (
            "another promotion key, which they don't know either",
            desk.make_root(&[
                ("--replaces", "root.json"),
                ("--root-key", "new-root.key"),
                ("--backup", "safe/new-root.key"),
                ("--promotion-key", "new-promotion.key.pub"),
            ]),
            "keep the promotion and online keys",
        ),
    ] {
        let why = desk.refuse(&args);
        assert!(why.contains(expected), "{what}: {why}");
    }
    let roots = || {
        let mut names = names(&desk.path("feed/metadata"));
        names.retain(|name| name.contains("root"));
        names
    };
    assert_eq!(roots(), ["1.root.json"]);

    desk.succeed(&change_root(&[]));
    let why = desk.refuse(&change_root(&[]));
    assert!(why.contains("isn't the newest root"), "{why}");
    assert_eq!(roots(), ["1.root.json", "2.root.json"]);
}

/// A new release has no reason to start its copies from keys that were replaced.
#[test]
fn a_new_release_ships_the_newest_root() {
    let desk = published();
    fs::remove_dir_all(desk.path("release")).unwrap();
    desk.release("0.3.0").write(&desk.path("release"));
    desk.succeed(&change_root(&[]));
    ship_root(&desk, 2);

    let digest = desk.approval();
    let why = desk.refuse(&desk.promote("0.3.0", &[("--approve", &digest)]));

    assert!(why.contains("doesn't believe the root"), "{why}");
}

/// A release that is approved already may ship an older root, but only if its
/// copies get from that to the newest one.
#[test]
fn an_approved_release_whose_copies_would_be_stuck_is_not_promoted_again() {
    let desk = published();
    let digest = desk.approval();
    let again = desk.promote("0.2.0", &[("--approve", &digest)]);
    desk.succeed(&change_root(&NEW_ROOT_KEY));
    ship_root(&desk, 2);
    desk.succeed(&change_root(&[("--root-key", "new-root.key")]));
    fs::copy(
        desk.path("feed/metadata/3.root.json"),
        desk.path("root.json"),
    )
    .unwrap();
    desk.succeed(&again);

    let first = desk.path("feed/metadata/1.root.json");
    let second = desk.path("feed/metadata/2.root.json");
    let other = Desk::with_feed();
    let foreign = fs::read(other.path("root.json")).unwrap();
    // As if the new root key had never signed it.
    let mut unsigned: serde_json::Value =
        serde_json::from_slice(&fs::read(&second).unwrap()).unwrap();
    let old: serde_json::Value = serde_json::from_slice(&fs::read(&first).unwrap()).unwrap();
    let old_key = &old["signed"]["roles"]["root"]["keyids"][0];
    let signatures = unsigned["signatures"].as_array_mut().unwrap();
    assert_eq!(signatures.len(), 2);
    signatures.retain(|signature| signature["keyid"] == *old_key);
    assert_eq!(signatures.len(), 1);
    for (what, file, bytes) in [
        ("another feed's root", &first, foreign),
        (
            "a root not signed by its own key",
            &second,
            unsigned.to_string().into(),
        ),
    ] {
        let good = fs::read(file).unwrap();
        fs::write(file, bytes).unwrap();
        let why = desk.refuse(&again);
        assert!(why.contains("doesn't believe the root"), "{what}: {why}");
        fs::write(file, good).unwrap();
        desk.succeed(&again);
    }
}

/// As when the feed's folder and the root come from before the last change.
#[test]
fn a_release_that_ships_a_root_the_feed_does_not_have_is_not_promoted_again() {
    let desk = published();
    desk.succeed(&change_root(&[]));
    ship_root(&desk, 2);
    promote(&desk, "0.3.0", &[]);
    fs::remove_file(desk.path("feed/metadata/2.root.json")).unwrap();

    let digest = desk.approval();
    let args = [("--approve", digest.as_str()), ("--root", "old-root.json")];
    let why = desk.refuse(&desk.promote("0.3.0", &args));

    assert!(why.contains("doesn't believe the root"), "{why}");
}

/// Its copies would start from a root the feed never leads on from.
#[test]
fn a_release_that_ships_a_root_from_another_feed_is_refused() {
    let desk = published();
    desk.succeed(&change_root(&[]));
    let other = published();
    let root = fs::read_to_string(other.path("root.json")).unwrap();
    let mut release = desk.release("0.3.0");
    release.update_from("https://updates.fennecracing.com/overlays/", &root);
    fs::remove_dir_all(desk.path("release")).unwrap();
    release.write(&desk.path("release"));
    ship_root(&desk, 2);

    let digest = desk.approval();
    let why = desk.refuse(&desk.promote("0.3.0", &[("--approve", &digest)]));

    assert!(why.contains("doesn't believe the root"), "{why}");
    let copies = names(&desk.path("feed/targets"));
    assert!(copies.iter().all(|name| name.ends_with(&package("0.2.0"))));
}
