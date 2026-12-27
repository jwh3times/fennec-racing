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

/// A program of Edge's, which comes with Windows, with its signature's timestamp
/// hidden. The signature doesn't cover the timestamp, so it stays valid for as
/// long as its certificate. [`signed`] won't do: Windows also lists that
/// program in a catalogue, which has a timestamp of its own.
fn signed_without_timestamp() -> Vec<u8> {
    /// What marks a timestamp in a signature: 1.3.6.1.4.1.311.3.3.1.
    const MARK: &[u8] = b"\x06\x0a\x2b\x06\x01\x04\x01\x82\x37\x03\x03\x01";
    let programs = std::env::var("ProgramFiles(x86)").unwrap();
    let edge = format!(r"{programs}\Microsoft\Edge\Application\msedge_proxy.exe");
    let mut program = fs::read(edge).unwrap();
    let marks: Vec<usize> = (0..program.len() - MARK.len())
        .filter(|&at| program[at..].starts_with(MARK))
        .collect();
    assert!(!marks.is_empty(), "Edge's signature has no timestamp");
    for at in marks {
        program[at + MARK.len() - 1] = 0x7f;
    }
    program
}

/// A release whose every program is signed.
fn release(desk: &Desk, version: &str) -> Release {
    let mut release = desk.release(version);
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
    let mut release = release(&desk, "1.0.0");
    write(&desk, &mut release);

    desk.succeed(&promote(&desk, "1.0.0", &desk.approval(), PUBLISHER));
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
        let mut release = release(&desk, version);
        write(&desk, &mut release);

        let digest = desk.approval();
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
        let mut release = release(&desk, "1.0.0");
        change(&mut release);
        write(&desk, &mut release);

        let digest = desk.approval();
        let why = desk.refuse(&promote(&desk, "1.0.0", &digest, PUBLISHER));

        assert!(why.contains(name), "{name}: {why}");
    }
}

/// A changed program still names who signed it, so the name isn't enough.
#[test]
fn a_program_changed_since_it_was_signed_is_refused() {
    let desk = Desk::with_feed();
    let mut release = release(&desk, "1.0.0");
    for (name, contents) in &mut release.app {
        if name.ends_with(".exe") {
            contents[0x400] ^= 1;
        }
    }
    write(&desk, &mut release);

    // Whoever Windows says signed the changed file, once it has to look inside.
    let digest = desk.approval();
    let why = desk.refuse(&promote(
        &desk,
        "1.0.0",
        &digest,
        "Microsoft Windows Publisher",
    ));

    let reason = "signature HashMismatch, timestamp True, signer \"Microsoft Windows Publisher\"";
    assert!(why.contains(reason), "{why}");
}

/// Without a timestamp a signature ends with its certificate, so Windows would
/// come to refuse a release that was fine when it was promoted.
#[test]
fn a_signature_without_a_timestamp_is_refused() {
    let desk = Desk::with_feed();
    let mut release = release(&desk, "1.0.0");
    let program = signed_without_timestamp();
    for (name, contents) in &mut release.app {
        if name.ends_with(".exe") {
            contents.clone_from(&program);
        }
    }
    write(&desk, &mut release);

    let digest = desk.approval();
    let why = desk.refuse(&promote(&desk, "1.0.0", &digest, "Microsoft Corporation"));

    let reason = "timestamp False, signer \"Microsoft Corporation\"";
    assert!(why.contains(reason), "{why}");
}

#[test]
fn an_unsigned_installer_is_refused() {
    let desk = Desk::with_feed();
    let release = release(&desk, "1.0.0");
    release.write(&desk.path("release"));

    let why = desk.refuse(&promote(&desk, "1.0.0", &desk.approval(), PUBLISHER));

    assert!(why.contains("Setup.exe"), "{why}");
}

#[test]
fn another_publishers_signature_is_refused() {
    // A release before 1.0 that claims a publisher is held to it.
    for version in ["1.0.0", "0.9.0"] {
        let desk = Desk::with_feed();
        let mut release = release(&desk, version);
        write(&desk, &mut release);

        let digest = desk.approval();
        let why = desk.refuse(&promote(&desk, version, &digest, "Microsoft"));

        assert!(why.contains("Microsoft Windows"), "{version}: {why}");
    }
}

#[test]
fn an_unsigned_release_before_1_0_is_promoted_with_a_warning() {
    let desk = Desk::with_feed();
    let release = desk.release("0.2.0");
    release.write(&desk.path("release"));

    let output = desk.run(&desk.promote("0.2.0", &[("--approve", &desk.approval())]));

    let warning = common::stderr(&output);
    assert!(output.status.success(), "{warning}");
    assert!(warning.contains("isn't signed for Windows"), "{warning}");
}
