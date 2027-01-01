//! An update feed on disk, signed with keys made for the test, and a web server
//! for it, for this workspace's tests and the packaging rehearsals. Nothing here
//! touches a real key, and nothing it signs is trusted by a shipped app.
//!
//! It panics on any failure: a feed that can't be made is a broken test.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::num::NonZeroU64;
use std::path::{Path, PathBuf};
use std::time::Duration;

use aws_lc_rs::rand::SystemRandom;
use aws_lc_rs::signature::Ed25519KeyPair;
use serde::{Deserialize, Serialize};
use tough::editor::RepositoryEditor;
use tough::editor::signed::SignedRole;
use tough::key_source::{KeySource, LocalKeySource};
use tough::schema::{KeyHolder, RoleKeys, RoleType, Root, Signed, Snapshot, Target, Timestamp};
use url::Url;

use crate::{Release, hex};

mod server;

pub use server::{Manner, Server};

/// Windows denies write access while the stand-in updater is running.
/// Wait before removing its working directory, even after it wrote its log.
#[cfg(windows)]
pub fn wait_for_updater(install: &Path) {
    let exe = install.join("Update.exe");
    let deadline = std::time::Instant::now() + Duration::from_secs(30);
    while let Err(error) = fs::OpenOptions::new().write(true).open(&exe) {
        if error.kind() == std::io::ErrorKind::NotFound {
            return;
        }
        if std::time::Instant::now() >= deadline {
            if !std::thread::panicking() {
                panic!("updater still locked at {}: {error}", exe.display());
            }
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// How long metadata lasts unless a test says otherwise.
const FRESH: Duration = Duration::from_secs(24 * 60 * 60);

/// The keys, as they would be held apart: the root's offline, the promotion
/// key with the maintainer, and the online one with whatever keeps the feed
/// fresh.
const ROOT: &str = "root";
const PROMOTION: &str = "promotion";
const ONLINE: &str = "online";

/// A feed in a folder of its own. Opening the same folder again carries on.
pub struct Feed {
    folder: PathBuf,
    state: State,
}

#[derive(Default, Serialize, Deserialize)]
struct State {
    root_version: u64,
    version: u64,
    /// What is approved, by file name.
    targets: BTreeMap<String, Target>,
}

impl Feed {
    /// Opens the feed in `folder`, making its keys and first root if it is new.
    pub fn open(folder: &Path) -> Self {
        let state = folder.join("state.json");
        if state.exists() {
            return Self {
                folder: folder.to_owned(),
                state: serde_json::from_slice(&fs::read(state).unwrap()).unwrap(),
            };
        }
        for part in ["keys", "metadata", "targets"] {
            fs::create_dir_all(folder.join(part)).unwrap();
        }
        let mut feed = Self {
            folder: folder.to_owned(),
            state: State::default(),
        };
        for key in [ROOT, PROMOTION, ONLINE] {
            feed.make_key(key);
        }
        feed.write_root(None);
        feed
    }

    /// The first root, as an app ships it.
    pub fn first_root(&self) -> Vec<u8> {
        fs::read(self.metadata().join("1.root.json")).unwrap()
    }

    /// The newest root, as an app built now ships it.
    pub fn root(&self) -> Vec<u8> {
        fs::read(self.root_file()).unwrap()
    }

    pub fn metadata(&self) -> PathBuf {
        self.folder.join("metadata")
    }

    pub fn targets(&self) -> PathBuf {
        self.folder.join("targets")
    }

    pub fn metadata_url(&self) -> Url {
        Url::from_directory_path(self.metadata()).unwrap()
    }

    pub fn targets_url(&self) -> Url {
        Url::from_directory_path(self.targets()).unwrap()
    }

    /// Approves `package`, described as `release`, under its own file name.
    /// It counts once the feed is published.
    pub fn promote(&mut self, package: &Path, release: &Release) {
        let mut target = block_on(Target::from_path(package)).unwrap();
        target.custom = match serde_json::to_value(release).unwrap() {
            serde_json::Value::Object(fields) => fields.into_iter().collect(),
            other => panic!("a release is an object, not {other}"),
        };
        let name = package.file_name().unwrap().to_str().unwrap();
        let digest = hex(target.hashes.sha256.as_ref());
        fs::copy(package, self.targets().join(format!("{digest}.{name}"))).unwrap();
        self.state.targets.insert(name.to_owned(), target);
        self.save();
    }

    /// Withdraws a package's approval, from the next publication on. Its file
    /// stays on the server.
    pub fn withdraw(&mut self, name: &str) {
        assert!(self.state.targets.remove(name).is_some(), "{name}");
        self.save();
    }

    /// Signs what is approved now, as the feed's next version.
    pub fn publish(&mut self) {
        self.publish_for(FRESH);
    }

    /// Publishes metadata that expires after `lasts`.
    pub fn publish_for(&mut self, lasts: Duration) {
        self.state.version += 1;
        let version = NonZeroU64::new(self.state.version).unwrap();
        block_on(async {
            let mut editor = RepositoryEditor::new(self.root_file()).await.unwrap();
            // The signing crate has its own version of jiff, so a time goes to
            // it as text.
            editor
                .targets_version(version)
                .unwrap()
                .targets_expires(after(lasts).parse().unwrap())
                .unwrap()
                .snapshot_version(version)
                .snapshot_expires(after(lasts).parse().unwrap())
                .timestamp_version(version)
                .timestamp_expires(after(lasts).parse().unwrap());
            for (name, target) in &self.state.targets {
                editor.add_target(name.as_str(), target.clone()).unwrap();
            }
            let signed = editor.sign(&self.keys(&[PROMOTION, ONLINE])).await.unwrap();
            signed.write(self.metadata()).await.unwrap();
        });
        self.save();
    }

    /// Publishes with `change` made to the snapshot, signed with the right key,
    /// as only a broken signing job would.
    pub fn publish_snapshot(&mut self, change: impl FnOnce(&mut Snapshot)) {
        self.publish();
        let root: Signed<Root> = read(&self.root_file());
        let holder = KeyHolder::Root(root.signed);
        let keys = self.keys(&[ONLINE]);
        let random = SystemRandom::new();

        let version = self.state.version;
        let file = self.metadata().join(format!("{version}.snapshot.json"));
        let mut snapshot: Signed<Snapshot> = read(&file);
        change(&mut snapshot.signed);
        let signed = block_on(SignedRole::new(snapshot.signed, &holder, &keys, &random));
        fs::write(file, signed.unwrap().buffer()).unwrap();

        // It gave the digest of the snapshot as it was, which it needn't.
        let file = self.metadata().join("timestamp.json");
        let mut timestamp: Signed<Timestamp> = read(&file);
        let named = timestamp.signed.meta.get_mut("snapshot.json").unwrap();
        named.length = None;
        named.hashes = None;
        let signed = block_on(SignedRole::new(timestamp.signed, &holder, &keys, &random));
        fs::write(file, signed.unwrap().buffer()).unwrap();
    }

    /// Replaces the key that signs the timestamp and snapshot, in a new root.
    /// The next publication uses it.
    pub fn change_online_key(&mut self) {
        self.change_keys(&[ONLINE]);
    }

    /// Replaces every key, the root's too, in a new root that the old root key
    /// signs as well.
    pub fn change_every_key(&mut self) {
        self.change_keys(&[ROOT, PROMOTION, ONLINE]);
    }

    fn change_keys(&mut self, names: &[&str]) {
        let old = self.folder.join("keys").join("old-root");
        fs::copy(self.key(ROOT).path, &old).unwrap();
        for name in names {
            self.make_key(name);
        }
        self.write_root(Some(old));
    }

    /// Starts again from a root that no earlier key vouches for, as when the
    /// root key is lost. It leaves a version out, so that copies which trust the
    /// old root never come across it, and the other two keys stay.
    pub fn replace_lost_root(&mut self) {
        self.make_key(ROOT);
        self.state.root_version += 1;
        self.write_root(None);
    }

    /// Skips to publication `version`, as a thief might so that nothing the
    /// maintainer signs later is ever newer.
    pub fn skip_to(&mut self, version: u64) {
        self.state.version = version - 1;
        self.publish();
    }

    /// The file that says which publication is current.
    pub fn timestamp(&self) -> Vec<u8> {
        fs::read(self.metadata().join("timestamp.json")).unwrap()
    }

    /// Serves an earlier publication again, as a stale mirror or an attacker
    /// would.
    pub fn replay(&self, timestamp: &[u8]) {
        fs::write(self.metadata().join("timestamp.json"), timestamp).unwrap();
    }

    fn root_file(&self) -> PathBuf {
        self.metadata()
            .join(format!("{}.root.json", self.state.root_version))
    }

    /// Writes the next root, naming the keys as they are now. The old root key,
    /// if there is one, signs it too.
    fn write_root(&mut self, old_key: Option<PathBuf>) {
        let old_root = old_key.map(|key| (key, read::<Signed<Root>>(&self.root_file())));
        self.state.root_version += 1;
        let signed = block_on(async {
            let mut keys = HashMap::new();
            let mut roles = HashMap::new();
            for (role, name) in [
                (RoleType::Root, ROOT),
                (RoleType::Targets, PROMOTION),
                (RoleType::Snapshot, ONLINE),
                (RoleType::Timestamp, ONLINE),
            ] {
                let key = self.key(name).as_sign().await.unwrap().tuf_key();
                let id = key.key_id().unwrap();
                keys.insert(id.clone(), key);
                roles.insert(
                    role,
                    RoleKeys {
                        keyids: vec![id],
                        threshold: NonZeroU64::MIN,
                        _extra: HashMap::new(),
                    },
                );
            }
            let root = Root {
                spec_version: "1.0.0".to_owned(),
                consistent_snapshot: true,
                version: NonZeroU64::new(self.state.root_version).unwrap(),
                expires: after(FRESH).parse().unwrap(),
                keys,
                roles,
                _extra: HashMap::new(),
            };
            let random = SystemRandom::new();
            let holder = KeyHolder::Root(root.clone());
            let signed = SignedRole::new(root.clone(), &holder, &self.keys(&[ROOT]), &random)
                .await
                .unwrap();
            let Some((path, old_root)) = old_root else {
                return signed;
            };
            let holder = KeyHolder::Root(old_root.signed);
            let old_key: Box<dyn KeySource> = Box::new(LocalKeySource { path });
            let by_old = SignedRole::new(root, &holder, &[old_key], &random)
                .await
                .unwrap();
            signed
                .add_old_signatures(by_old.signed().signatures.clone())
                .unwrap()
        });
        fs::write(self.root_file(), signed.buffer()).unwrap();
        self.save();
    }

    fn save(&self) {
        let state = serde_json::to_vec_pretty(&self.state).unwrap();
        fs::write(self.folder.join("state.json"), state).unwrap();
    }

    fn make_key(&self, name: &str) {
        let key = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).unwrap();
        fs::write(self.key(name).path, key.as_ref()).unwrap();
    }

    fn key(&self, name: &str) -> LocalKeySource {
        LocalKeySource {
            path: self.folder.join("keys").join(name),
        }
    }

    fn keys(&self, names: &[&str]) -> Vec<Box<dyn KeySource>> {
        names
            .iter()
            .map(|name| Box::new(self.key(name)) as Box<dyn KeySource>)
            .collect()
    }
}

/// The time `lasts` from now, as RFC 3339.
fn after(lasts: Duration) -> String {
    (jiff::Timestamp::now() + lasts).to_string()
}

fn read<T: serde::de::DeserializeOwned>(file: &Path) -> T {
    serde_json::from_slice(&fs::read(file).unwrap()).unwrap()
}

fn block_on<F: Future>(future: F) -> F::Output {
    crate::runtime().unwrap().block_on(future)
}
