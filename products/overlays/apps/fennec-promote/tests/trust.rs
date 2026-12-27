//! Who may sign: the keys, and the root that names them.

mod common;

use std::fs;

use common::Desk;

#[test]
fn a_key_is_never_replaced() {
    let desk = Desk::new();
    desk.succeed(&["make-key", "root.key"]);
    let key = fs::read(desk.path("root.key")).unwrap();

    let why = desk.refuse(&["make-key", "root.key"]);

    assert!(why.contains("root.key"), "{why}");
    assert_eq!(fs::read(desk.path("root.key")).unwrap(), key);
}

/// Neither repository may hold a private key, so none is made in a checkout.
#[test]
fn a_key_is_not_made_inside_a_git_checkout() {
    let desk = Desk::new();
    fs::create_dir_all(desk.path("checkout/.git")).unwrap();
    fs::create_dir_all(desk.path("checkout/deep/down")).unwrap();

    let why = desk.refuse(&["make-key", "checkout/deep/down/root.key"]);

    assert!(why.contains("Git checkout"), "{why}");
    assert!(common::names(&desk.path("checkout/deep/down")).is_empty());
}

/// Losing the only copy of the root key would strand every installed copy.
#[test]
fn a_root_needs_a_second_copy_of_its_key() {
    let desk = Desk::new();
    desk.make_keys();
    desk.succeed(&["make-key", "another.key"]);

    for (backup, expected) in [
        ("root.key", "the same file"),
        ("./root.key", "the same file"),
        ("another.key", "isn't a copy"),
        ("missing.key", "can't be read"),
    ] {
        let why = desk.refuse(&desk.make_root(&[("--backup", backup)]));
        assert!(why.contains(expected), "{backup}: {why}");
        assert!(!desk.path("feed").exists(), "{backup}");
    }

    desk.succeed(&desk.make_root(&[]));
}

#[test]
fn each_role_has_a_key_of_its_own() {
    let desk = Desk::new();
    desk.make_keys();

    for change in [
        ("--promotion-key", "root.key.pub"),
        ("--online-key", "root.key.pub"),
        ("--online-key", "promotion.key.pub"),
    ] {
        let why = desk.refuse(&desk.make_root(&[change]));
        assert!(why.contains("key of its own"), "{change:?}: {why}");
    }
}

#[test]
fn a_feed_keeps_the_root_it_started_with() {
    let desk = Desk::new();
    desk.make_keys();
    desk.succeed(&desk.make_root(&[]));
    let root = fs::read(desk.path("feed/metadata/1.root.json")).unwrap();

    let why = desk.refuse(&desk.make_root(&[]));

    assert!(why.contains("already has a root"), "{why}");
    let after = fs::read(desk.path("feed/metadata/1.root.json")).unwrap();
    assert_eq!(after, root);
}

/// The root can only be made once, so it is the last thing written.
#[test]
fn a_root_whose_reference_can_not_be_written_can_be_made_again() {
    let desk = Desk::new();
    desk.make_keys();

    let why = desk.refuse(&desk.make_root(&[("--reference", "nowhere/release-key.txt")]));
    assert!(why.contains("nowhere"), "{why}");

    desk.succeed(&desk.make_root(&[]));
    assert!(desk.path("release-key.txt").exists());
}

/// The reference is what a driver compares, so it has to name the promotion key
/// and give the fingerprint OpenSSH gives.
#[test]
fn the_key_reference_names_the_promotion_key() {
    let desk = Desk::new();
    desk.make_keys();

    let printed = desk.succeed(&desk.make_root(&[]));

    let public = fs::read_to_string(desk.path("promotion.key.pub")).unwrap();
    let key = public.split_whitespace().nth(1).unwrap();
    assert_eq!(
        fs::read_to_string(desk.path("release-key.txt")).unwrap(),
        format!("fennec-racing ssh-ed25519 {key}\n")
    );
    let openssh = desk.ssh_keygen(&["-l", "-f", "promotion.key.pub"]);
    let fingerprint = openssh.split(' ').nth(1).unwrap();
    assert!(fingerprint.starts_with("SHA256:"), "{openssh}");
    assert_eq!(printed, format!("The promotion key is {fingerprint}\n"));
}

#[test]
fn a_public_key_that_is_not_whole_is_refused() {
    let desk = Desk::new();
    desk.make_keys();
    let public = fs::read_to_string(desk.path("promotion.key.pub")).unwrap();
    let (kind, key) = public.trim().split_once(' ').unwrap();
    for (what, damaged) in [
        ("another kind", format!("ssh-rsa {key}")),
        // The kind inside the key, and not only the word in front of it.
        (
            "another kind inside",
            format!("{kind} {}", key.replacen("NzaC1", "NzaC2", 1)),
        ),
        ("cut short", format!("{kind} {}", &key[..40])),
        ("no key", kind.to_owned()),
    ] {
        assert_ne!(damaged, public.trim(), "{what}");
        fs::write(desk.path("damaged.pub"), damaged).unwrap();

        let why = desk.refuse(&desk.make_root(&[("--promotion-key", "damaged.pub")]));

        assert!(why.contains("isn't an Ed25519 public key"), "{what}: {why}");
        assert!(!desk.path("feed").exists(), "{what}");
    }
}
