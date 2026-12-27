//! The update feed: a folder that is copied to the server as it is.
//!
//! It holds metadata signed under The Update Framework (TUF) in `metadata`, and
//! the approved packages in `targets`, each named after its digest.

use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::fs;
use std::num::NonZeroU64;
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Error, Result, anyhow, bail, ensure};
use aws_lc_rs::digest::{SHA256, digest};
use aws_lc_rs::rand::SystemRandom;
use fennec_update::Release;
use semver::Version;
use serde::de::DeserializeOwned;
use tempfile::TempDir;
use tough::editor::signed::SignedRole;
use tough::key_source::{KeySource, LocalKeySource};
use tough::schema::{
    Hashes, KeyHolder, Metafile, Role, RoleKeys, RoleType, Root, Signed, Snapshot, Target, Targets,
    Timestamp,
};
use tough::{IntoVec, RepositoryLoader};
use url::Url;

use crate::keys::{PublicKey, SecretKey};
use crate::packed::{self, Artifact, Packed};

/// The TUF specification the metadata follows.
const SPEC: &str = "1.0.0";

/// The keys a root names.
pub struct Keys {
    pub root: PathBuf,
    pub promotion: PublicKey,
    pub online: PublicKey,
}

/// Starts a feed in `folder`, with a first root that lasts `days`.
pub fn start(folder: &Path, keys: &Keys, days: u32) -> Result<()> {
    let metadata = folder.join("metadata");
    let file = metadata.join("1.root.json");
    ensure!(!file.exists(), "{} already has a root", folder.display());

    let root = SecretKey::read(&keys.root)?.public();
    let roles = [
        (RoleType::Root, &root),
        (RoleType::Targets, &keys.promotion),
        // One key says which approvals are current, and that they still are.
        (RoleType::Snapshot, &keys.online),
        (RoleType::Timestamp, &keys.online),
    ];
    ensure!(
        root != keys.promotion && root != keys.online && keys.promotion != keys.online,
        "the root, promotion and online roles each need a key of its own"
    );
    let mut named = HashMap::new();
    let mut holders = HashMap::new();
    for (role, key) in roles {
        let key = key.tuf();
        let id = key.key_id()?;
        named.insert(id.clone(), key);
        let holder = RoleKeys {
            keyids: vec![id],
            threshold: NonZeroU64::MIN,
            _extra: HashMap::new(),
        };
        holders.insert(role, holder);
    }
    let root = Root {
        spec_version: SPEC.to_owned(),
        consistent_snapshot: true,
        version: NonZeroU64::MIN,
        expires: in_days(days).parse()?,
        keys: named,
        roles: holders,
        _extra: HashMap::new(),
    };
    let signed = sign(root.clone(), &root, &keys.root)?;
    fs::create_dir_all(folder.join("targets"))?;
    fs::create_dir_all(&metadata)?;
    write(&file, signed.buffer())
}

/// A feed that has been started, and the root its signatures are checked with.
pub struct Feed {
    folder: PathBuf,
    root: Root,
    /// The same root, as it was signed.
    trusted: Vec<u8>,
}

/// What an installed copy finds in a feed.
pub struct Report {
    /// Each approved version, and its package's SHA-256.
    approved: Vec<(Version, String)>,
    fresh_until: String,
    approved_until: String,
    root_until: String,
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.approved.is_empty() {
            writeln!(f, "No release is approved")?;
        }
        for (version, digest) in &self.approved {
            writeln!(f, "{version}  {digest}")?;
        }
        writeln!(f, "Publish again before    {}", self.fresh_until)?;
        writeln!(f, "Renew approvals before  {}", self.approved_until)?;
        write!(f, "Replace the root before {}", self.root_until)
    }
}

/// What is approved, by file name, and the metadata version that says so.
struct Approvals {
    version: u64,
    targets: BTreeMap<String, Target>,
}

impl Feed {
    /// Opens the feed in `folder`, trusting the root in `trusted` and not the
    /// feed's own copy.
    pub fn open(folder: &Path, trusted: &Path) -> Result<Self> {
        let bytes =
            fs::read(trusted).with_context(|| format!("{} can't be read", trusted.display()))?;
        let root: Signed<Root> = parse(trusted, &bytes)?;
        root.signed
            .verify_role(&root)
            .with_context(|| format!("{} isn't a signed root", trusted.display()))?;
        Ok(Self {
            folder: folder.to_owned(),
            root: root.signed,
            trusted: bytes,
        })
    }

    /// Approves a release's package, and lets every approval last `days` from
    /// now. It counts once the feed is published. A release that is approved
    /// already is left as it is.
    pub fn approve(&self, packed: &Packed, key: &Path, days: u32) -> Result<()> {
        let version = &packed.release.version;
        let Artifact { name, bytes } = &packed.package;
        let promotion = SecretKey::read(key)?.public().tuf();
        ensure!(
            self.root
                .keys(RoleType::Targets)
                .any(|key| *key == promotion),
            "{} can't sign the targets role",
            key.display()
        );
        ensure!(
            version.build.is_empty(),
            "{version} has build metadata, which doesn't make a version newer"
        );
        let copy = format!("{}.{name}", packed.package.sha256());
        for other in fs::read_dir(self.targets())? {
            let other = other?.file_name().to_string_lossy().into_owned();
            ensure!(
                other == copy || !other.ends_with(&format!(".{name}")),
                "{version} was another package before: {other}. Give this one a higher version."
            );
        }

        let mut approvals = self.approvals()?;
        let target = Target {
            length: bytes.len() as u64,
            hashes: hashes(bytes),
            custom: match serde_json::to_value(&packed.release)? {
                serde_json::Value::Object(fields) => fields.into_iter().collect(),
                other => bail!("a release is an object, not {other}"),
            },
            _extra: HashMap::new(),
        };
        if approvals.targets.get(name) == Some(&target) {
            return Ok(());
        }
        for target in approvals.targets.values() {
            let approved = described(target)?.version;
            ensure!(
                *version > approved,
                "{version} isn't higher than {approved}, which is approved"
            );
        }
        approvals.targets.insert(name.clone(), target);
        let signed = self.sign_approvals(approvals, key, days)?;
        write(&self.targets().join(copy), bytes)?;
        self.keep_approvals(&signed)
    }

    /// Withdraws a version's approval, from the next publication on. The
    /// package stays in the feed's folder, so its version can't be used again.
    pub fn withdraw(&self, version: Version, key: &Path, days: u32) -> Result<()> {
        let mut approvals = self.approvals()?;
        let name = Release::full(version).file_name();
        ensure!(
            approvals.targets.remove(&name).is_some(),
            "{name} isn't approved"
        );
        self.keep_approvals(&self.sign_approvals(approvals, key, days)?)
    }

    /// Lets the approvals last `days` from now.
    pub fn renew(&self, key: &Path, days: u32) -> Result<()> {
        let approvals = self.approvals()?;
        self.keep_approvals(&self.sign_approvals(approvals, key, days)?)
    }

    /// Makes the newest approvals current, for `days`, if an installed copy
    /// would believe them.
    pub fn publish(&self, key: &Path, days: u32) -> Result<Report> {
        let approvals = self.approvals()?;
        let approved =
            NonZeroU64::new(approvals.version).context("nothing has been approved yet")?;
        let version = NonZeroU64::MIN.saturating_add(self.newest("snapshot")?);

        let targets = self.metadata_file(approved.get(), "targets");
        let mut snapshot = Snapshot::new(SPEC.to_owned(), version, in_days(days).parse()?);
        let described = describe(approved, &fs::read(targets)?);
        snapshot.meta.insert("targets.json".to_owned(), described);
        let snapshot = sign(snapshot, &self.root, key)?;

        let mut timestamp = Timestamp::new(SPEC.to_owned(), version, in_days(days).parse()?);
        let described = describe(version, snapshot.buffer());
        timestamp.meta.insert("snapshot.json".to_owned(), described);
        let timestamp = sign(timestamp, &self.root, key)?;

        let rehearsal = TempDir::with_prefix("fennec-promote-")?;
        for entry in fs::read_dir(self.metadata())? {
            let entry = entry?;
            fs::copy(entry.path(), rehearsal.path().join(entry.file_name()))?;
        }
        let publish = |metadata: &Path| -> Result<()> {
            let file = format!("{version}.snapshot.json");
            write(&metadata.join(file), snapshot.buffer())?;
            // Last, because this is what makes the rest current.
            write(&metadata.join("timestamp.json"), timestamp.buffer())
        };
        publish(rehearsal.path())?;
        let report = self.verify(rehearsal.path())?;
        publish(&self.metadata())?;
        Ok(report)
    }

    /// Reads the feed as an installed copy would, and every package in it.
    pub fn check(&self) -> Result<Report> {
        self.verify(&self.metadata())
    }

    fn verify(&self, metadata: &Path) -> Result<Report> {
        let url = |folder: &Path| -> Result<Url> {
            let folder = std::path::absolute(folder)?;
            Url::from_directory_path(&folder)
                .map_err(|()| anyhow!("{} isn't a folder", folder.display()))
        };
        let (metadata, targets) = (url(metadata)?, url(&self.targets())?);
        block_on(async {
            let feed = RepositoryLoader::new(&self.trusted, metadata, targets)
                .load()
                .await
                .context("an installed copy would refuse this feed")?;
            let mut approved = Vec::new();
            for (name, target) in feed.all_targets() {
                let release = described(target)?;
                ensure!(
                    release == Release::full(release.version.clone())
                        && name.raw() == release.file_name(),
                    "{} isn't approved as an update for an installed copy",
                    name.raw()
                );
                let read = async {
                    let stream = feed.read_target(name).await?;
                    stream
                        .context("it isn't there")?
                        .into_vec()
                        .await
                        .map_err(Error::from)
                };
                let package = Artifact {
                    name: name.raw().to_owned(),
                    bytes: read.await.with_context(|| {
                        format!("{} isn't the package that was approved", name.raw())
                    })?,
                };
                packed::check_manifest(&package, &release)?;
                approved.push((release.version, package.sha256()));
            }
            approved.sort();
            let timestamp = &feed.timestamp().signed;
            Ok(Report {
                approved,
                fresh_until: timestamp
                    .expires
                    .min(feed.snapshot().signed.expires)
                    .to_string(),
                approved_until: feed.targets().signed.expires.to_string(),
                root_until: feed.root().signed.expires.to_string(),
            })
        })?
    }

    /// Signs `approvals` as the version after them.
    fn sign_approvals(
        &self,
        approvals: Approvals,
        key: &Path,
        days: u32,
    ) -> Result<SignedRole<Targets>> {
        let version = NonZeroU64::MIN.saturating_add(approvals.version);
        let mut targets = Targets::new(SPEC.to_owned(), version, in_days(days).parse()?);
        for (name, target) in approvals.targets {
            targets.add_target(name.as_str().try_into()?, target);
        }
        sign(targets, &self.root, key)
    }

    fn keep_approvals(&self, signed: &SignedRole<Targets>) -> Result<()> {
        let version = signed.signed().signed.version.get();
        write(&self.metadata_file(version, "targets"), signed.buffer())
    }

    /// The newest approvals, published or not.
    fn approvals(&self) -> Result<Approvals> {
        let version = self.newest("targets")?;
        if version == 0 {
            return Ok(Approvals {
                version,
                targets: BTreeMap::new(),
            });
        }
        let file = self.metadata_file(version, "targets");
        let signed: Signed<Targets> = parse(&file, &fs::read(&file)?)?;
        self.root
            .verify_role(&signed)
            .with_context(|| format!("{} isn't signed by the promotion key", file.display()))?;
        Ok(Approvals {
            version,
            targets: signed
                .signed
                .targets
                .into_iter()
                .map(|(name, target)| (name.raw().to_owned(), target))
                .collect(),
        })
    }

    /// The highest version of `role` in the feed, or 0.
    fn newest(&self, role: &str) -> Result<u64> {
        let suffix = format!(".{role}.json");
        let mut newest = 0;
        for entry in fs::read_dir(self.metadata())? {
            let name = entry?.file_name();
            let version = name.to_str().and_then(|name| name.strip_suffix(&suffix));
            newest = newest.max(version.and_then(|v| v.parse().ok()).unwrap_or(0));
        }
        Ok(newest)
    }

    fn metadata(&self) -> PathBuf {
        self.folder.join("metadata")
    }

    fn metadata_file(&self, version: u64, role: &str) -> PathBuf {
        self.metadata().join(format!("{version}.{role}.json"))
    }

    fn targets(&self) -> PathBuf {
        self.folder.join("targets")
    }
}

/// How one metadata file names another.
fn describe(version: NonZeroU64, file: &[u8]) -> Metafile {
    Metafile {
        length: Some(file.len() as u64),
        hashes: Some(hashes(file)),
        version,
        _extra: HashMap::new(),
    }
}

fn hashes(bytes: &[u8]) -> Hashes {
    Hashes {
        sha256: digest(&SHA256, bytes).as_ref().to_vec().into(),
        _extra: HashMap::new(),
    }
}

/// What a target's approval says it is.
fn described(target: &Target) -> Result<Release> {
    let fields = target.custom.clone().into_iter().collect();
    serde_json::from_value(serde_json::Value::Object(fields))
        .context("an approval doesn't say what it is for")
}

fn parse<T: DeserializeOwned>(path: &Path, bytes: &[u8]) -> Result<T> {
    serde_json::from_slice(bytes)
        .with_context(|| format!("{} isn't signed metadata", path.display()))
}

/// Signs `role` with the key in `key`, which `root` has to name for it.
fn sign<T: Role>(role: T, root: &Root, key: &Path) -> Result<SignedRole<T>> {
    let holder = KeyHolder::Root(root.clone());
    let source: Box<dyn KeySource> = Box::new(LocalKeySource {
        path: key.to_owned(),
    });
    block_on(SignedRole::new(
        role,
        &holder,
        &[source],
        &SystemRandom::new(),
    ))?
    .with_context(|| format!("{} can't sign the {} role", key.display(), T::TYPE))
}

/// Writes a file whole or not at all.
fn write(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut unfinished = path.as_os_str().to_owned();
    unfinished.push(".new");
    fs::write(&unfinished, bytes)?;
    fs::rename(&unfinished, path)?;
    Ok(())
}

/// The time `days` from now. The metadata's crate has its own version of jiff,
/// so it takes a time as text.
fn in_days(days: u32) -> String {
    let lasts = Duration::from_secs(u64::from(days) * 24 * 60 * 60);
    (jiff::Timestamp::now() + lasts).to_string()
}

fn block_on<F: Future>(future: F) -> Result<F::Output> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()?;
    Ok(runtime.block_on(future))
}
