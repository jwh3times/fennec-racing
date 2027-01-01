//! A PC with version 0.1.0 installed, and the feed it reads.

#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use fennec_update::testing::{Feed, Server};
use fennec_update::{Config, Release, Updater};
use semver::Version;

pub fn version(text: &str) -> Version {
    text.parse().unwrap()
}

/// The file name a version's full package has.
pub fn package(version: &str) -> String {
    format!("FennecRacing.Overlays-{version}-full.nupkg")
}

pub struct Pc {
    pub folder: PathBuf,
    pub feed: Feed,
    /// The root the app ships.
    pub trusted_root: Vec<u8>,
    /// Serves the feed, when it isn't read from disk.
    pub server: Option<Server>,
}

impl Pc {
    pub fn new(name: &str) -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let folder = std::env::temp_dir().join(format!(
            "fennec-update-{name}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(folder.join("built")).unwrap();
        fs::create_dir_all(folder.join("install")).unwrap();
        let feed = Feed::open(&folder.join("feed"));
        let trusted_root = feed.first_root();
        Self {
            folder,
            feed,
            trusted_root,
            server: None,
        }
    }

    /// An updater as the installed app would make one, each time it starts.
    pub fn updater(&self) -> Updater {
        self.updater_of(self.install())
    }

    /// The same, for a copy of the app installed in `install`.
    pub fn updater_of(&self, install: PathBuf) -> Updater {
        let (metadata, targets) = match &self.server {
            Some(server) => (
                server.url().join("metadata/").unwrap(),
                server.url().join("targets/").unwrap(),
            ),
            None => (self.feed.metadata_url(), self.feed.targets_url()),
        };
        Updater::new(Config {
            root: self.trusted_root.clone(),
            metadata,
            targets,
            installed: version("0.1.0"),
            trust: self.trust(),
            staging: self.staging(),
            install,
            log: self.folder.join("update.log"),
            attempt: self.folder.join("attempt"),
        })
    }

    pub fn trust(&self) -> PathBuf {
        self.folder.join("trust")
    }

    /// The file that holds the newest metadata seen.
    pub fn seen(&self) -> PathBuf {
        self.trust().join("seen.json")
    }

    /// One of the files the latest check left there, by the name the client
    /// gives it.
    pub fn read_seen(&self, name: &str) -> String {
        let seen: Vec<serde_json::Value> =
            serde_json::from_slice(&fs::read(self.seen()).unwrap()).unwrap();
        let file = &seen.last().unwrap()["files"][name];
        file.as_str().unwrap().to_owned()
    }

    pub fn edit_seen(&self, name: &str, text: &str) {
        self.read_seen(name);
        self.add_seen(name, text);
    }

    pub fn add_seen(&self, name: &str, text: &str) {
        let mut seen: Vec<serde_json::Value> =
            serde_json::from_slice(&fs::read(self.seen()).unwrap()).unwrap();
        seen.last_mut().unwrap()["files"][name] = text.into();
        fs::write(self.seen(), serde_json::to_vec(&seen).unwrap()).unwrap();
    }

    pub fn staging(&self) -> PathBuf {
        self.folder.join("staged")
    }

    /// Where the app is installed.
    pub fn install(&self) -> PathBuf {
        self.folder.join("install")
    }

    /// Waits for the updater's log, which only appears whole.
    pub fn wait_for_log(&self) -> String {
        let log = self.folder.join("update.log");
        for _ in 0..200 {
            if let Ok(text) = fs::read_to_string(&log) {
                return text;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        panic!("the updater wrote nothing");
    }

    /// Builds a package holding `bytes`, and approves it as that version.
    pub fn promote(&mut self, version: &str, bytes: &[u8]) {
        let release = Release::full(self::version(version));
        self.promote_as(&package(version), bytes, &release);
    }

    pub fn promote_as(&mut self, name: &str, bytes: &[u8], release: &Release) {
        let built = self.folder.join("built").join(name);
        fs::write(&built, bytes).unwrap();
        self.feed.promote(&built, release);
    }

    /// The files in the staging folder.
    pub fn staged(&self) -> Vec<String> {
        names(&self.staging())
    }

    pub fn read_staged(&self, version: &str) -> Vec<u8> {
        fs::read(self.staging().join(package(version))).unwrap()
    }
}

impl Drop for Pc {
    fn drop(&mut self) {
        #[cfg(windows)]
        fennec_update::testing::wait_for_updater(&self.install());
        if let Err(error) = fs::remove_dir_all(&self.folder)
            && !std::thread::panicking()
        {
            panic!("cannot remove {}: {error}", self.folder.display());
        }
    }
}

fn names(folder: &Path) -> Vec<String> {
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut names: Vec<_> = entries
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}
