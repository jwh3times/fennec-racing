//! Promoting a release: what an installed copy is offered, and what is refused
//! before anything is signed.

mod common;

use std::fs;
use std::path::Path;

use common::release::{CHECKED, Files, INSTALLER, PORTABLE, Release, SUMS};
use common::{Desk, names};

#[test]
fn a_promoted_release_reaches_installed_copies_once_published() {
    let desk = Desk::with_feed();
    let release = desk.release("0.2.0");
    release.write(&desk.path("release"));

    // As Windows prints it.
    let digest = desk.approval().to_uppercase();
    desk.succeed(&desk.promote("0.2.0", &[("--approve", &digest)]));
    assert_eq!(desk.offered("0.1.0"), None, "it was offered too early");
    desk.succeed(&desk.publish(&[]));

    let (version, package) = desk.offered("0.1.0").unwrap();
    assert_eq!(version, "0.2.0");
    assert_eq!(package, release.package());
}

/// Checks the release in `release` is refused, with nothing signed or copied.
#[track_caller]
fn assert_refused(desk: &Desk, args: &[&str], what: &str, expected: &str) {
    let before = (
        names(&desk.path("feed/metadata")),
        names(&desk.path("feed/targets")),
    );

    let why = desk.refuse(args);

    assert!(why.contains(expected), "{what}: {why}");
    let after = (
        names(&desk.path("feed/metadata")),
        names(&desk.path("feed/targets")),
    );
    assert_eq!(after, before, "{what}");
    for signed in ["release.json", "release.json.sig", "INSTALL.md"] {
        assert!(
            !desk.path("release").join(signed).exists(),
            "{what}: {signed}"
        );
    }
}

#[test]
fn nothing_is_signed_unless_the_tested_files_are_named() {
    let desk = Desk::with_feed();
    let release = desk.release("0.2.0");
    release.write(&desk.path("release"));

    // The digest is printed, to compare with the one that was tested.
    let digest = desk.approval();
    assert_refused(&desk, &desk.promote("0.2.0", &[]), "no approval", &digest);
    // The package's own digest says nothing about the installer.
    for wrong in [release.digest().as_str(), &digest[..63], ""] {
        let args = desk.promote("0.2.0", &[("--approve", wrong)]);
        assert_refused(&desk, &args, wrong, "aren't the files you approved");
    }
}

/// Every copy that installs it relies on it to install the next one.
#[test]
fn a_release_with_the_update_check_of_another_is_refused() {
    let desk = Desk::with_feed();
    let release = |version| desk.release(version).write(&desk.path("release"));
    release("0.3.0");
    let other = fs::read(desk.path("release").join(CHECKED)).unwrap();
    fs::remove_dir_all(desk.path("release")).unwrap();
    release("0.2.0");
    let approval = desk.approval();
    let args = desk.promote("0.2.0", &[("--approve", &approval)]);

    fs::write(desk.path("release").join(CHECKED), other).unwrap();

    assert_refused(&desk, &args, "a pass for other files", "check-update.mjs");
}

/// Copies that installed it would refuse every later update, or never look.
#[test]
fn a_release_that_would_not_get_the_next_one_is_refused() {
    let desk = Desk::with_feed();
    let other = fs::read_to_string(Desk::with_feed().path("root.json")).unwrap();
    let ours = fs::read_to_string(desk.path("root.json")).unwrap();
    let real = "https://updates.fennecracing.com/overlays/";
    for (what, feed, root) in [
        ("another root", real, &other),
        ("another feed", "http://127.0.0.1:8080/", &ours),
        ("a feed inside it", &format!("{real}beta/"), &ours),
    ] {
        let mut release = desk.release("0.2.0");
        release.update_from(feed, root);
        release.write(&desk.path("release"));
        let approval = desk.approval();
        let args = desk.promote("0.2.0", &[("--approve", &approval)]);
        assert_refused(&desk, &args, what, "update-feed.json");
    }

    let mut release = desk.release("0.2.0");
    release.app.remove("update-feed.json");
    release.write(&desk.path("release"));
    let approval = desk.approval();
    let args = desk.promote("0.2.0", &[("--approve", &approval)]);
    assert_refused(&desk, &args, "no feed", "update-feed.json");
}

#[test]
fn a_release_without_an_update_check_is_refused() {
    let desk = Desk::with_feed();
    desk.release("0.2.0").write(&desk.path("release"));
    let approval = desk.approval();
    let args = desk.promote("0.2.0", &[("--approve", &approval)]);
    fs::remove_file(desk.path("release").join(CHECKED)).unwrap();

    assert_refused(&desk, &args, "no pass", "check-update.mjs");
}

/// The checksums agree with whatever is in the folder, and an installer that
/// still holds the package can do anything else as well.
#[test]
fn an_installer_changed_after_it_was_tested_is_refused() {
    let desk = Desk::with_feed();
    let mut release = desk.release("0.2.0");
    release.write(&desk.path("release"));
    // What the command says to approve, whatever that covers.
    let why = desk.refuse(&desk.promote("0.2.0", &[]));
    let (_, tested) = why.split_once("--approve ").unwrap();
    let tested = tested.split_whitespace().next().unwrap().to_owned();

    release.installer = b"another installer".to_vec();
    release.write(&desk.path("release"));

    let args = desk.promote("0.2.0", &[("--approve", &tested)]);
    assert_refused(&desk, &args, "installer", "aren't the files you approved");
}

/// Damages a release's folder, and answers what its checksums say afterwards.
type Damage = fn(String, &Path) -> String;

#[test]
fn a_release_whose_checksums_do_not_match_is_refused() {
    let release = Release::new("0.2.0");
    let damages: [(&str, &str, Damage); 5] = [
        ("a changed installer", INSTALLER, |sums, folder| {
            fs::write(folder.join(INSTALLER), b"changed").unwrap();
            sums
        }),
        ("a changed ZIP", PORTABLE, |sums, folder| {
            fs::write(folder.join(PORTABLE), b"changed").unwrap();
            sums
        }),
        ("a missing installer", INSTALLER, |sums, folder| {
            fs::remove_file(folder.join(INSTALLER)).unwrap();
            sums
        }),
        ("a file nobody checksummed", SUMS, |sums, _| {
            sums.lines()
                .skip(1)
                .map(|line| format!("{line}\n"))
                .collect()
        }),
        ("a checksum for something else", SUMS, |sums, _| {
            format!("{sums}{}  other.exe\n", "0".repeat(64))
        }),
    ];
    for (what, expected, damage) in damages {
        let desk = Desk::with_feed();
        release.write(&desk.path("release"));
        let sums = desk.path("release").join(SUMS);
        let damaged = damage(fs::read_to_string(&sums).unwrap(), &desk.path("release"));
        fs::write(sums, damaged).unwrap();
        let digest = desk.approval();

        let args = desk.promote("0.2.0", &[("--approve", &digest)]);
        assert_refused(&desk, &args, what, expected);
    }
}

/// An installed copy believes what is signed and doesn't read the manifest, so
/// this is the only place a wrong one is noticed.
#[test]
fn a_package_whose_manifest_says_something_else_is_refused() {
    for (what, from, to) in [
        (
            "product",
            "FennecRacing.Overlays<",
            "FennecRacing.Insights<",
        ),
        ("version", "<version>0.2.0<", "<version>0.3.0<"),
        ("channel", "<channel>win<", "<channel>beta<"),
        ("system", "<os>win<", "<os>linux<"),
        ("runtime", "<rid>win-x64<", "<rid>win-arm64<"),
        ("architecture", "Architecture>x64<", "Architecture>arm64<"),
        ("no channel", "<channel>win</channel>", ""),
        ("two versions", "<os>", "<version>0.3.0</version><os>"),
        ("not XML", "</package>", ""),
    ] {
        let desk = Desk::with_feed();
        let mut release = desk.release("0.2.0");
        assert!(release.manifest.contains(from), "{what}");
        release.manifest = release.manifest.replacen(from, to, 1);
        release.write(&desk.path("release"));

        let digest = desk.approval();
        let args = desk.promote("0.2.0", &[("--approve", &digest)]);
        assert_refused(&desk, &args, what, "manifest");
    }
}

/// What a driver installs and what an installed copy updates to are one build.
#[test]
fn an_installer_or_zip_of_another_build_is_refused() {
    let release = Release::new("0.2.0");
    let mut rebuilt = Release::new("0.2.0");
    rebuilt
        .app
        .insert("fennec-overlays.exe".into(), b"rebuilt".to_vec());
    let portable = release.portable();
    let changed = |change: fn(&mut Files)| {
        let mut files = release.portable();
        change(&mut files);
        files
    };
    for (what, expected, files, installed) in [
        ("installer", INSTALLER, portable.clone(), rebuilt.package()),
        ("ZIP", PORTABLE, rebuilt.portable(), release.package()),
        (
            "an extra file",
            PORTABLE,
            changed(|files| drop(files.insert("current/extra.dll".into(), Vec::new()))),
            release.package(),
        ),
        (
            "a missing file",
            PORTABLE,
            changed(|files| drop(files.remove("current/LICENSE"))),
            release.package(),
        ),
        (
            "another updater",
            PORTABLE,
            changed(|files| drop(files.insert("Update.exe".into(), b"other".to_vec()))),
            release.package(),
        ),
    ] {
        let desk = Desk::with_feed();
        release.write_with(&desk.path("release"), &files, &installed);

        let digest = desk.approval();
        let args = desk.promote("0.2.0", &[("--approve", &digest)]);
        assert_refused(&desk, &args, what, expected);
    }
}
