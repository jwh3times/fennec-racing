//! Trusted updates for an installed copy of Fennec Overlays: download the
//! package the maintainer approved, check it again, and hand it to Velopack's
//! updater.
//!
//! The approval is metadata signed under The Update Framework (TUF), checked
//! from a root the app ships, so it doesn't depend on where the feed is hosted.
//! Velopack's updater checks nothing: it installs whatever file it is given.

use std::ffi::OsStr;
use std::fs::{self, File};
use std::io;
use std::num::NonZeroU64;
use std::path::PathBuf;

use aws_lc_rs::digest::{Context, SHA256};
use semver::Version;
use tough::schema::{Root, Signed};
use tough::{Prefix, Repository, RepositoryLoader, TargetName};
use url::Url;

#[cfg(windows)]
mod install;
mod release;
pub mod testing;

#[cfg(windows)]
use install::LockedPackage;
pub use release::Release;

/// What an [`Updater`] works with.
pub struct Config {
    /// The trusted root metadata the app ships.
    pub root: Vec<u8>,
    /// Where the feed's signed metadata is.
    pub metadata: Url,
    /// Where the feed's packages are.
    pub targets: Url,
    /// The version installed.
    pub installed: Version,
    /// Where the newest metadata seen is kept, to notice older metadata coming
    /// back. It has to outlive updates.
    pub trust: PathBuf,
    /// Where a downloaded package waits. Anything else in it is deleted.
    pub staging: PathBuf,
    /// Where the app is installed, with Velopack's `Update.exe` in it.
    pub install: PathBuf,
    /// Where Velopack's updater writes its log.
    pub log: PathBuf,
}

/// What Velopack's updater does once it has installed the package.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Then {
    /// Starts the new version.
    Restart,
    /// Leaves the app closed.
    Stop,
}

/// Why nothing was staged or installed. The installed version is untouched.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The approval couldn't be confirmed: the feed can't be reached, or what
    /// it serves is expired, older than what was seen before or not signed by
    /// the right keys.
    #[error("the update feed's approval couldn't be confirmed")]
    Unconfirmed(#[source] Box<tough::error::Error>),
    /// The approved package couldn't be downloaded whole and unchanged.
    #[error("the approved package couldn't be downloaded")]
    Download(#[source] Box<tough::error::Error>),
    /// The staged package isn't the one approved any more.
    #[error("{} changed after it was downloaded", .0.display())]
    Changed(PathBuf),
    /// Velopack's updater couldn't be started.
    #[error("Velopack's updater couldn't be started")]
    UpdateExe(#[source] io::Error),
    #[error(transparent)]
    Io(#[from] io::Error),
}

/// Stages updates and installs them.
pub struct Updater {
    config: Config,
}

/// A package the feed approves, and what its bytes have to be.
struct Approved {
    name: TargetName,
    version: Version,
    length: u64,
    sha256: Vec<u8>,
}

impl Updater {
    pub fn new(config: Config) -> Self {
        Self { config }
    }

    /// Downloads the newest approved package above the installed version,
    /// unless it is here already, and answers its version. `None` means there
    /// is nothing to update to. Any other package staged before is deleted.
    pub fn stage(&self) -> Result<Option<Version>, Error> {
        runtime()?.block_on(async {
            let feed = self.refresh().await?;
            let approved = self.approved(&feed);
            self.clear_all_but(approved.as_ref())?;
            let Some(approved) = approved else {
                return Ok(None);
            };
            if !self.is_staged(&approved)? {
                // It is written under another name, and only takes its own
                // once its length and digest match.
                feed.save_target(&approved.name, &self.config.staging, Prefix::None)
                    .await
                    .map_err(|e| Error::Download(Box::new(e)))?;
            }
            Ok(Some(approved.version))
        })
    }

    /// Checks the staged package again, against a fresh approval, and starts
    /// Velopack's updater on it. The app has to exit now: the updater waits a
    /// minute for that, then stops the app itself.
    ///
    /// Answers the version handed over. `None` means the newest approved
    /// package isn't staged, as when the staged one has been withdrawn.
    #[cfg(windows)]
    pub fn install_on_exit(&self, then: Then) -> Result<Option<Version>, Error> {
        let feed = runtime()?.block_on(self.refresh())?;
        let Some(approved) = self.approved(&feed) else {
            return Ok(None);
        };
        let path = self.path(&approved);
        let package = match LockedPackage::open(&path) {
            Ok(package) => package,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e.into()),
        };
        if !approved.matches(package.file())? {
            return Err(Error::Changed(path));
        }
        package
            .install_on_exit(&self.config.install, &self.config.log, then)
            .map_err(Error::UpdateExe)?;
        Ok(Some(approved.version))
    }

    /// The feed's current approval.
    async fn refresh(&self) -> Result<Repository, Error> {
        fs::create_dir_all(&self.config.trust)?;
        let root = self.root()?;
        RepositoryLoader::new(
            &root,
            self.config.metadata.clone(),
            self.config.targets.clone(),
        )
        .datastore(&self.config.trust)
        .load()
        .await
        .map_err(|e| Error::Unconfirmed(Box::new(e)))
    }

    /// The root to start from: the one kept from last time, unless the app ships
    /// a newer one or the kept one is damaged.
    ///
    /// The client can walk from the shipped root every time, but once a key has
    /// changed since that root it then forgets the newest metadata seen, on
    /// every refresh, and would take a withdrawn approval back.
    fn root(&self) -> io::Result<Vec<u8>> {
        let kept = match fs::read(self.config.trust.join("root.json")) {
            Ok(kept) => kept,
            Err(e) if e.kind() == io::ErrorKind::NotFound => Vec::new(),
            Err(e) => return Err(e),
        };
        let shipped = &self.config.root;
        let newer = root_version(&kept) > root_version(shipped);
        Ok(if newer { kept } else { shipped.clone() })
    }

    /// The newest package `feed` approves for this app, if it is an update.
    fn approved(&self, feed: &Repository) -> Option<Approved> {
        feed.all_targets()
            .filter_map(|(name, target)| {
                let release = Release::of(target)?;
                let ours = release == Release::full(release.version.clone())
                    && name.raw() == release.file_name()
                    // Build metadata doesn't make a version newer, though
                    // comparing them says it does.
                    && release.version.build.is_empty()
                    && release.version > self.config.installed;
                ours.then(|| Approved {
                    name: name.clone(),
                    version: release.version,
                    length: target.length,
                    sha256: target.hashes.sha256.to_vec(),
                })
            })
            .max_by(|a, b| a.version.cmp(&b.version))
    }

    /// Makes the staging folder, and deletes everything in it but `approved`.
    fn clear_all_but(&self, approved: Option<&Approved>) -> io::Result<()> {
        fs::create_dir_all(&self.config.staging)?;
        for entry in fs::read_dir(&self.config.staging)? {
            let entry = entry?;
            if approved.is_none_or(|a| entry.file_name() != OsStr::new(a.name.raw())) {
                if entry.file_type()?.is_dir() {
                    fs::remove_dir_all(entry.path())?;
                } else {
                    fs::remove_file(entry.path())?;
                }
            }
        }
        Ok(())
    }

    fn is_staged(&self, approved: &Approved) -> io::Result<bool> {
        match File::open(self.path(approved)) {
            Ok(file) => approved.matches(&file),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(e) => Err(e),
        }
    }

    /// Where `approved` is staged.
    fn path(&self, approved: &Approved) -> PathBuf {
        self.config.staging.join(approved.name.raw())
    }
}

impl Approved {
    /// Whether `file` holds exactly the approved bytes.
    fn matches(&self, mut file: &File) -> io::Result<bool> {
        if file.metadata()?.len() != self.length {
            return Ok(false);
        }
        let mut digest = Sha256(Context::new(&SHA256));
        io::copy(&mut file, &mut digest)?;
        Ok(digest.0.finish().as_ref() == self.sha256)
    }
}

/// A digest that takes whatever is written to it.
struct Sha256(Context);

impl io::Write for Sha256 {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.update(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// The version of a root that is signed by its own keys.
fn root_version(root: &[u8]) -> Option<NonZeroU64> {
    let root: Signed<Root> = serde_json::from_slice(root).ok()?;
    root.signed.verify_role(&root).ok()?;
    Some(root.signed.version)
}

fn runtime() -> io::Result<tokio::runtime::Runtime> {
    tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
}
