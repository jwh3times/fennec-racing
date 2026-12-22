//! Seam 1: tapes written before Fennec Racing play beside the `.fennec-tape`
//! files written now, and are never changed.
//!
//! `fixtures/reo-tape-v1.bin` is a whole `.reo-tape`, version 1, that the last
//! writer of that format made from the synthetic script in `common`. It isn't
//! a recording. Never regenerate it: today's writer can't write the format.

mod common;

use std::time::Duration;

use common::{
    Expected, REVISION_2_AT, SESSION_1, SESSION_2, TempFile, elapsed_of, index_start,
    record_script, record_to, temp_path,
};
use fennec_irsdk::{Client, Frame, Update};
use fennec_tape::{Error, Format, Player, Record, TapeWriter};

const LEGACY: &[u8] = include_bytes!("fixtures/reo-tape-v1.bin");

/// `bytes` in a file of their own.
fn tape_file(name: &str, bytes: &[u8]) -> TempFile {
    let tape = TempFile(temp_path(name));
    std::fs::write(&tape.0, bytes).unwrap();
    tape
}

/// What the script behind the fixture holds.
fn scripted() -> Expected {
    record_script(&mut TapeWriter::new(Vec::new()).unwrap())
}

/// Every record a tape plays, and every row with its tick.
fn play(player: &mut Player) -> (Vec<Record>, Vec<(i32, Vec<u8>)>) {
    let mut client = Client::new(player.memory());
    let mut frame = Frame::default();
    let (mut records, mut rows) = (Vec::new(), Vec::new());
    while let Some(record) = player.next_record().unwrap() {
        records.push(record);
        if let Record::Frame { .. } = record {
            let update = client.poll(&mut frame).unwrap();
            assert!(matches!(update, Update::NewFrame { .. }), "{update:?}");
            rows.push((frame.tick, frame.row.clone()));
        }
    }
    (records, rows)
}

#[test]
fn a_new_recording_is_a_version_1_fennec_tape() {
    let tape = TempFile(temp_path("new.fennec-tape"));
    let expected = record_to(&tape.0);

    let bytes = std::fs::read(&tape.0).unwrap();
    assert_eq!(&bytes[..10], b"FENNTAPE\x01\x00");
    assert_eq!(&bytes[bytes.len() - 8..], b"FENNINDX");
    let mut player = Player::open(&tape.0).unwrap();
    assert_eq!(player.format(), Format::Fennec);
    assert!(player.has_index());
    assert_eq!(play(&mut player).0, expected.records);
}

#[test]
fn a_legacy_tape_plays_every_record_and_row() {
    let expected = scripted();
    let tape = tape_file("legacy.reo-tape", LEGACY);
    let mut player = Player::open(&tape.0).unwrap();
    assert_eq!(player.format(), Format::LegacyReo);
    let (records, rows) = play(&mut player);
    assert_eq!(records, expected.records);
    assert!(rows == expected.rows, "the legacy rows differ");
    assert!(
        std::fs::read(&tape.0).unwrap() == LEGACY,
        "playing changed the original"
    );
}

#[test]
fn a_legacy_tape_jumps_to_the_session_in_force() {
    let tape = tape_file("legacy-jump.reo-tape", LEGACY);
    let mut player = Player::open(&tape.0).unwrap();
    assert!(player.has_index());
    for (tick, session) in [(200, SESSION_2), (REVISION_2_AT - 5, SESSION_1)] {
        player.seek(elapsed_of(tick)).unwrap();
        let mut client = Client::new(player.memory());
        player.next_record().unwrap().unwrap();
        let mut frame = Frame::default();
        client.poll(&mut frame).unwrap();
        assert_eq!(frame.tick, tick);
        assert_eq!(client.session_info().unwrap().0, session);
    }
    assert!(
        std::fs::read(&tape.0).unwrap() == LEGACY,
        "jumping changed the original"
    );
}

#[test]
fn a_legacy_tape_converts_to_a_fennec_tape_that_plays_the_same() {
    let expected = scripted();
    let old = tape_file("legacy-convert.reo-tape", LEGACY);
    let new = TempFile(temp_path("converted.fennec-tape"));
    let file = std::fs::File::create(&new.0).unwrap();
    let converted = fennec_tape::convert(&old.0, file).unwrap();
    assert!(!converted.dropped_cut_block);
    drop(converted);

    let mut player = Player::open(&new.0).unwrap();
    assert_eq!(player.format(), Format::Fennec);
    assert!(player.has_index());
    let (records, rows) = play(&mut player);
    assert_eq!(records, expected.records);
    assert!(rows == expected.rows, "the converted rows differ");
    assert!(
        std::fs::read(&old.0).unwrap() == LEGACY,
        "converting changed the original"
    );
}

/// Playing, jumping and converting work on a file that can't be written to,
/// and re-indexing one is refused for what it is, not for failing to write.
#[test]
fn a_read_only_legacy_tape_is_enough() {
    let tape = tape_file("legacy-read-only.reo-tape", LEGACY);
    let set_read_only = |on| {
        let mut permissions = std::fs::metadata(&tape.0).unwrap().permissions();
        permissions.set_readonly(on);
        std::fs::set_permissions(&tape.0, permissions).unwrap();
    };
    set_read_only(true);
    let result = (|| {
        let mut player = Player::open(&tape.0)?;
        while player.next_record()?.is_some() {}
        player.seek(Duration::ZERO)?;
        fennec_tape::convert(&tape.0, Vec::new()).map(|_| ())
    })();
    let reindexed = fennec_tape::reindex(&tape.0);
    set_read_only(false); // Windows won't delete a read-only file.
    result.unwrap();
    assert!(
        matches!(reindexed, Err(Error::LegacyReadOnly)),
        "{reindexed:?}"
    );
}

/// Re-indexing writes into the file, so a legacy tape is refused, whole or
/// cut off. Converting recovers a cut one into a new file instead.
#[test]
fn a_legacy_tape_is_never_reindexed_in_place() {
    let cut = &LEGACY[..index_start(LEGACY) - 40];
    for (name, bytes) in [("whole.reo-tape", LEGACY), ("cut.reo-tape", cut)] {
        let tape = tape_file(&format!("legacy-reindex-{name}"), bytes);
        let error = fennec_tape::reindex(&tape.0).unwrap_err();
        assert!(matches!(error, Error::LegacyReadOnly), "{name}: {error:?}");
        assert!(
            std::fs::read(&tape.0).unwrap() == bytes,
            "{name}: re-indexing changed the original"
        );
    }

    let old = tape_file("legacy-cut.reo-tape", cut);
    let new = TempFile(temp_path("recovered.fennec-tape"));
    let file = std::fs::File::create(&new.0).unwrap();
    assert!(
        fennec_tape::convert(&old.0, file)
            .unwrap()
            .dropped_cut_block,
        "the cut block is reported"
    );
    let mut player = Player::open(&new.0).unwrap();
    assert!(player.has_index());
    assert_eq!(play(&mut player).1.len(), 237, "the four whole blocks");
}

#[test]
fn an_unsupported_legacy_version_is_refused() {
    let mut bytes = LEGACY.to_vec();
    bytes[8..10].copy_from_slice(&2u16.to_le_bytes());
    let tape = tape_file("legacy-major-2.reo-tape", &bytes);
    let error = Player::open(&tape.0).err().expect("refused");
    assert!(
        matches!(error, Error::UnsupportedVersion { found: 2 }),
        "{error:?}"
    );
}

/// The header says which format a tape is in, and an index of the other
/// format isn't its index: the tape plays, but can't jump.
#[test]
fn an_index_of_the_other_format_is_not_trusted() {
    let new = TempFile(temp_path("mixed-source.fennec-tape"));
    let expected = record_to(&new.0);
    let current = std::fs::read(&new.0).unwrap();
    for (name, bytes, other) in [
        ("mixed.reo-tape", LEGACY, b"FENNINDX"),
        ("mixed.fennec-tape", &current, b"REOINDEX"),
    ] {
        let mut mixed = bytes.to_vec();
        let at = mixed.len() - 8;
        mixed[at..].copy_from_slice(other);
        let tape = tape_file(name, &mixed);
        let mut player = Player::open(&tape.0).unwrap();
        assert!(!player.has_index(), "{name}");
        assert_eq!(play(&mut player).0, expected.records, "{name}");
    }
}

/// The index lists every block, so one whose kind was damaged isn't mistaken
/// for the end of the blocks or for a newer chunk to skip, which would lose
/// its records without a word.
#[test]
fn a_block_damaged_into_another_kind_is_an_error() {
    let new = TempFile(temp_path("kind-source.fennec-tape"));
    record_to(&new.0);
    let current = std::fs::read(&new.0).unwrap();
    for (name, bytes) in [("kind.reo-tape", LEGACY), ("kind.fennec-tape", &current)] {
        // Past the file header and the whole first chunk.
        let first_len = u32::from_le_bytes(bytes[36..40].try_into().unwrap()) as usize;
        let second = 32 + 8 + first_len;
        assert_eq!(bytes[second..second + 4], 1u32.to_le_bytes(), "a block");
        for kind in [2u32, 77] {
            let mut damaged = bytes.to_vec();
            damaged[second..second + 4].copy_from_slice(&kind.to_le_bytes());
            let tape = tape_file(name, &damaged);
            let mut player = Player::open(&tape.0).unwrap();
            let played = loop {
                match player.next_record() {
                    Ok(Some(_)) => {}
                    Ok(None) => break Ok(()),
                    Err(e) => break Err(e),
                }
            };
            assert!(played.is_err(), "{name}: kind {kind} played to an end");
            let converted = fennec_tape::convert(&tape.0, Vec::new());
            assert!(converted.is_err(), "{name}: kind {kind} converted");
        }
    }
}

/// None of the cuts falls between two blocks, and every block is checksummed,
/// so each is an error.
#[test]
fn a_damaged_legacy_tape_gives_an_error_not_a_panic() {
    let read = |bytes: &[u8]| -> Result<(), Error> {
        let tape = tape_file("legacy-damaged.reo-tape", bytes);
        let mut player = Player::open(&tape.0)?;
        while player.next_record()?.is_some() {}
        Ok(())
    };
    read(LEGACY).unwrap();
    for len in (0..index_start(LEGACY)).step_by(211) {
        assert!(read(&LEGACY[..len]).is_err(), "cut at {len} unnoticed");
    }
    let first_block_data = 32 + 8 + 24;
    for at in (first_block_data..first_block_data + 1500).step_by(97) {
        let mut bytes = LEGACY.to_vec();
        bytes[at] ^= 0xFF;
        assert!(read(&bytes).is_err(), "byte {at} was flipped unnoticed");
    }
}
