//! The driver's settings folder, `%APPDATA%\Fennec Racing\Overlays\`, and the
//! files in it: the layout, the theme and the updates' settings, each read
//! again when it changes.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use fennec_ui::Style;
use windows::Win32::Foundation::ERROR_ALREADY_EXISTS;
use windows::Win32::Storage::FileSystem::{MOVEFILE_WRITE_THROUGH, MoveFileExW};
use windows::core::HSTRING;

use crate::changes::{self, Stamp};
use crate::import;
use crate::layout::{self, Layout};
use crate::newer;
use crate::theme;
use crate::updates;

/// Fennec Overlays' folder in `profile`, a Windows user's `%APPDATA%` for its
/// settings or `%LOCALAPPDATA%` for its logs.
pub fn folder_in(profile: PathBuf) -> PathBuf {
    profile.join("Fennec Racing").join("Overlays")
}

/// The folder each Windows user's roaming settings are in.
fn appdata() -> Result<PathBuf> {
    let appdata = std::env::var_os("APPDATA").context("APPDATA is not set")?;
    Ok(PathBuf::from(appdata))
}

/// The driver's settings folder, created if missing.
pub fn folder() -> Result<PathBuf> {
    let folder = folder_in(appdata()?);
    fs::create_dir_all(&folder).with_context(|| format!("creating {}", folder.display()))?;
    Ok(folder)
}

/// The settings file `name` in `folder`, written from `default` first if it
/// is missing.
pub fn file(folder: &Path, name: &str, default: &str) -> Result<PathBuf> {
    let path = folder.join(name);
    match fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
    {
        Ok(mut file) => {
            use std::io::Write as _;
            if let Err(e) = file.write_all(default.as_bytes()) {
                // A part-written copy would read as a broken file.
                drop(file);
                let _ = fs::remove_file(&path);
                return Err(e).with_context(|| format!("writing {}", path.display()));
            }
            eprintln!(
                "Fennec Overlays: wrote the default {name} to {}",
                path.display()
            );
        }
        Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
        Err(e) => return Err(e).with_context(|| format!("creating {}", path.display())),
    }
    Ok(path)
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

/// The files in the driver's settings folder.
pub struct Files {
    /// `None` when it can't be had, which leaves its default in use.
    pub layout: Option<PathBuf>,
    pub theme: Option<PathBuf>,
    pub updates: Option<PathBuf>,
    /// What to tell the driver about them.
    pub notice: Option<String>,
}

impl Files {
    /// Each file in the settings folder. One from a newer version is first set
    /// aside. A missing one is copied from Race Engineer Overlays' settings, or
    /// else from the shipped default. One that can't be had is logged.
    pub fn find() -> Self {
        let folder = folder();
        let notice = folder.as_ref().ok().and_then(|f| newer::set_aside(f));
        let held = match (appdata(), &folder) {
            (Ok(appdata), Ok(folder)) => import::run(&appdata.join("reo"), folder),
            _ => Vec::new(),
        };
        let find = |name, default| {
            let path = folder
                .as_ref()
                .map_err(|e| anyhow::anyhow!("{e:#}"))
                .and_then(|f| match held.contains(&name) {
                    // Its default is used, but not written: a file here would
                    // stop the old one ever being copied.
                    true => Ok(f.join(name)),
                    false => file(f, name, default),
                });
            path.inspect_err(|e| eprintln!("Fennec Overlays: {e:#}; using the default {name}"))
                .ok()
        };
        Self {
            layout: find(layout::FILE, layout::DEFAULT),
            theme: find(theme::FILE, theme::DEFAULT),
            updates: find(updates::FILE, updates::DEFAULT),
            notice,
        }
    }

    /// The files the overlay draws from that could be had.
    pub fn paths(&self) -> impl Iterator<Item = PathBuf> {
        [&self.layout, &self.theme].into_iter().flatten().cloned()
    }
}

/// A settings file read at start and again whenever asked and it has
/// changed, which keeps the last value it read well when it can't be read or
/// parsed.
pub struct Setting<T> {
    /// `None` when the settings folder couldn't be had: the default is used.
    path: Option<PathBuf>,
    /// What it holds, for the log: "layout" or "theme".
    what: &'static str,
    parse: fn(&str) -> Result<T>,
    default: fn() -> T,
    /// Whether a value has been given yet.
    given: bool,
    /// The file's stamp when it was last read, well or not.
    read_at: Option<Stamp>,
}

impl<T> Setting<T> {
    pub fn new(
        path: Option<PathBuf>,
        what: &'static str,
        parse: fn(&str) -> Result<T>,
        default: fn() -> T,
    ) -> Self {
        Self {
            path,
            what,
            parse,
            default,
            given: false,
            read_at: None,
        }
    }

    /// The file's value, when it can be read and parsed. When it can't, the
    /// reason is logged, and the answer is `None`, to keep the last value
    /// given; before any was given, it is the default. A file unchanged since
    /// it was last read isn't read again: the answer is `None`.
    pub fn load(&mut self) -> Option<T> {
        if let Some(path) = &self.path {
            let now = changes::stamp(path);
            if self.given && self.read_at == Some(now) {
                return None;
            }
            self.read_at = Some(now);
        }
        let value = match self.path.as_deref().map(|path| read(path, self.parse)) {
            Some(Ok(value)) => value,
            Some(Err(e)) => {
                eprintln!("Fennec Overlays: {e:#}");
                if self.given {
                    eprintln!("Fennec Overlays: keeping the last good {}", self.what);
                    return None;
                }
                eprintln!(
                    "Fennec Overlays: using the default {} until it is fixed",
                    self.what
                );
                (self.default)()
            }
            None if self.given => return None,
            None => (self.default)(),
        };
        self.given = true;
        Some(value)
    }
}

/// The file at `path`, read and parsed; an error names the file.
fn read<T>(path: &Path, parse: fn(&str) -> Result<T>) -> Result<T> {
    let text = fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    parse(&text).with_context(|| format!("in {}", path.display()))
}

/// The layout file at `path`, or the shipped default.
pub fn layout(path: Option<PathBuf>) -> Setting<Layout> {
    Setting::new(
        path,
        "layout",
        |text| Ok(layout::parse(text)?),
        || layout::parse(layout::DEFAULT).expect("the shipped default layout parses"),
    )
}

/// The theme file at `path`, or the built-in default theme.
pub fn theme(path: Option<PathBuf>) -> Setting<Style> {
    Setting::new(
        path,
        "theme",
        |text| Ok(theme::parse(text)?),
        Style::default,
    )
}

/// Whether the updates file at `path` turns automatic checks on. Whenever it
/// can't be read they are off, because the driver may have been turning them
/// off.
pub fn automatic_updates(path: Option<&Path>) -> bool {
    let Some(path) = path else { return false };
    read(path, |text| Ok(updates::parse(text)?)).unwrap_or_else(|e| {
        eprintln!("Fennec Overlays: {e:#}");
        eprintln!("Fennec Overlays: not checking for updates automatically until it is fixed");
        false
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Version 1 files as a build from before Fennec Racing shipped them,
    /// with the kinds of change a driver makes. They are frozen: drivers have
    /// files like these, so an edit to `data/` must never need one here.
    const LAYOUT_V1: &str = include_str!("../fixtures/layout-v1.toml");
    const THEME_V1: &str = include_str!("../fixtures/theme-v1.toml");

    #[test]
    fn settings_scratch_folders_are_removed_independently() {
        let first = scratch("parallel");
        let file = AsRef::<Path>::as_ref(&first).join("owned");
        fs::write(&file, "one").unwrap();
        let second = scratch("parallel");
        let other = AsRef::<Path>::as_ref(&second).to_owned();
        drop(second);
        assert!(!other.exists());
        assert!(file.exists());
        drop(first);
        assert!(!file.parent().unwrap().exists());
    }

    fn scratch(test: &str) -> tempfile::TempDir {
        tempfile::TempDir::with_prefix(format!("fennec-overlays-settings-{test}-")).unwrap()
    }

    /// A setting holding a number, "default" being 0.
    fn number(path: Option<PathBuf>) -> Setting<i32> {
        Setting::new(path, "number", |t| Ok(t.trim().parse::<i32>()?), || 0)
    }

    #[test]
    fn a_missing_settings_file_is_written_from_the_default_and_then_kept() {
        let dir = scratch("first-run");
        let path = file(dir.path(), "theme.toml", "default\n").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "default\n");
        fs::write(&path, "the driver's own\n").unwrap();
        file(dir.path(), "theme.toml", "default\n").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "the driver's own\n");
    }

    #[test]
    fn a_broken_file_keeps_the_last_good_value_until_it_is_fixed() {
        let dir = scratch("last-good");
        let path = dir.path().join("number.txt");
        let mut setting = number(Some(path.clone()));
        fs::write(&path, "1").unwrap();
        assert_eq!(setting.load(), Some(1));
        fs::write(&path, "one").unwrap();
        assert_eq!(setting.load(), None, "broken: the last good one stays");
        fs::remove_file(&path).unwrap();
        assert_eq!(setting.load(), None, "gone: the last good one stays");
        fs::write(&path, "2").unwrap();
        assert_eq!(setting.load(), Some(2), "fixed");
    }

    /// A setting whose value is the number of times its file has been
    /// parsed, well or not; a file that isn't a number doesn't parse.
    fn counted(path: PathBuf) -> Setting<usize> {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static PARSED: AtomicUsize = AtomicUsize::new(0);
        Setting::new(
            Some(path),
            "count",
            |t| {
                let parses = PARSED.fetch_add(1, Ordering::Relaxed) + 1;
                t.parse::<i32>()?;
                Ok(parses)
            },
            || 0,
        )
    }

    #[test]
    fn a_file_is_read_again_only_once_it_has_changed() {
        let dir = scratch("unchanged");
        let path = dir.path().join("number.txt");
        fs::write(&path, "1").unwrap();
        let mut setting = counted(path.clone());
        assert_eq!(setting.load(), Some(1));
        assert_eq!(
            setting.load(),
            None,
            "unchanged: not read, and what it gave stays"
        );
        fs::write(&path, "22").unwrap();
        assert_eq!(setting.load(), Some(2), "changed: read");
        fs::write(&path, "x").unwrap();
        assert_eq!(setting.load(), None, "broken");
        assert_eq!(setting.load(), None, "still broken, and not read again");
        fs::write(&path, "333").unwrap();
        assert_eq!(
            setting.load(),
            Some(4),
            "fixed: the fourth parse, the broken file having been parsed once"
        );
    }

    #[test]
    fn with_no_good_file_ever_read_the_default_is_used_once() {
        let dir = scratch("default");
        let path = dir.path().join("number.txt");
        fs::write(&path, "one").unwrap();
        let mut setting = number(Some(path.clone()));
        assert_eq!(setting.load(), Some(0), "broken at start: the default");
        assert_eq!(setting.load(), None, "then kept");
        let mut setting = number(None);
        assert_eq!(setting.load(), Some(0), "no settings folder: the default");
        assert_eq!(setting.load(), None);
    }

    #[test]
    fn a_settings_error_names_the_file_and_says_why_once() {
        let dir = scratch("message");
        let path = dir.path().join(theme::FILE);
        fs::write(&path, "version = 1\nfamily = \n").unwrap();
        let e = read(&path, |text| Ok(theme::parse(text)?)).unwrap_err();
        let message = format!("{e:#}");
        assert!(
            message.starts_with(&format!("in {}: ", path.display())),
            "{message}"
        );
        assert_eq!(
            message.matches("string values must be quoted").count(),
            1,
            "{message}"
        );
    }

    /// A settings folder a driver already has. Writable files show a write to
    /// them; read-only ones show that reading them doesn't depend on one.
    fn existing_folder(
        test: &str,
        layout: &str,
        theme: &str,
        read_only: bool,
    ) -> tempfile::TempDir {
        let dir = scratch(test);
        for (name, text) in [(layout::FILE, layout), (theme::FILE, theme)] {
            fs::write(dir.path().join(name), text).unwrap();
            set_read_only(&dir.path().join(name), read_only);
        }
        dir
    }

    fn set_read_only(path: &Path, on: bool) {
        let mut permissions = fs::metadata(path).unwrap().permissions();
        permissions.set_readonly(on);
        fs::set_permissions(path, permissions).unwrap();
    }

    /// Checks the files still hold `layout` and `theme`, and restores write access.
    fn assert_unchanged(dir: &Path, layout: &str, theme: &str) {
        for (name, text) in [(layout::FILE, layout), (theme::FILE, theme)] {
            let path = dir.join(name);
            assert_eq!(fs::read_to_string(&path).unwrap(), text, "{name} changed");
            set_read_only(&path, false); // Windows won't delete a read-only file.
        }
    }

    #[test]
    fn a_version_1_layout_and_theme_are_read_in_full_and_left_as_they_are() {
        use fennec_overlay::place::{Anchor, MonitorName, Place};
        use fennec_ui::{Colors, Font, Metrics, RelativeColumn, RelativeStyle, Rgba};

        use crate::layout::{Entry, Kind};

        // As written, and as an editor that ends lines with CR LF saves them.
        for (test, crlf, read_only) in [
            ("v1-lf", false, false),
            ("v1-crlf", true, false),
            ("v1-read-only", false, true),
        ] {
            let ending = |text: &str| match crlf {
                true => text.replace('\n', "\r\n"),
                false => text.to_owned(),
            };
            let (layout_text, theme_text) = (ending(LAYOUT_V1), ending(THEME_V1));
            let dir = existing_folder(test, &layout_text, &theme_text, read_only);
            let layout_path = file(dir.path(), layout::FILE, layout::DEFAULT).unwrap();
            let theme_path = file(dir.path(), theme::FILE, theme::DEFAULT).unwrap();

            assert_eq!(
                layout(Some(layout_path)).load(),
                Some(Layout {
                    widgets: vec![
                        Entry {
                            kind: Kind::Relative { each_side: 5 },
                            place: Place {
                                monitor: MonitorName::Primary,
                                anchor: Anchor::Bottom,
                                offset: [-300.0, -120.5],
                                scale: 1.25,
                            },
                        },
                        Entry {
                            kind: Kind::Relative { each_side: 3 },
                            place: Place {
                                monitor: MonitorName::Path(
                                    r"\\?\DISPLAY#GSM5B7F#5&1a2b3c&0&UID4354".into()
                                ),
                                anchor: Anchor::Centre,
                                offset: [0.0, 0.0],
                                scale: 1.0,
                            },
                        },
                    ],
                })
            );
            assert_eq!(
                theme(Some(theme_path)).load(),
                Some(Style {
                    font: Font {
                        family: "Segoe UI".into(),
                        weight: 600,
                        stretch: 4,
                        size: 15.0,
                        small_size: 11.0,
                        secondary_size: 13.0,
                        tabular_figures: true,
                    },
                    metrics: Metrics {
                        width: 400.0,
                        header_height: 20.0,
                        row_height: 28.5,
                        pad_x: 8.0,
                        column_spacing: 8.0,
                        corner_radius: 4.0,
                        class_bar: 3.0,
                        driver_bar: 4.0,
                        shadow_offset: 1.0,
                        chip_height: 15.0,
                        chip_radius: 2.0,
                        class_position_width: 20.0,
                        number_width: 30.0,
                        license_width: 44.0,
                        rating_width: 34.0,
                        time_width: 38.0,
                        pit_tag_width: 26.0,
                    },
                    colors: Colors {
                        background: Rgba::hex(0x090F15).alpha(0.94),
                        header_rule: Rgba::hex(0xFFFFFF).alpha(0.08),
                        row_alternate: Rgba::hex(0xFFFFFF).alpha(0.03),
                        text: Rgba::hex(0xFFF4E0),
                        muted: Rgba::hex(0xB8C6D2),
                        chip_text: Rgba::hex(0xFFFFFF),
                        chip_text_on_light: Rgba::hex(0x090F15),
                        shadow: Rgba::hex(0x000000).alpha(0.7),
                        driver_band: Rgba::hex(0xD1FF38).alpha(0.14),
                        driver_bar: Rgba::hex(0xD1FF38),
                        lapping: Rgba::hex(0xFF897A),
                        lapped: Rgba::hex(0x40A0FF).alpha(0.5),
                        pit_opacity: 0.68,
                    },
                    relative: RelativeStyle {
                        columns: vec![
                            RelativeColumn::Number,
                            RelativeColumn::Name,
                            RelativeColumn::Time,
                        ],
                    },
                })
            );
            assert_unchanged(dir.path(), &layout_text, &theme_text);
        }
    }

    /// A file this build can't read is the driver's all the same: the default
    /// is used, and the file isn't replaced or repaired.
    #[test]
    fn an_unreadable_layout_or_theme_is_left_as_it_is() {
        for (test, broken, read_only) in [
            ("newer", ["version = 2\n", "version = 2\n"], false),
            (
                "cut-off",
                [&LAYOUT_V1[..LAYOUT_V1.len() - 10], &THEME_V1[..900]],
                false,
            ),
            ("empty", ["", ""], false),
            ("read-only", ["version = 2\n", "version = 2\n"], true),
        ] {
            let dir = existing_folder(
                &format!("unreadable-{test}"),
                broken[0],
                broken[1],
                read_only,
            );
            let layout_path = file(dir.path(), layout::FILE, layout::DEFAULT).unwrap();
            let theme_path = file(dir.path(), theme::FILE, theme::DEFAULT).unwrap();
            assert_eq!(
                layout(Some(layout_path)).load(),
                Some(layout::parse(layout::DEFAULT).unwrap()),
                "{test}"
            );
            assert_eq!(
                theme(Some(theme_path)).load(),
                Some(Style::default()),
                "{test}"
            );
            assert_unchanged(dir.path(), broken[0], broken[1]);
        }
    }

    #[test]
    fn automatic_updates_are_off_whenever_their_file_cannot_be_read() {
        let dir = scratch("updates");
        let path = file(dir.path(), updates::FILE, updates::DEFAULT).unwrap();
        assert!(automatic_updates(Some(&path)));
        // As when the driver mistypes "false" while the app runs.
        fs::write(&path, "version = 1\nautomatic = flase\n").unwrap();
        assert!(!automatic_updates(Some(&path)));
        assert!(!automatic_updates(None));
    }

    #[test]
    fn a_broken_layout_keeps_the_last_good_one() {
        let dir = scratch("layout");
        let path = file(dir.path(), layout::FILE, layout::DEFAULT).unwrap();
        let mut setting = layout(Some(path.clone()));
        let shipped = layout::parse(layout::DEFAULT).unwrap();
        assert_eq!(setting.load(), Some(shipped));

        let moved = layout::DEFAULT.replace("anchor = \"bottom\"", "anchor = \"top\"");
        assert_ne!(moved, layout::DEFAULT, "the default anchors at the bottom");
        fs::write(&path, &moved).unwrap();
        let top = setting.load().expect("a good layout is read");
        assert_eq!(top, layout::parse(&moved).unwrap());

        fs::write(&path, "version = 2\n").unwrap();
        assert_eq!(
            setting.load(),
            None,
            "an unknown version: the last good one stays"
        );
        fs::write(&path, "version = 1\n[[widget]\n").unwrap();
        assert_eq!(setting.load(), None, "bad syntax: the last good one stays");
    }

    #[test]
    fn a_broken_theme_keeps_the_last_good_one_and_with_none_the_default_is_used() {
        let dir = scratch("theme");
        let path = dir.path().join(theme::FILE);
        fs::write(&path, "version = 1\n").unwrap();
        let mut setting = theme(Some(path.clone()));
        assert_eq!(
            setting.load(),
            Some(Style::default()),
            "never good: the default"
        );

        let custom = theme::DEFAULT.replace("text = \"#F4F8FC\"", "text = \"#C040FF\"");
        assert_ne!(custom, theme::DEFAULT, "the default sets the text colour");
        fs::write(&path, &custom).unwrap();
        let good = setting.load().expect("a good theme is read");
        assert_eq!(good.colors.text, fennec_ui::Rgba::hex(0xC040FF));
        assert_ne!(good, Style::default(), "the custom theme, not the default");

        fs::write(&path, theme::DEFAULT.replace("version = 1", "version = 9")).unwrap();
        assert_eq!(
            setting.load(),
            None,
            "an unknown version: the last good one stays"
        );

        let mut setting = theme(Some(dir.path().join("missing.toml")));
        assert_eq!(
            setting.load(),
            Some(Style::default()),
            "no file: the default"
        );
    }
}
