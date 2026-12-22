//! The overlay app as built. It draws over the desktop once it starts, so this
//! runs only what it answers before that.
#![cfg(windows)]

use std::process::{Command, Output};

use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Threading::CreateMutexW;
use windows::core::w;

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
fn a_bad_speed_is_refused_in_the_apps_name() {
    let output = app(&["--tape", "missing.fennec-tape", "--speed", "0"]);
    assert!(!output.status.success(), "{output:?}");
    let error = String::from_utf8(output.stderr).unwrap();
    assert_eq!(error.trim_end(), "fennec-overlays: --speed must be above 0");
}

/// Race Engineer Overlays holds this lock while it runs, and shares its
/// settings folder with this app until the installer separates them (#45).
#[test]
fn it_refuses_to_run_beside_race_engineer_overlays() {
    // SAFETY: creates or opens a named mutex, as the old app does.
    let lock = unsafe { CreateMutexW(None, false, w!(r"Local\reo-app")) }.unwrap();

    // Without the lock it would go on to its settings and log, and then stop
    // at the missing tape: keep that away from the real folders.
    let folder = std::env::temp_dir().join(format!("fennec-overlays-exe-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_fennec-overlays"))
        .args(["--tape", "missing.fennec-tape"])
        .env("APPDATA", &folder)
        .env("LOCALAPPDATA", &folder)
        .output()
        .unwrap();
    let left = std::fs::read_dir(&folder).unwrap().count();
    std::fs::remove_dir_all(&folder).ok();
    // SAFETY: closes the handle opened above, once.
    unsafe { CloseHandle(lock) }.unwrap();

    let error = String::from_utf8(output.stderr).unwrap();
    assert_eq!(error.trim_end(), "fennec-overlays: already running");
    assert_eq!(left, 0, "it opened its settings or log");
}
