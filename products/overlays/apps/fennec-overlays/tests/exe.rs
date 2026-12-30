//! The overlay app as built. It draws over the desktop once it starts, so this
//! runs only what it does before that: with a tape that doesn't exist, it
//! takes its locks, opens its log, finds its settings and stops.
#![cfg(windows)]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::{Mutex, MutexGuard};

use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Threading::CreateMutexW;
use windows::core::HSTRING;

fn app(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_fennec-overlays"))
        .args(args)
        .output()
        .unwrap()
}

/// A driver's `%APPDATA%` and `%LOCALAPPDATA%`, away from the real ones.
///
/// The app's locks are for the whole Windows session, so tests that get as far
/// as them take turns, each holding `_turn`. They fail if an overlay is
/// running on this PC.
struct Pc {
    folder: PathBuf,
    _turn: MutexGuard<'static, ()>,
}

impl Pc {
    fn new(test: &str) -> Pc {
        static TURN: Mutex<()> = Mutex::new(());
        // A test that failed holding it has nothing to spoil.
        let turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
        let folder =
            std::env::temp_dir().join(format!("fennec-overlays-exe-{test}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        for name in ["Roaming", "Local"] {
            std::fs::create_dir_all(folder.join(name)).unwrap();
        }
        Pc {
            folder,
            _turn: turn,
        }
    }

    fn appdata(&self) -> PathBuf {
        self.folder.join("Roaming")
    }

    fn local(&self) -> PathBuf {
        self.folder.join("Local")
    }

    /// Fennec Overlays' settings folder.
    fn settings(&self) -> PathBuf {
        self.appdata().join("Fennec Racing").join("Overlays")
    }

    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_fennec-overlays"))
            .args(args)
            .env("APPDATA", self.appdata())
            .env("LOCALAPPDATA", self.local())
            .output()
            .unwrap()
    }

    /// Whether the app has written anything.
    fn is_untouched(&self) -> bool {
        [self.appdata(), self.local()]
            .iter()
            .all(|folder| std::fs::read_dir(folder).unwrap().count() == 0)
    }
}

impl Drop for Pc {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

const NO_TAPE: &[&str] = &["--tape", "missing.fennec-tape"];

fn stderr(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).unwrap()
}

#[test]
fn help_identifies_the_app_and_points_to_its_tray_settings() {
    let output = app(&["--help"]);
    assert!(output.status.success(), "{output:?}");
    let help = String::from_utf8(output.stdout).unwrap();
    assert!(help.contains("Fennec Overlays"), "{help}");
    assert!(help.contains("Open settings folder"), "{help}");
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
    assert_eq!(
        stderr(&output).trim_end(),
        "Fennec Overlays: --speed must be above 0"
    );
}

/// Race Engineer Overlays holds the first lock while it runs, and Fennec
/// Overlays both.
#[test]
fn it_leaves_without_touching_a_file_while_either_overlay_runs() {
    let pc = Pc::new("locks");
    for name in [r"Local\reo-app", r"Local\FennecRacing.Overlays"] {
        // SAFETY: creates or opens a named mutex, as a running overlay does.
        let lock = unsafe { CreateMutexW(None, false, &HSTRING::from(name)) }.unwrap();
        let output = pc.run(NO_TAPE);
        // SAFETY: closes the handle opened above, once.
        unsafe { CloseHandle(lock) }.unwrap();

        assert!(output.status.success(), "{name}: {output:?}");
        assert_eq!(
            stderr(&output).trim_end(),
            "Fennec Overlays: already running",
            "{name}"
        );
        assert!(pc.is_untouched(), "{name}: it opened its settings or log");
    }
}

const SHIPPED_LAYOUT: &str = include_str!("../../../data/layout.toml");
const SHIPPED_THEME: &str = include_str!("../../../data/theme.toml");

fn text(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

#[test]
fn a_new_drivers_files_and_log_are_in_the_fennec_folders() {
    let pc = Pc::new("new-driver");
    let output = pc.run(NO_TAPE);
    assert!(!output.status.success(), "it found the tape: {output:?}");

    assert_eq!(text(&pc.settings().join("layout.toml")), SHIPPED_LAYOUT);
    assert_eq!(text(&pc.settings().join("theme.toml")), SHIPPED_THEME);
    let log = pc
        .local()
        .join(r"Fennec Racing\Overlays\logs\fennec-overlays.log");
    assert!(text(&log).contains("missing.fennec-tape"));
    assert!(text(&log).contains("Fennec Overlays: wrote the default theme.toml"));
    for folder in [pc.appdata(), pc.local()] {
        let old = folder.join("reo");
        assert!(!old.exists(), "it made {}", old.display());
    }
}

/// What a build from before Fennec Racing left, with a driver's changes.
const OLD_LAYOUT: &str = include_str!("../fixtures/layout-v1.toml");
const OLD_THEME: &str = include_str!("../fixtures/theme-v1.toml");

#[test]
fn a_race_engineer_overlays_drivers_files_are_copied_and_the_originals_left() {
    let pc = Pc::new("returning-driver");
    let old = pc.appdata().join("reo");
    std::fs::create_dir(&old).unwrap();
    std::fs::write(old.join("layout.toml"), OLD_LAYOUT).unwrap();
    std::fs::write(old.join("theme.toml"), OLD_THEME).unwrap();

    pc.run(NO_TAPE);
    for folder in [pc.settings(), old] {
        assert_eq!(text(&folder.join("layout.toml")), OLD_LAYOUT);
        assert_eq!(text(&folder.join("theme.toml")), OLD_THEME);
    }
}

#[test]
fn no_default_takes_the_place_of_an_old_file_still_to_be_copied() {
    let pc = Pc::new("held");
    let old = pc.appdata().join("reo");
    std::fs::create_dir(&old).unwrap();
    std::fs::write(old.join("theme.toml"), "version = 2\n").unwrap();

    let output = pc.run(NO_TAPE);
    let log = stderr(&output);
    assert!(log.contains("the old theme.toml isn't copied yet"), "{log}");
    assert!(!pc.settings().join("theme.toml").exists());
    assert_eq!(text(&pc.settings().join("layout.toml")), SHIPPED_LAYOUT);

    std::fs::write(old.join("theme.toml"), OLD_THEME).unwrap();
    pc.run(NO_TAPE);
    assert_eq!(text(&pc.settings().join("theme.toml")), OLD_THEME);
}

/// A driver who went back to an older version, with their old files still there.
#[test]
fn a_newer_versions_layout_is_kept_and_the_default_used() {
    let pc = Pc::new("went-back");
    pc.run(NO_TAPE);
    let old = pc.appdata().join("reo");
    std::fs::create_dir(&old).unwrap();
    std::fs::write(old.join("layout.toml"), OLD_LAYOUT).unwrap();
    let newer = "version = 2\nanything = \"else\"\n";
    std::fs::write(pc.settings().join("layout.toml"), newer).unwrap();

    let log = stderr(&pc.run(NO_TAPE));

    let kept = "layout.version-2.toml";
    assert!(log.contains(&format!("kept it as {kept}")), "{log}");
    assert_eq!(text(&pc.settings().join(kept)), newer);
    assert_eq!(text(&pc.settings().join("layout.toml")), SHIPPED_LAYOUT);
}

/// Velopack starts the app with these while it installs, updates and
/// uninstalls it, and waits for it to finish.
#[test]
fn it_answers_each_velopack_hook_and_touches_nothing() {
    let pc = Pc::new("hooks");
    for hook in ["install", "updated", "obsolete", "uninstall"] {
        let output = pc.run(&[&format!("--veloapp-{hook}"), "0.1.0"]);
        assert!(output.status.success(), "{hook}: {output:?}");
        assert_eq!(stderr(&output), "", "{hook}");
        assert!(pc.is_untouched(), "{hook}: it opened its settings or log");
    }
}
