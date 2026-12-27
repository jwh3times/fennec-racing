//! The Windows signature every program has to carry from 1.0.
//!
//! No certificate of ours is needed: a program that comes with Windows stands
//! in for a signed one, and Microsoft for the publisher.

#![cfg(windows)]

mod common;

use std::fs;

use common::Desk;
use common::release::Release;

const PUBLISHER: &str = "Microsoft Windows";

/// A small program signed by [`PUBLISHER`].
fn signed() -> Vec<u8> {
    let windows = std::env::var("SystemRoot").unwrap();
    fs::read(format!(r"{windows}\System32\csrss.exe")).unwrap()
}

/// A release whose every program is signed.
fn release(version: &str) -> Release {
    let mut release = Release::new(version);
    for (name, contents) in &mut release.app {
        if name.ends_with(".exe") {
            *contents = signed();
        }
    }
    release
}

/// Writes `release` with an installer that is signed around the package.
fn write(desk: &Desk, release: &mut Release) {
    let package = release.package();
    release.installer = signed_around(&package);
    // The installer already holds it.
    release.write_with(&desk.path("release"), &release.portable(), b"");
}

/// A signed program with `bytes` in it, which stays validly signed because they
/// are in the one part of a program its signature doesn't cover.
fn signed_around(bytes: &[u8]) -> Vec<u8> {
    let mut program = signed();
    let read = |program: &[u8], at: usize| {
        u32::from_le_bytes(program[at..at + 4].try_into().unwrap()) as usize
    };
    // Where a 64-bit program's headers say its certificates are, and their size.
    let directory = read(&program, 0x3c) + 24 + 112 + 4 * 8;
    let (table, size) = (read(&program, directory), read(&program, directory + 4));
    assert_eq!(table + size, program.len(), "the certificates aren't last");
    let length = read(&program, table);
    program.extend_from_slice(bytes);
    program.resize(program.len().next_multiple_of(8), 0);
    let added = program.len() - table - size;
    for (at, value) in [(directory + 4, size + added), (table, length + added)] {
        program[at..at + 4].copy_from_slice(&u32::try_from(value).unwrap().to_le_bytes());
    }
    program
}

/// Promotes what is in the release folder, as signed by `publisher`.
fn promote<'a>(desk: &Desk, version: &'a str, digest: &'a str, publisher: &'a str) -> Vec<&'a str> {
    desk.promote(
        version,
        &[("--approve", digest), ("--publisher", publisher)],
    )
}

#[test]
fn a_signed_release_can_be_promoted_from_1_0() {
    let desk = Desk::with_feed();
    let mut release = release("1.0.0");
    write(&desk, &mut release);

    desk.succeed(&promote(&desk, "1.0.0", &release.digest(), PUBLISHER));
    desk.succeed(&desk.publish(&[]));

    assert_eq!(desk.offered("0.9.0").unwrap().0, "1.0.0");
    let folder = desk.path("release");
    let approval = fs::read(folder.join("release.json")).unwrap();
    let approval: serde_json::Value = serde_json::from_slice(&approval).unwrap();
    assert_eq!(approval["publisher"], PUBLISHER);
    let instructions = fs::read_to_string(folder.join("INSTALL.md")).unwrap();
    assert!(instructions.contains("signed for Windows by **Microsoft Windows**"));
    assert!(!instructions.contains("Run anyway"), "{instructions}");
}

#[test]
fn a_release_from_1_0_needs_a_publisher() {
    for version in ["1.0.0", "1.0.0-beta.1", "2.3.4"] {
        let desk = Desk::with_feed();
        let mut release = release(version);
        write(&desk, &mut release);

        let digest = release.digest();
        let why = desk.refuse(&desk.promote(version, &[("--approve", &digest)]));

        assert!(why.contains("--publisher"), "{version}: {why}");
    }
}

#[test]
fn every_program_needs_the_publishers_signature() {
    let unsigned = |name: &'static str| {
        move |release: &mut Release| {
            release.app.insert(name.to_owned(), b"unsigned".to_vec());
        }
    };
    type Change = Box<dyn Fn(&mut Release)>;
    let changes: [(&str, Change); 5] = [
        (
            "fennec-overlays.exe",
            Box::new(unsigned("fennec-overlays.exe")),
        ),
        ("Squirrel.exe", Box::new(unsigned("Squirrel.exe"))),
        (
            "Fennec Overlays_ExecutionStub.exe",
            Box::new(unsigned("Fennec Overlays_ExecutionStub.exe")),
        ),
        ("extra.DLL", Box::new(unsigned("extra.DLL"))),
        (
            "fennec-cli.exe",
            Box::new(|release| {
                let program = release.app.get_mut("fennec-cli.exe").unwrap();
                program[0x400] ^= 1;
            }),
        ),
    ];
    for (name, change) in changes {
        let desk = Desk::with_feed();
        let mut release = release("1.0.0");
        change(&mut release);
        write(&desk, &mut release);

        let digest = release.digest();
        let why = desk.refuse(&promote(&desk, "1.0.0", &digest, PUBLISHER));

        assert!(why.contains(name), "{name}: {why}");
    }
}

/// A changed program still names who signed it, so the name isn't enough.
#[test]
fn a_program_changed_since_it_was_signed_is_refused() {
    let desk = Desk::with_feed();
    let mut release = release("1.0.0");
    for (name, contents) in &mut release.app {
        if name.ends_with(".exe") {
            contents[0x400] ^= 1;
        }
    }
    write(&desk, &mut release);

    // Whoever Windows says signed the changed file, once it has to look inside.
    let digest = release.digest();
    let why = desk.refuse(&promote(
        &desk,
        "1.0.0",
        &digest,
        "Microsoft Windows Publisher",
    ));

    let reason = "signature HashMismatch, timestamp True, signer \"Microsoft Windows Publisher\"";
    assert!(why.contains(reason), "{why}");
}

#[test]
fn an_unsigned_installer_is_refused() {
    let desk = Desk::with_feed();
    let release = release("1.0.0");
    release.write(&desk.path("release"));

    let why = desk.refuse(&promote(&desk, "1.0.0", &release.digest(), PUBLISHER));

    assert!(why.contains("Setup.exe"), "{why}");
}

#[test]
fn another_publishers_signature_is_refused() {
    // A release before 1.0 that claims a publisher is held to it.
    for version in ["1.0.0", "0.9.0"] {
        let desk = Desk::with_feed();
        let mut release = release(version);
        write(&desk, &mut release);

        let digest = release.digest();
        let why = desk.refuse(&promote(&desk, version, &digest, "Microsoft"));

        assert!(why.contains("Microsoft Windows"), "{version}: {why}");
    }
}

#[test]
fn an_unsigned_release_before_1_0_is_promoted_with_a_warning() {
    let desk = Desk::with_feed();
    let release = Release::new("0.2.0");
    release.write(&desk.path("release"));

    let output = desk.run(&desk.promote("0.2.0", &[("--approve", &release.digest())]));

    let warning = common::stderr(&output);
    assert!(output.status.success(), "{warning}");
    assert!(warning.contains("isn't signed for Windows"), "{warning}");
}
