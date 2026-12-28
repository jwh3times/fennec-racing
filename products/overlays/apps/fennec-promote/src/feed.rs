//! The update feed: a folder that is copied to the server as it is.
//!
//! It holds metadata signed under The Update Framework (TUF) in `metadata`, and
//! the approved packages in `targets`, each named after its digest.

use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::fs::{self, File};
use std::io::{ErrorKind, Write};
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
use crate::packed::{self, Artifact, Packed, SOURCE};

/// The TUF specification the metadata follows.
const SPEC: &str = "1.0.0";
/// Where the approvals keep the highest version there has ever been one for.
/// Installed copies skip it.
const HIGHEST: &str = "highest_approved";

/// The keys a root names: the file its own is in, and the others' public halves.
pub struct Keys {
    pub root_key: PathBuf,
    pub promotion: PublicKey,
    pub online: PublicKey,
}

/// The keys to replace in the next root. The others stay.
pub struct NewKeys<'a> {
    /// The file the new root key is in.
    pub root_key: Option<&'a Path>,
    /// The new promotion key, and where to write its reference.
    pub promotion: Option<(PublicKey, &'a Path)>,
    pub online: Option<PublicKey>,
}

/// Starts a feed in `folder`, with a first root that lasts `days`, and writes
/// the promotion key's `reference`.
///
/// With `replaces`, the feed goes on from that root instead, whose key is lost.
/// Nobody can sign the root after it, so a version is left out: copies that
/// believe the old root stop there, and go on with it until it lapses.
pub fn start(
    folder: &Path,
    keys: &Keys,
    reference: &Path,
    replaces: Option<&Path>,
    days: u32,
) -> Result<()> {
    let metadata = folder.join("metadata");
    let version = match replaces {
        None => {
            let first = metadata.join(file_name(1, RoleType::Root));
            ensure!(!first.exists(), "{} already has a root", folder.display());
            NonZeroU64::MIN
        }
        Some(replaces) => {
            let feed = Feed::open(folder, replaces)?;
            feed.check_newest_root()?;
            ensure!(
                feed.key(RoleType::Root)? != SecretKey::read(&keys.root_key)?.public(),
                "that root key isn't lost. Replace the root with change-root, which installed \
                 copies follow."
            );
            ensure!(
                feed.key(RoleType::Targets)? == keys.promotion
                    && feed.key(RoleType::Timestamp)? == keys.online,
                "keep the promotion and online keys. Installed copies believe no others until \
                 they have updated."
            );
            feed.root.version.saturating_add(2)
        }
    };
    let root = new_root(version, keys, days)?;
    let signed = sign(root.clone(), &root, &keys.root_key)?;
    fs::create_dir_all(folder.join("targets"))?;
    fs::create_dir_all(&metadata)?;
    write(reference, keys.promotion.reference().as_bytes())?;
    // Last, because it can't be done again.
    write(
        &metadata.join(file_name(version.get(), RoleType::Root)),
        signed.buffer(),
    )
}

/// A root that gives each role its key, and lasts `days`.
fn new_root(version: NonZeroU64, keys: &Keys, days: u32) -> Result<Root> {
    let root = SecretKey::read(&keys.root_key)?.public();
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
    Ok(Root {
        spec_version: SPEC.to_owned(),
        consistent_snapshot: true,
        version,
        expires: in_days(days).parse()?,
        keys: named,
        roles: holders,
        _extra: HashMap::new(),
    })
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
    /// The highest version ever approved, withdrawn or not.
    highest: Option<Version>,
    targets: BTreeMap<String, Target>,
}

impl fmt::Display for Approvals {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (name, target) in &self.targets {
            writeln!(f, "  {}  {name}", packed::hex(&target.hashes.sha256))?;
        }
        match &self.highest {
            Some(highest) => writeln!(f, "and the highest version ever approved is {highest}."),
            None => writeln!(f, "nothing."),
        }
    }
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

    /// Writes the root after this one, which lasts `days`, and answers its file.
    /// Installed copies follow it, because `key`, this root's own, signs it too.
    pub fn change_root(&self, key: &Path, new: NewKeys, days: u32) -> Result<PathBuf> {
        self.check_newest_root()?;
        self.check_key(key, RoleType::Root)?;
        let (promotion, reference) = match new.promotion {
            Some((key, reference)) => (key, Some(reference)),
            None => (self.key(RoleType::Targets)?, None),
        };
        let keys = Keys {
            root_key: new.root_key.unwrap_or(key).to_owned(),
            promotion,
            online: match new.online {
                Some(key) => key,
                None => self.key(RoleType::Timestamp)?,
            },
        };
        let version = self.root.version.saturating_add(1);
        let root = new_root(version, &keys, days)?;
        let by_old = sign(root.clone(), &self.root, key)?;
        let signed = sign(root.clone(), &root, &keys.root_key)?
            .add_old_signatures(by_old.signed().signatures.clone())?;
        self.root.verify_role(signed.signed())?;
        root.verify_role(signed.signed())?;

        if let Some(reference) = reference {
            write(reference, keys.promotion.reference().as_bytes())?;
        }
        let file = self.metadata_file(version.get(), RoleType::Root);
        // Last, because it can't be done again.
        write(&file, signed.buffer())?;
        Ok(file)
    }

    /// Whether a copy that ships the root `shipped` gets from it to the one
    /// trusted, through each root between them.
    fn leads_on_from(&self, shipped: &[u8]) -> Result<bool> {
        let mut root: Signed<Root> = serde_json::from_slice(shipped)?;
        let first = root.signed.version.get();
        let newest = self.root.version.get();
        if first > newest {
            return Ok(false);
        }
        for version in first..=newest {
            let file = self.metadata_file(version, RoleType::Root);
            if !file.exists() {
                return Ok(false);
            }
            let next: Signed<Root> = parse(&file, &fs::read(&file)?)?;
            if root.signed.verify_role(&next).is_err() || next.signed.verify_role(&next).is_err() {
                return Ok(false);
            }
            root = next;
        }
        Ok(true)
    }

    /// The key this root gives `role`.
    fn key(&self, role: RoleType) -> Result<PublicKey> {
        let key = self.root.keys(role).next();
        PublicKey::from_tuf(key.with_context(|| format!("the root names no {role} key"))?)
    }

    /// Checks that this feed has no root after the one trusted.
    fn check_newest_root(&self) -> Result<()> {
        let newest = self.newest(RoleType::Root)?;
        ensure!(
            newest == self.root.version.get()
                && fs::read(self.metadata_file(newest, RoleType::Root))? == self.trusted,
            "the root given, version {}, isn't the newest root in {}",
            self.root.version,
            self.folder.display()
        );
        Ok(())
    }

    /// Approves a release's package, and lets every approval last `days` from
    /// now. It counts once the feed is published. Approving a release again
    /// finishes whatever stopped before.
    pub fn approve(&self, packed: &Packed, key: &Path, days: u32) -> Result<()> {
        let version = &packed.release.version;
        let Artifact { name, bytes } = &packed.package;
        ensure!(
            version.build.is_empty(),
            "{version} has build metadata, which doesn't make a version newer"
        );
        self.check_newest_root()?;
        let ships = packed.source_root()?;
        let mut approvals = self.current_approvals(key)?;
        let target = Target {
            length: bytes.len() as u64,
            hashes: hashes(bytes),
            custom: match serde_json::to_value(&packed.release)? {
                serde_json::Value::Object(fields) => fields.into_iter().collect(),
                other => bail!("a release is an object, not {other}"),
            },
            _extra: HashMap::new(),
        };
        let is_new = approvals.targets.get(name) != Some(&target);
        // One that is approved already may be from before the root was replaced.
        ensure!(
            ships == self.trusted || (!is_new && self.leads_on_from(&ships)?),
            "its {SOURCE} would keep it from updating again: it doesn't believe the root given \
             with --root"
        );
        if is_new {
            if let Some(highest) = &approvals.highest {
                ensure!(
                    version > highest,
                    "{version} isn't higher than {highest}, the highest version ever approved. A \
                     release that was withdrawn or built again needs a new version."
                );
            }
            approvals.highest = Some(version.clone());
            approvals.targets.insert(name.clone(), target);
        }
        let copy = format!("{}.{name}", packed.package.sha256());
        write(&self.targets().join(copy), bytes)?;
        self.sign_approvals(approvals, key, days)
    }

    /// Withdraws a version's approval, from the next publication on. That
    /// version, and any lower one, can't be approved again.
    pub fn withdraw(&self, version: Version, key: &Path, days: u32) -> Result<()> {
        let mut approvals = self.current_approvals(key)?;
        let name = Release::full(version).file_name();
        ensure!(
            approvals.targets.remove(&name).is_some(),
            "{name} isn't approved"
        );
        self.sign_approvals(approvals, key, days)
    }

    /// Lets the approvals last `days` from now.
    pub fn renew(&self, key: &Path, days: u32) -> Result<()> {
        self.sign_approvals(self.current_approvals(key)?, key, days)
    }

    /// Has `key` sign what a promotion key it replaced approved. The root
    /// `previous` named that one.
    ///
    /// The key may have been stolen, and this makes whatever it signed count, so
    /// the maintainer has to name the approvals by their digest, `approved`.
    pub fn sign_again(
        &self,
        key: &Path,
        previous: &Path,
        approved: Option<&str>,
        days: u32,
    ) -> Result<()> {
        self.check_key(key, RoleType::Targets)?;
        if self.approvals_under(&self.root).is_ok() {
            // It was signed again before.
            return self.renew(key, days);
        }
        let approvals = self.approvals_under(&Self::open(&self.folder, previous)?.root)?;
        let file = self.metadata_file(approvals.version, RoleType::Targets);
        let digest = packed::sha256(&fs::read(&file)?);
        match approved {
            None => bail!(
                "nothing is signed yet. {} approves\n{approvals}If that is exactly what you \
                 approved, sign it again with\n  --approve {digest}\nThe replaced key's .last file \
                 ends with the same digest, unless somebody else has used the key.",
                file.display()
            ),
            Some(approved) => ensure!(
                approved.eq_ignore_ascii_case(&digest),
                "these aren't the approvals you named: the SHA-256 of {} is {digest}",
                file.display()
            ),
        }
        self.sign_approvals(approvals, key, days)
    }

    /// Makes the newest approvals current, for `days`, if an installed copy
    /// would believe them.
    pub fn publish(&self, key: &Path, days: u32) -> Result<Report> {
        self.check_current(key, RoleType::Snapshot)?;
        let approvals = self.approvals()?;
        let approved =
            NonZeroU64::new(approvals.version).context("nothing has been approved yet")?;
        let version = NonZeroU64::MIN.saturating_add(self.newest(RoleType::Snapshot)?);

        let targets = self.metadata_file(approved.get(), RoleType::Targets);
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
            let file = file_name(version.get(), RoleType::Snapshot);
            write(&metadata.join(file), snapshot.buffer())?;
            // Last, because this is what makes the rest current.
            write(&metadata.join("timestamp.json"), timestamp.buffer())
        };
        publish(rehearsal.path())?;
        let report = self.verify(rehearsal.path())?;
        publish(&self.metadata())?;
        self.record(key, RoleType::Snapshot)?;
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

    /// Checks that `key` may sign `role`.
    fn check_key(&self, key: &Path, role: RoleType) -> Result<()> {
        ensure!(
            self.key(role)? == SecretKey::read(key)?.public(),
            "{} can't sign the {role} role",
            key.display()
        );
        Ok(())
    }

    /// Checks that `key` may sign `role`, and that this is the feed it signed
    /// last. An installed copy accepts metadata of a version it has seen, so
    /// going on from an old copy of the feed could bring back what was
    /// withdrawn since.
    fn check_current(&self, key: &Path, role: RoleType) -> Result<()> {
        self.check_key(key, role)?;
        let newest = self.newest(role)?;
        let file = record_file(key);
        let record = match fs::read_to_string(&file) {
            Ok(record) => record,
            Err(e) if e.kind() == ErrorKind::NotFound && newest == 0 => return Ok(()),
            Err(e) if e.kind() == ErrorKind::NotFound => bail!(
                "{} is missing. It says what this key signed last. Only if {} is your newest feed, \
                 and nobody else can have changed it, make it again with this line:\n{}",
                file.display(),
                self.folder.display(),
                self.describe_newest(role)?
            ),
            Err(e) => return Err(e).with_context(|| format!("{} can't be read", file.display())),
        };
        let record = record.trim();
        let last = record.split_once(' ').and_then(|(v, _)| v.parse().ok());
        let last: u64 =
            last.with_context(|| format!("{} isn't a record of this key's", file.display()))?;
        // It is written after the feed, so it can be behind.
        ensure!(
            newest > last || (newest == last && self.describe_newest(role)? == record),
            "{} isn't the current feed. The last {role} this key signed are version {last}, and \
             these are {newest} or differ. Get the feed's newest folder.",
            self.folder.display()
        );
        Ok(())
    }

    /// Records what `key` signed last, beside it.
    fn record(&self, key: &Path, role: RoleType) -> Result<()> {
        let line = format!("{}\n", self.describe_newest(role)?);
        write(&record_file(key), line.as_bytes())
    }

    /// The newest version of `role`, and its file's digest.
    fn describe_newest(&self, role: RoleType) -> Result<String> {
        let version = self.newest(role)?;
        let file = fs::read(self.metadata_file(version, role))?;
        Ok(format!("{version} {}", packed::sha256(&file)))
    }

    /// Signs `approvals` as the version after them, and adds them to the feed.
    fn sign_approvals(&self, approvals: Approvals, key: &Path, days: u32) -> Result<()> {
        let version = NonZeroU64::MIN.saturating_add(approvals.version);
        let mut targets = Targets::new(SPEC.to_owned(), version, in_days(days).parse()?);
        for (name, target) in approvals.targets {
            targets.add_target(name.as_str().try_into()?, target);
        }
        let highest = serde_json::to_value(approvals.highest)?;
        targets._extra.insert(HIGHEST.to_owned(), highest);
        let signed = sign(targets, &self.root, key)?;
        let file = self.metadata_file(version.get(), RoleType::Targets);
        write(&file, signed.buffer())?;
        self.record(key, RoleType::Targets)
    }

    /// The newest approvals, for `key` to change.
    fn current_approvals(&self, key: &Path) -> Result<Approvals> {
        self.check_current(key, RoleType::Targets)?;
        self.approvals()
    }

    /// The newest approvals, published or not.
    fn approvals(&self) -> Result<Approvals> {
        self.approvals_under(&self.root).context(
            "if the promotion key was replaced, sign them again with renew --previous-root",
        )
    }

    /// The newest approvals, signed by the promotion key that `root` names.
    fn approvals_under(&self, root: &Root) -> Result<Approvals> {
        let version = self.newest(RoleType::Targets)?;
        if version == 0 {
            return Ok(Approvals {
                version,
                highest: None,
                targets: BTreeMap::new(),
            });
        }
        let file = self.metadata_file(version, RoleType::Targets);
        let signed: Signed<Targets> = parse(&file, &fs::read(&file)?)?;
        root.verify_role(&signed)
            .with_context(|| format!("{} isn't signed by the promotion key", file.display()))?;
        let highest = signed.signed._extra.get(HIGHEST);
        let highest =
            highest.with_context(|| format!("{} doesn't give the {HIGHEST}", file.display()))?;
        Ok(Approvals {
            version,
            highest: serde_json::from_value(highest.clone())?,
            targets: signed
                .signed
                .targets
                .into_iter()
                .map(|(name, target)| (name.raw().to_owned(), target))
                .collect(),
        })
    }

    /// The highest version of `role` in the feed, or 0.
    fn newest(&self, role: RoleType) -> Result<u64> {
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

    fn metadata_file(&self, version: u64, role: RoleType) -> PathBuf {
        self.metadata().join(file_name(version, role))
    }

    fn targets(&self) -> PathBuf {
        self.folder.join("targets")
    }
}

/// The name a version of `role` has in the feed.
fn file_name(version: u64, role: RoleType) -> String {
    format!("{version}.{role}.json")
}

/// Where what `key` signed last is recorded.
fn record_file(key: &Path) -> PathBuf {
    let mut name = key.as_os_str().to_owned();
    name.push(".last");
    name.into()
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

/// Signs `role` with the key in `key`, one that `root` names for it.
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
    .with_context(|| format!("signing with {} failed", key.display()))
}

/// Writes a file whole or not at all, even if the PC loses power.
fn write(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut unfinished = path.as_os_str().to_owned();
    unfinished.push(".new");
    let write = || -> std::io::Result<()> {
        let mut file = File::create(&unfinished)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        fs::rename(&unfinished, path)
    };
    write().with_context(|| format!("{} can't be written", path.display()))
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
