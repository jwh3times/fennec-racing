//! The CLI as built: its name, and the commands that read and convert a tape
//! written before Fennec Racing.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// A synthetic version 1 `.reo-tape`, described in `fennec-tape`'s
/// `tests/compatibility.rs`.
const LEGACY: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../crates/tape/tests/fixtures/reo-tape-v1.bin"
);
/// What `check` counts in it.
const RECORDS: &str = "257 frames, 2 session revisions, 1 gaps, 1 disconnects";

fn cli(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_fennec-cli"))
        .args(args)
        .output()
        .unwrap()
}

fn stdout(output: &Output) -> String {
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout.clone()).unwrap()
}

/// A folder of the test's own, removed when it ends.
struct Folder(PathBuf);

impl Folder {
    fn new(test: &str) -> Self {
        let name = format!("fennec-cli-test-{test}-{}", std::process::id());
        let path = std::env::temp_dir().join(name);
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn file(&self, name: &str) -> String {
        self.0.join(name).to_str().unwrap().to_owned()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).ok();
    }
}

#[test]
fn it_reports_its_name_and_version() {
    let expected = format!("fennec-cli {}", env!("CARGO_PKG_VERSION"));
    assert_eq!(stdout(&cli(&["--version"])).trim_end(), expected);
    assert!(stdout(&cli(&["--help"])).contains("Usage: fennec-cli"));
}

#[test]
fn check_replays_a_legacy_tape() {
    let report = stdout(&cli(&["check", LEGACY]));
    assert!(report.contains(RECORDS), "{report}");
    assert!(report.contains("257 snapshots published"), "{report}");
}

#[test]
fn record_converts_a_legacy_tape_and_leaves_it_alone() {
    let folder = Folder::new("convert");
    let (old, new) = (folder.file("old.reo-tape"), folder.file("new.fennec-tape"));
    let legacy = std::fs::read(LEGACY).unwrap();
    std::fs::write(&old, &legacy).unwrap();

    stdout(&cli(&["record", "--tape", &old, "--out", &new]));

    assert!(std::fs::read(&new).unwrap().starts_with(b"FENNTAPE"));
    assert!(stdout(&cli(&["check", &new])).contains(RECORDS));
    assert!(
        std::fs::read(&old).unwrap() == legacy,
        "the original changed"
    );
}

#[test]
fn record_never_overwrites_a_tape() {
    let folder = Folder::new("overwrite");
    let out = folder.file("kept.fennec-tape");
    std::fs::write(&out, b"already here").unwrap();

    let output = cli(&["record", "--tape", LEGACY, "--out", &out]);

    assert!(!output.status.success());
    let error = String::from_utf8(output.stderr).unwrap();
    assert!(
        error.contains("fennec-cli never overwrites a tape"),
        "{error}"
    );
    assert_eq!(std::fs::read(Path::new(&out)).unwrap(), b"already here");
}
