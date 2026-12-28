//! A maintainer's desk: a folder with throwaway keys, a feed and the releases
//! under test, and the command run as its own process.

#![allow(dead_code)]

pub mod release;

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use fennec_update::{Config, Error, Updater};
use semver::Version;
use tempfile::TempDir;
use url::Url;

/// What every command the promotion key signs for is given.
const PROMOTION: [(&str, &str); 3] = [
    ("--feed", "feed"),
    ("--root", "root.json"),
    ("--key", "promotion.key"),
];

pub struct Desk {
    folder: TempDir,
}

impl Desk {
    pub fn new() -> Self {
        Self {
            folder: TempDir::with_prefix("fennec-promote-").unwrap(),
        }
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.folder.path().join(name)
    }

    /// Runs the command from this folder.
    pub fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_fennec-promote"))
            .args(args)
            .current_dir(self.folder.path())
            .output()
            .unwrap()
    }

    /// Runs the command, which has to succeed, and answers what it printed.
    #[track_caller]
    pub fn succeed(&self, args: &[&str]) -> String {
        let output = self.run(args);
        assert!(output.status.success(), "{args:?}: {}", stderr(&output));
        String::from_utf8(output.stdout).unwrap()
    }

    /// Runs the command, which has to refuse, and answers why.
    #[track_caller]
    pub fn refuse(&self, args: &[&str]) -> String {
        let output = self.run(args);
        assert!(!output.status.success(), "{args:?} wasn't refused");
        let why = stderr(&output);
        assert!(!why.contains("panicked"), "{why}");
        why
    }

    /// Makes the three keys, and the root key's second copy.
    pub fn make_keys(&self) {
        for key in ["root.key", "promotion.key", "online.key"] {
            self.succeed(&["make-key", key]);
        }
        std::fs::create_dir(self.path("safe")).unwrap();
        std::fs::copy(self.path("root.key"), self.path("safe/root.key")).unwrap();
    }

    /// The arguments that make this desk's root, with some changed.
    pub fn make_root<'a>(&self, changes: &[(&'a str, &'a str)]) -> Vec<&'a str> {
        let usual = [
            ("--feed", "feed"),
            ("--root-key", "root.key"),
            ("--backup", "safe/root.key"),
            ("--promotion-key", "promotion.key.pub"),
            ("--online-key", "online.key.pub"),
            ("--reference", "release-key.txt"),
        ];
        [vec!["make-root"], with(&usual, changes)].concat()
    }

    /// A desk with keys, and a feed that approves nothing yet.
    pub fn with_feed() -> Self {
        let desk = Self::new();
        desk.make_keys();
        desk.succeed(&desk.make_root(&[]));
        std::fs::copy(
            desk.path("feed/metadata/1.root.json"),
            desk.path("root.json"),
        )
        .unwrap();
        desk
    }

    /// A release that updates from the real feed, trusting this desk's root.
    pub fn release(&self, version: &str) -> release::Release {
        let root = std::fs::read_to_string(self.path("root.json")).unwrap_or_default();
        let mut release = release::Release::new(version);
        release.update_from("https://updates.fennecracing.com/overlays/", &root);
        release
    }

    /// The arguments that promote what is in `release`, with some changed.
    pub fn promote<'a>(&self, version: &'a str, changes: &[(&'a str, &'a str)]) -> Vec<&'a str> {
        let usual = [&[("--release", "release")], &PROMOTION[..]].concat();
        [vec!["promote", version], with(&usual, changes)].concat()
    }

    /// What the maintainer approves: the digest of the checksums in `release`.
    pub fn approval(&self) -> String {
        release::sha256(&std::fs::read(self.path("release").join(release::SUMS)).unwrap())
    }

    /// The arguments that publish the feed, with some changed.
    pub fn publish<'a>(&self, changes: &[(&'a str, &'a str)]) -> Vec<&'a str> {
        let usual = [
            ("--feed", "feed"),
            ("--root", "root.json"),
            ("--key", "online.key"),
        ];
        [vec!["publish"], with(&usual, changes)].concat()
    }

    /// The arguments that withdraw a version, with some changed.
    pub fn withdraw<'a>(&self, version: &'a str, changes: &[(&'a str, &'a str)]) -> Vec<&'a str> {
        [vec!["withdraw", version], with(&PROMOTION, changes)].concat()
    }

    /// The arguments that renew the approvals, with some changed.
    pub fn renew<'a>(&self, changes: &[(&'a str, &'a str)]) -> Vec<&'a str> {
        [vec!["renew"], with(&PROMOTION, changes)].concat()
    }

    /// The arguments that check the feed, with some changed.
    pub fn check<'a>(&self, changes: &[(&'a str, &'a str)]) -> Vec<&'a str> {
        let usual = [("--feed", "feed"), ("--root", "root.json")];
        [vec!["check"], with(&usual, changes)].concat()
    }

    /// The version and package an installed copy stages from the feed, if it is
    /// offered one. It is a new PC each time.
    pub fn offered(&self, installed: &str) -> Option<(String, Vec<u8>)> {
        let pc = TempDir::with_prefix("fennec-promote-pc-").unwrap();
        let version = match self.stage_on(pc.path(), "root.json", installed) {
            Ok(version) => version?.to_string(),
            Err(Error::Unconfirmed(_)) => return None,
            Err(e) => panic!("{e:?}"),
        };
        let staged = pc.path().join("staged").join(package(&version));
        Some((version, std::fs::read(staged).unwrap()))
    }

    /// What an installed copy stages from the feed on the PC called `pc`, which
    /// remembers what it saw before. Its app ships `root`.
    pub fn stage(&self, pc: &str, root: &str, installed: &str) -> Result<Option<Version>, Error> {
        self.stage_on(&self.path("pcs").join(pc), root, installed)
    }

    fn stage_on(&self, pc: &Path, root: &str, installed: &str) -> Result<Option<Version>, Error> {
        let feed = |part| Url::from_directory_path(self.path("feed").join(part)).unwrap();
        let updater = Updater::new(Config {
            root: std::fs::read(self.path(root)).unwrap(),
            metadata: feed("metadata"),
            targets: feed("targets"),
            installed: installed.parse().unwrap(),
            trust: pc.join("trust"),
            staging: pc.join("staged"),
            install: pc.join("install"),
            log: pc.join("update.log"),
            attempt: pc.join("attempt"),
        });
        updater.stage()
    }

    /// Whether `signature` is the promotion key's in `reference`, for
    /// `description`, as a driver checks it.
    pub fn verify_download(&self, description: &Path, signature: &Path, reference: &Path) -> bool {
        Command::new("ssh-keygen")
            .args(["-Y", "verify", "-I", "fennec-racing"])
            .args(["-n", "fennec-overlays-release", "-f"])
            .arg(reference)
            .arg("-s")
            .arg(signature)
            .stdin(std::fs::File::open(description).unwrap())
            .output()
            .unwrap()
            .status
            .success()
    }

    /// Runs `ssh-keygen`, which comes with Windows and has to succeed.
    #[track_caller]
    pub fn ssh_keygen(&self, args: &[&str]) -> String {
        let output = Command::new("ssh-keygen")
            .args(args)
            .current_dir(self.folder.path())
            .output()
            .unwrap();
        assert!(output.status.success(), "{args:?}: {}", stderr(&output));
        String::from_utf8(output.stdout).unwrap()
    }
}

/// The file name a version's full package has.
pub fn package(version: &str) -> String {
    format!("FennecRacing.Overlays-{version}-full.nupkg")
}

/// The `usual` options, with the values of some changed and new ones added.
pub fn with<'a>(usual: &[(&'a str, &'a str)], changes: &[(&'a str, &'a str)]) -> Vec<&'a str> {
    let mut options = usual.to_vec();
    for (name, value) in changes {
        match options.iter_mut().find(|(usual, _)| usual == name) {
            Some(option) => option.1 = value,
            None => options.push((name, value)),
        }
    }
    options
        .into_iter()
        .flat_map(|(name, value)| [name, value])
        .collect()
}

pub fn stderr(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).unwrap()
}

/// The names in a folder, sorted.
pub fn names(folder: &Path) -> Vec<String> {
    let mut names: Vec<_> = std::fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}
