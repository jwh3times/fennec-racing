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
    /// Where every [`Seen`] is saved, the latest last.
    saved: PathBuf,
    /// The client's folder.
    work: PathBuf,
    seen: Seen,
    /// What apps that ship a root with other root keys have seen.
    others: Vec<Seen>,
    /// The root to start from.
    root: Vec<u8>,
}

/// What an app has seen. Two versions of it can be in use on one PC, and each
/// goes on from its own, because neither may believe the other's root.
#[derive(Clone, Default, Serialize, Deserialize)]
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
        let mut others: Vec<Seen> = match fs::read(&saved) {
            Ok(seen) => serde_json::from_slice(&seen).unwrap_or_default(),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Vec::new(),
            Err(e) => return Err(e),
        };
        let (seen, root) = start_from(&others, shipped);
        others.retain(|other| other.root_keys != seen.root_keys);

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
            others,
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

    /// Saves what the client left. `believed` says whether it believed the feed.
    ///
    /// The time is only kept if it did. A clock that is far ahead finds every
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
        self.others.push(Seen {
            root_keys: self.seen.root_keys,
            files,
        });
        write_whole(&self.saved, &serde_json::to_vec(&self.others)?)
    }
}

/// What an app that ships the root `shipped` goes on from, and the root it starts
/// with: the one kept from last time, unless the app ships a newer one, or one
/// that no kept root has the root keys of.
///
/// The client can walk from the shipped root every time, but once a key has
/// changed since that root it then forgets the newest metadata seen, on every
/// refresh, and would take a withdrawn approval back.
///
/// A root with root keys never seen here replaces the kept one whatever their
/// versions, because the kept one may be a thief's. The rest of what was seen
/// last can stay: the client ignores what the root's keys didn't sign.
fn start_from(all: &[Seen], shipped: &[u8]) -> (Seen, Vec<u8>) {
    let last = || all.last().cloned().unwrap_or_default();
    // The client says what is wrong with it.
    let Some((shipped_version, root_keys)) = version_and_root_keys(shipped) else {
        return (last(), shipped.to_owned());
    };
    // Either the same app's, or that of one which has followed the feed to the
    // root keys this one ships.
    let known = all.iter().rev().find_map(|seen| {
        let kept = seen.files.get(ROOT)?;
        let (version, keys) = version_and_root_keys(kept.as_bytes())?;
        (seen.root_keys == root_keys || keys == root_keys).then_some((seen, version, kept))
    });
    let (mut seen, root) = match known {
        Some((seen, version, kept)) if version > shipped_version => {
            (seen.clone(), kept.clone().into_bytes())
        }
        Some((seen, ..)) => (seen.clone(), shipped.to_owned()),
        None => (last(), shipped.to_owned()),
    };
    seen.root_keys = root_keys;
    (seen, root)
}

/// The version of a root that is signed by its own keys, and which those are.
fn version_and_root_keys(root: &[u8]) -> Option<(NonZeroU64, Vec<String>)> {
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
