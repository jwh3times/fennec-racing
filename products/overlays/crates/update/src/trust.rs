//! What an installed copy remembers of the feed: the newest metadata it has
//! seen, so that older metadata coming back is noticed, and the root it believes.
//!
//! The TUF client keeps files in a folder and rewrites each in place. It is
//! given a copy to work on, and what it leaves is saved as one file, whole or
//! not at all.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, Write};
use std::num::NonZeroU64;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tough::schema::{RoleType, Root, Signed};

/// The client's names for the root it believes, and for the latest time it
/// has seen.
const ROOT: &str = "root.json";
const TIME: &str = "latest_known_time.json";

pub struct Trust {
    /// Where [`Seen`] is saved.
    saved: PathBuf,
    /// The client's folder.
    work: PathBuf,
    seen: Seen,
    /// The root to start from.
    root: Vec<u8>,
}

#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
struct Seen {
    /// Who could sign the next root, as the root the app shipped had it.
    root_keys: Vec<String>,
    /// The client's files, by name.
    files: BTreeMap<String, String>,
}

impl Trust {
    /// Reads what was saved in `folder`, for an app that ships the root
    /// `shipped`. If it is damaged, it is as if nothing had been.
    pub fn open(folder: &Path, shipped: &[u8]) -> io::Result<Self> {
        let saved = folder.join("seen.json");
        let work = folder.join("work");
        let mut seen: Seen = match fs::read(&saved) {
            Ok(seen) => serde_json::from_slice(&seen).unwrap_or_default(),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Seen::default(),
            Err(e) => return Err(e),
        };
        let root = seen.start_from(shipped);

        match fs::remove_dir_all(&work) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
            _ => fs::create_dir_all(&work)?,
        }
        for (name, text) in &seen.files {
            // They are the names of files that were in that folder. Anything
            // else was put there by somebody.
            if Path::new(name).file_name() == Some(name.as_ref()) {
                fs::write(work.join(name), text)?;
            }
        }
        Ok(Self {
            saved,
            work,
            seen,
            root,
        })
    }

    pub fn root(&self) -> &[u8] {
        &self.root
    }

    /// The folder the client keeps its files in.
    pub fn work(&self) -> &Path {
        &self.work
    }

    /// Saves what the client left, and whether it `believed` the feed.
    ///
    /// The time only counts if it did. A clock that is far ahead finds every
    /// signature expired, and once put right it would seem to have gone back.
    pub fn save(mut self, believed: bool) -> io::Result<()> {
        let mut files = BTreeMap::new();
        for entry in fs::read_dir(&self.work)? {
            let entry = entry?;
            if let Ok(name) = entry.file_name().into_string() {
                files.insert(name, fs::read_to_string(entry.path())?);
            }
        }
        if !believed {
            files.remove(TIME);
            files.extend(self.seen.files.remove_entry(TIME));
        }
        let seen = Seen {
            root_keys: self.seen.root_keys,
            files,
        };
        write_whole(&self.saved, &serde_json::to_vec(&seen)?)
    }
}

impl Seen {
    /// The root to start from: the one kept from last time, unless the app ships
    /// a newer one, or one the kept one doesn't descend from.
    ///
    /// The client can walk from the shipped root every time, but once a key has
    /// changed since that root it then forgets the newest metadata seen, on
    /// every refresh, and would take a withdrawn approval back.
    ///
    /// A shipped root with other root keys replaces the kept one whatever their
    /// versions, because the kept one may be a thief's. What else was seen can
    /// stay: the client ignores what the root's keys didn't sign.
    fn start_from(&mut self, shipped: &[u8]) -> Vec<u8> {
        // The client says what is wrong with it.
        let Some((shipped_version, root_keys)) = describe(shipped) else {
            return shipped.to_owned();
        };
        let kept = self.files.get(ROOT).map(|kept| kept.as_bytes().to_owned());
        let newer = kept.filter(|kept| {
            describe(kept).is_some_and(|(version, keys)| {
                version > shipped_version && (self.root_keys == root_keys || keys == root_keys)
            })
        });
        self.root_keys = root_keys;
        newer.unwrap_or_else(|| shipped.to_owned())
    }
}

/// The version of a root that is signed by its own keys, and which those are.
fn describe(root: &[u8]) -> Option<(NonZeroU64, Vec<String>)> {
    let root: Signed<Root> = serde_json::from_slice(root).ok()?;
    root.signed.verify_role(&root).ok()?;
    let ids = &root.signed.roles.get(&RoleType::Root)?.keyids;
    let mut keys: Vec<_> = ids.iter().map(|id| crate::hex(id)).collect();
    keys.sort();
    Some((root.signed.version, keys))
}

/// Writes a file whole or not at all, even if the PC loses power.
fn write_whole(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let unfinished = path.with_added_extension("new");
    let mut file = File::create(&unfinished)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);
    fs::rename(unfinished, path)
}
