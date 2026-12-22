//! The overlay app as built. It draws over the desktop once it starts, so this
//! runs only what it answers before that.
#![cfg(windows)]

use std::process::{Command, Output};

fn app(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_fennec-overlays"))
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn it_reports_its_name_and_version() {
    let output = app(&["--version"]);
    assert!(output.status.success(), "{output:?}");
    let expected = format!("fennec-overlays {}", env!("CARGO_PKG_VERSION"));
    let version = String::from_utf8(output.stdout).unwrap();
    assert_eq!(version.trim_end(), expected);
}

#[test]
fn a_bad_speed_is_refused_under_its_own_name() {
    let output = app(&["--tape", "missing.fennec-tape", "--speed", "0"]);
    assert!(!output.status.success(), "{output:?}");
    let error = String::from_utf8(output.stderr).unwrap();
    assert_eq!(error.trim_end(), "fennec-overlays: --speed must be above 0");
}
