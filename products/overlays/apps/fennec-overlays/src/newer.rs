//! Settings files saved by a newer version, which a driver has after going back
//! to an older one.
//!
//! This build can't read them. Each is kept under another name before anything
//! else opens the settings, so that the driver can use this version and still
//! have the file when they return to a newer one.

use std::fs::{self, File};
use std::io::{ErrorKind, Write as _};
use std::path::Path;

use anyhow::{Context, Result};

use crate::settings::move_new;
use crate::{layout, theme, updates, versioned};

/// Each settings file, and the version of it this build reads.
const FILES: [(&str, i64); 3] = [
    (layout::FILE, layout::VERSION),
    (theme::FILE, theme::VERSION),
    (updates::FILE, updates::VERSION),
];

/// Keeps each settings file in `folder` from a newer version under another name,
/// never replacing a file. Answers what to tell the driver, if there were any.
/// One that can't be kept is logged and left, and isn't read.
pub fn set_aside(folder: &Path) -> Option<String> {
    let mut kept = Vec::new();
    for (name, reads) in FILES {
        match set_aside_file(folder, name, reads) {
            Ok(None) => {}
            Ok(Some(new_name)) => {
                eprintln!("fennec-overlays: {name} is from a newer version; kept it as {new_name}");
                kept.push(new_name);
            }
            Err(e) => eprintln!("fennec-overlays: {name} is from a newer version: {e:#}"),
        }
    }
    (!kept.is_empty()).then(|| {
        format!(
            "Settings from a newer version were kept as {}. This version uses its defaults \
             instead.",
            kept.join(", ")
        )
    })
}

/// Keeps the file `name` under another name if its version is above `reads`, and
/// answers that name.
///
/// The updates' file is copied and then written over, so that it is never
/// missing: its default turns automatic checks on, and the driver may have
/// turned them off.
fn set_aside_file(folder: &Path, name: &str, reads: i64) -> Result<Option<String>> {
    let path = folder.join(name);
    // One that can't be read is reported when it is wanted.
    let Ok(text) = fs::read_to_string(&path) else {
        return Ok(None);
    };
    let Some((version, table)) = versioned::newer(&text, reads) else {
        return Ok(None);
    };
    let is_updates = name == updates::FILE;
    let keep_as = |new_name: &str| match folder.join(new_name) {
        to if is_updates => write_new(&to, &text),
        to => move_new(&path, &to),
    };
    let stem = name.trim_end_matches(".toml");
    let mut new_name = format!("{stem}.version-{version}.toml");
    let mut copies = 1;
    while !keep_as(&new_name).context("it can't be kept")? {
        copies += 1;
        new_name = format!("{stem}.version-{version} ({copies}).toml");
    }
    if is_updates {
        let automatic = table.get("automatic").and_then(toml::Value::as_bool);
        if let Err(e) = updates::save(&path, automatic == Some(true)) {
            // The next start tries again. It reads as off until then.
            let _ = fs::remove_file(folder.join(&new_name));
            return Err(e).with_context(|| format!("writing {}", path.display()));
        }
    }
    Ok(Some(new_name))
}

/// Writes a file where there is none. `false` if there is one.
fn write_new(path: &Path, text: &str) -> Result<bool> {
    let mut file = match File::create_new(path) {
        Err(e) if e.kind() == ErrorKind::AlreadyExists => return Ok(false),
        file => file.with_context(|| format!("writing {}", path.display()))?,
    };
    let written = file
        .write_all(text.as_bytes())
        .and_then(|()| file.sync_all());
    if let Err(e) = written {
        drop(file);
        let _ = fs::remove_file(path);
        return Err(e).with_context(|| format!("writing {}", path.display()));
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings;

    /// What a newer version might save, which this build can't make sense of.
    const NEWER: &str = "version = 2\nautomatic = true\nanything = \"else\"\n";

    fn folder() -> tempfile::TempDir {
        tempfile::TempDir::with_prefix("fennec-overlays-newer-").unwrap()
    }

    fn names(folder: &Path) -> Vec<String> {
        let mut names: Vec<_> = fs::read_dir(folder)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn files_from_a_newer_version_are_kept_and_the_defaults_take_their_place() {
        let folder = folder();
        let folder = folder.path();
        for name in [layout::FILE, theme::FILE, updates::FILE] {
            fs::write(folder.join(name), format!("{NEWER}# {name}\n")).unwrap();
        }

        let told = set_aside(folder).unwrap();

        for (name, kept) in [
            ("layout.toml", "layout.version-2.toml"),
            ("theme.toml", "theme.version-2.toml"),
            ("updates.toml", "updates.version-2.toml"),
        ] {
            let kept_text = fs::read_to_string(folder.join(kept)).unwrap();
            assert_eq!(kept_text, format!("{NEWER}# {name}\n"));
            assert!(told.contains(kept), "{told}");
        }
        for (name, default) in [
            (layout::FILE, layout::DEFAULT),
            (theme::FILE, theme::DEFAULT),
            (updates::FILE, updates::DEFAULT),
        ] {
            let path = settings::file(folder, name, default).unwrap();
            assert_eq!(fs::read_to_string(path).unwrap(), default);
        }
        assert_eq!(set_aside(folder), None, "and only once");
    }

    #[test]
    fn a_file_kept_before_is_never_replaced() {
        let texts = ["first", "second", "third"].map(|which| format!("{NEWER}# {which}\n"));
        for name in ["layout", "updates"] {
            let folder = folder();
            let folder = folder.path();
            for text in &texts {
                fs::write(folder.join(format!("{name}.toml")), text).unwrap();
                set_aside(folder).unwrap();
            }

            for (number, text) in ["", " (2)", " (3)"].into_iter().zip(&texts) {
                let kept = folder.join(format!("{name}.version-2{number}.toml"));
                assert_eq!(fs::read_to_string(kept).unwrap(), *text);
            }
        }
    }

    /// Only a newer version's file is moved. The driver is still editing the
    /// others.
    #[test]
    fn every_other_file_stays_where_it_is() {
        for text in [
            layout::DEFAULT,
            "version = 1\n[[widget]\n",
            "version = 0\n",
            "version = \"2\"\n",
            "version = 2\n[[widget]\n",
            "",
        ] {
            let folder = folder();
            let folder = folder.path();
            fs::write(folder.join(layout::FILE), text).unwrap();

            assert_eq!(set_aside(folder), None, "{text}");

            assert_eq!(names(folder), [layout::FILE], "{text}");
            let after = fs::read_to_string(folder.join(layout::FILE)).unwrap();
            assert_eq!(after, text);
        }
    }

    /// The default turns automatic checks on, which the driver may have turned
    /// off.
    #[test]
    fn going_back_never_turns_automatic_checks_on() {
        for (newer, on) in [
            ("version = 2\nautomatic = true\n", true),
            ("version = 2\nautomatic = false\n", false),
            ("version = 2\nautomatic = \"on Sundays\"\n", false),
            ("version = 2\n", false),
        ] {
            let folder = folder();
            let folder = folder.path();
            fs::write(folder.join(updates::FILE), newer).unwrap();

            set_aside(folder).unwrap();

            let path = settings::file(folder, updates::FILE, updates::DEFAULT).unwrap();
            assert_eq!(settings::automatic_updates(Some(&path)), on, "{newer}");
        }
    }

    /// The default would be written if the file were missing for a moment and
    /// the app stopped then. A second name shows that it is the same file.
    #[test]
    fn the_choice_about_automatic_checks_is_never_missing() {
        let folder = folder();
        let folder = folder.path();
        let path = folder.join(updates::FILE);
        fs::write(&path, "version = 2\nautomatic = false\n").unwrap();
        let same = folder.join("same");
        fs::hard_link(&path, &same).unwrap();

        set_aside(folder).unwrap();

        assert!(!settings::automatic_updates(Some(&same)));
        let now = fs::read_to_string(&path).unwrap();
        assert_eq!(fs::read_to_string(&same).unwrap(), now);
        assert!(updates::parse(&now).is_ok(), "{now}");
    }

    /// Then nothing has changed, and the next start tries again.
    #[test]
    fn a_choice_that_cannot_be_replaced_stays_and_counts_as_off() {
        let folder = folder();
        let folder = folder.path();
        let path = folder.join(updates::FILE);
        fs::write(&path, NEWER).unwrap();
        let mut permissions = fs::metadata(&path).unwrap().permissions();
        permissions.set_readonly(true);
        fs::set_permissions(&path, permissions.clone()).unwrap();

        let told = set_aside(folder);

        let after = (names(folder), fs::read_to_string(&path).unwrap());
        let on = settings::automatic_updates(Some(&path));
        #[allow(clippy::permissions_set_readonly_false)]
        permissions.set_readonly(false);
        fs::set_permissions(&path, permissions).unwrap();
        assert_eq!(told, None);
        assert_eq!(after, (vec![updates::FILE.to_owned()], NEWER.to_owned()));
        assert!(!on);
    }
}
