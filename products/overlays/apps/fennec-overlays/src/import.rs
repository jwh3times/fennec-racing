//! The one-time copy of a driver's Race Engineer Overlays settings.
//!
//! It runs before any default is written, with the lock that stops the old app
//! running held. It only reads the old folder, and never replaces a file in
//! the new one, so it is safe to run again after stopping anywhere.

use std::fs;
use std::io::{ErrorKind, Write as _};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};
use windows::Win32::Foundation::ERROR_ALREADY_EXISTS;
use windows::Win32::Storage::FileSystem::{MOVEFILE_WRITE_THROUGH, MoveFileExW};
use windows::core::HSTRING;

use crate::{layout, theme};

/// Whether this build reads a settings file holding this.
type Check = fn(&str) -> Result<()>;

/// The files copied.
const FILES: [(&str, Check); 2] = [
    (layout::FILE, |text| Ok(layout::parse(text).map(drop)?)),
    (theme::FILE, |text| Ok(theme::parse(text).map(drop)?)),
];

/// Written in the new folder once nothing is held back, and what it says.
const DONE: &str = "import-complete";
const DONE_TEXT: &str = "\
Fennec Overlays has looked for settings from Race Engineer Overlays and copied
any it found here. It won't look again.
";

/// Copies each settings file in `from` that `to` doesn't have. Both are
/// copied beside their places and checked before either is put in place.
///
/// The answer names each file held back: one that couldn't be read or copied.
/// The next run tries it again, so nothing else may be written in its place.
pub fn run(from: &Path, to: &Path) -> Vec<&'static str> {
    let mut held = Vec::new();
    let marker = to.join(DONE);
    if marker.exists() {
        return held;
    }
    let transfers = FILES.map(|(name, check)| {
        let transfer = Transfer::of(name, to);
        let staged = transfer.stage(&from.join(name), check);
        (transfer, staged)
    });
    for ((name, _), (transfer, staged)) in FILES.into_iter().zip(transfers) {
        let done = match staged {
            Ok(true) => transfer.finish(),
            Ok(false) => Ok(()),
            Err(e) => Err(e),
        };
        if let Err(e) = done {
            eprintln!(
                "fennec-overlays: the old {name} isn't copied yet; trying again at the next start: {e:#}"
            );
            held.push(name);
        }
        // Gone once in place; otherwise there is nothing more to do with it.
        let _ = fs::remove_file(&transfer.staged);
    }
    if held.is_empty()
        && let Err(e) = fs::write(&marker, DONE_TEXT)
    {
        eprintln!("fennec-overlays: writing {}: {e}", marker.display());
    }
    held
}

/// One file being copied.
struct Transfer {
    /// Where the copy is made: beside its destination, so that moving it there
    /// is one step.
    staged: PathBuf,
    destination: PathBuf,
}

impl Transfer {
    fn of(name: &str, folder: &Path) -> Transfer {
        Transfer {
            staged: folder.join(format!("{name}.importing")),
            destination: folder.join(name),
        }
    }

    /// Copies `from`, and checks the copy is whole and can be read. `false` if
    /// there is nothing to copy, or the driver already has this file.
    fn stage(&self, from: &Path, check: Check) -> Result<bool> {
        if self.destination.exists() {
            return Ok(false);
        }
        let bytes = match fs::read(from) {
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(false),
            read => read.with_context(|| format!("reading {}", from.display()))?,
        };
        let staged = &self.staged;
        let write = || {
            let mut file = fs::File::create(staged)?;
            file.write_all(&bytes)?;
            file.sync_all()?;
            fs::read(staged)
        };
        let copy = write().with_context(|| format!("writing {}", staged.display()))?;
        ensure!(copy == bytes, "{} didn't copy whole", from.display());
        std::str::from_utf8(&copy)
            .map_err(Into::into)
            .and_then(check)
            .with_context(|| format!("in {}", from.display()))?;
        Ok(true)
    }

    /// Moves the copy to its destination, unless a file has come to be there.
    fn finish(&self) -> Result<()> {
        move_new(&self.staged, &self.destination)?;
        Ok(())
    }
}

/// Moves a file to where there is none, in one step. `false` if there is one.
pub fn move_new(from: &Path, to: &Path) -> Result<bool> {
    let destination = to.display();
    let (from, to) = (
        HSTRING::from(from.as_os_str()),
        HSTRING::from(to.as_os_str()),
    );
    // Unlike `fs::rename`, this never replaces a file.
    // SAFETY: moves a file between two paths that outlive the call.
    match unsafe { MoveFileExW(&from, &to, MOVEFILE_WRITE_THROUGH) } {
        Err(e) if e.code() == ERROR_ALREADY_EXISTS.to_hresult() => Ok(false),
        moved => moved
            .map(|()| true)
            .with_context(|| format!("writing {destination}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Frozen files from a build before Fennec Racing: drivers have these.
    const LAYOUT: &str = include_str!("../fixtures/layout-v1.toml");
    const THEME: &str = include_str!("../fixtures/theme-v1.toml");

    /// An old settings folder holding `LAYOUT` and `THEME`, and a new one with
    /// nothing in it.
    struct Folders {
        root: PathBuf,
        old: PathBuf,
        new: PathBuf,
    }

    impl Folders {
        fn new(test: &str) -> Folders {
            let root = std::env::temp_dir().join(format!(
                "fennec-overlays-import-{test}-{}",
                std::process::id()
            ));
            let _ = fs::remove_dir_all(&root);
            let (old, new) = (root.join("old"), root.join("new"));
            fs::create_dir_all(&old).unwrap();
            fs::create_dir_all(&new).unwrap();
            fs::write(old.join("layout.toml"), LAYOUT).unwrap();
            fs::write(old.join("theme.toml"), THEME).unwrap();
            Folders { root, old, new }
        }

        fn new_text(&self, name: &str) -> String {
            fs::read_to_string(self.new.join(name)).unwrap()
        }
    }

    impl Drop for Folders {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    #[test]
    fn a_file_already_in_the_new_folder_is_kept() {
        let folders = Folders::new("kept");
        fs::write(folders.new.join("layout.toml"), "the driver's own").unwrap();
        run(&folders.old, &folders.new);
        assert_eq!(folders.new_text("layout.toml"), "the driver's own");
        assert_eq!(folders.new_text("theme.toml"), THEME, "the other is copied");
    }

    #[test]
    fn a_file_this_build_cannot_read_is_held_until_it_is_fixed() {
        // Whole but for one byte, so that only the text check can refuse it.
        let not_utf8 = [THEME.as_bytes(), b"# Jos\xe9\n"].concat();
        for (test, broken) in [
            ("newer", &b"version = 2\n"[..]),
            ("cut-off", &THEME.as_bytes()[..900]),
            ("empty", b""),
            ("not-utf8", &not_utf8),
        ] {
            let folders = Folders::new(test);
            let old_theme = folders.old.join("theme.toml");
            fs::write(&old_theme, broken).unwrap();

            for start in ["first", "second"] {
                let held = run(&folders.old, &folders.new);
                assert_eq!(held, ["theme.toml"], "{test}: {start} start");
                assert_eq!(folders.new_text("layout.toml"), LAYOUT, "{test}");
                assert!(!folders.new.join("theme.toml").exists(), "{test}");
                assert!(!folders.new.join("theme.toml.importing").exists());
                assert_eq!(fs::read(&old_theme).unwrap(), broken, "{test}");
            }

            fs::write(&old_theme, THEME).unwrap();
            assert!(run(&folders.old, &folders.new).is_empty(), "{test}");
            assert_eq!(folders.new_text("theme.toml"), THEME, "{test}: fixed");
        }
    }

    #[test]
    fn a_held_file_is_let_go_once_the_driver_has_their_own() {
        let folders = Folders::new("own");
        fs::write(folders.old.join("theme.toml"), "version = 2\n").unwrap();
        assert_eq!(run(&folders.old, &folders.new), ["theme.toml"]);
        fs::write(folders.new.join("theme.toml"), "the driver's own").unwrap();
        assert!(run(&folders.old, &folders.new).is_empty());
        assert_eq!(folders.new_text("theme.toml"), "the driver's own");
    }

    #[test]
    fn once_nothing_is_held_it_never_copies_again() {
        let folders = Folders::new("once");
        let theme = folders.new.join("theme.toml");
        fs::write(folders.old.join("layout.toml"), "version = 2\n").unwrap();
        assert_eq!(run(&folders.old, &folders.new), ["layout.toml"]);
        fs::remove_file(&theme).unwrap();
        fs::write(folders.old.join("layout.toml"), LAYOUT).unwrap();
        assert!(run(&folders.old, &folders.new).is_empty());
        assert_eq!(folders.new_text("theme.toml"), THEME, "it wasn't done yet");

        fs::remove_file(&theme).unwrap();
        assert!(run(&folders.old, &folders.new).is_empty());
        assert!(!theme.exists(), "it was done, and copied the theme again");
    }

    #[test]
    fn an_old_file_another_program_has_locked_is_held() {
        use std::os::windows::fs::OpenOptionsExt as _;

        let folders = Folders::new("locked");
        let locked = fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(folders.old.join("layout.toml"))
            .unwrap();
        assert_eq!(run(&folders.old, &folders.new), ["layout.toml"]);
        drop(locked);
        assert!(run(&folders.old, &folders.new).is_empty());
        assert_eq!(folders.new_text("layout.toml"), LAYOUT);
    }

    #[test]
    fn a_copy_that_cannot_be_moved_into_place_is_an_error() {
        let folders = Folders::new("unmoved");
        // Nothing was staged, so there is nothing to move.
        let moved = Transfer::of("layout.toml", &folders.new).finish();
        assert!(moved.is_err());
    }

    #[test]
    fn a_file_that_appears_during_the_copy_is_kept() {
        let folders = Folders::new("appears");
        let transfer = Transfer::of("layout.toml", &folders.new);
        let from = folders.old.join("layout.toml");
        assert!(transfer.stage(&from, |_| Ok(())).unwrap());
        fs::write(folders.new.join("layout.toml"), "the driver's own").unwrap();
        transfer.finish().unwrap();
        assert_eq!(folders.new_text("layout.toml"), "the driver's own");
    }

    /// Every state an attempt can stop in: a copy cut short, one or both whole
    /// but not in place, and one in place.
    #[test]
    fn an_attempt_cut_short_anywhere_is_finished_by_the_next() {
        let half = &LAYOUT[..LAYOUT.len() / 2];
        for (at, left) in [
            ("first-copy", &[("layout.toml.importing", half)][..]),
            (
                "second-copy",
                &[
                    ("layout.toml.importing", LAYOUT),
                    ("theme.toml.importing", ""),
                ],
            ),
            (
                "both-copied",
                &[
                    ("layout.toml.importing", LAYOUT),
                    ("theme.toml.importing", THEME),
                ],
            ),
            (
                "first-in-place",
                &[("layout.toml", LAYOUT), ("theme.toml.importing", THEME)],
            ),
            (
                "both-in-place",
                &[("layout.toml", LAYOUT), ("theme.toml", THEME)],
            ),
        ] {
            let folders = Folders::new(at);
            for (name, text) in left {
                fs::write(folders.new.join(name), text).unwrap();
            }
            run(&folders.old, &folders.new);
            assert_eq!(folders.new_text("layout.toml"), LAYOUT, "{at}");
            assert_eq!(folders.new_text("theme.toml"), THEME, "{at}");
            for name in ["layout.toml.importing", "theme.toml.importing"] {
                assert!(!folders.new.join(name).exists(), "{at}: {name} is left");
            }
        }
    }
}
