//! `fennec-promote`: how the maintainer promotes a tested release.
//!
//! It never builds, downloads or uploads anything. It checks files that already
//! exist, signs that they are approved, and keeps the update feed in a folder
//! that is copied to the server as it is. `docs/promoting-a-release.md` has the
//! whole procedure.

mod downloads;
mod feed;
mod keys;
mod packed;
mod publisher;

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail, ensure};
use clap::{Args, Parser, Subcommand};
use semver::Version;

use packed::{Artifact, Packed};

/// How long approvals last. Each promotion, withdrawal and renewal starts it
/// again for all of them.
const APPROVED_DAYS: u32 = 90;

#[derive(Parser)]
#[command(
    name = "fennec-promote",
    version,
    about = "Approve a tested Fennec Overlays release, and keep the update feed fresh"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Make a private key, and its public half beside it with `.pub` added.
    MakeKey {
        /// The private key's new file, outside every Git checkout.
        key: PathBuf,
    },
    /// Start a feed, with a root that names who may sign. Done once, offline.
    MakeRoot {
        /// The feed's folder.
        #[arg(long)]
        feed: PathBuf,
        /// The root's private key.
        #[arg(long)]
        root_key: PathBuf,
        /// A second copy of the root's private key, kept somewhere else.
        #[arg(long)]
        backup: PathBuf,
        /// The public key that will approve releases.
        #[arg(long)]
        promotion_key: PathBuf,
        /// The public key that will keep the feed fresh.
        #[arg(long)]
        online_key: PathBuf,
        /// Where to write the promotion key's reference, which drivers check a
        /// download against.
        #[arg(long)]
        reference: PathBuf,
        /// How many days the root lasts.
        #[arg(long, default_value_t = 365)]
        days: u32,
    },
    /// Approve one tested release. Publish the feed afterwards.
    Promote {
        /// The version to promote.
        version: Version,
        /// The folder with the release's files, as they were tested.
        #[arg(long)]
        release: PathBuf,
        #[command(flatten)]
        feed: Feed,
        /// The promotion private key.
        #[arg(long)]
        key: PathBuf,
        /// The SHA-256 of the package that was tested.
        #[arg(long)]
        approve: Option<String>,
        /// Whose Windows signature every program has to carry. Needed from 1.0.
        #[arg(long)]
        publisher: Option<String>,
        /// How many days the feed's approvals last from now.
        #[arg(long, default_value_t = APPROVED_DAYS)]
        days: u32,
    },
    /// Withdraw a release's approval. Publish the feed afterwards.
    Withdraw {
        /// The version to withdraw.
        version: Version,
        #[command(flatten)]
        feed: Feed,
        /// The promotion private key.
        #[arg(long)]
        key: PathBuf,
        /// How many days the feed's other approvals last from now.
        #[arg(long, default_value_t = APPROVED_DAYS)]
        days: u32,
    },
    /// Let the approvals last longer. Publish the feed afterwards.
    Renew {
        #[command(flatten)]
        feed: Feed,
        /// The promotion private key.
        #[arg(long)]
        key: PathBuf,
        /// How many days the feed's approvals last from now.
        #[arg(long, default_value_t = APPROVED_DAYS)]
        days: u32,
    },
    /// Read a feed as an installed copy would, and say what it approves.
    Check {
        #[command(flatten)]
        feed: Feed,
    },
    /// Make the newest approvals current. Run it again to keep them so.
    Publish {
        #[command(flatten)]
        feed: Feed,
        /// The online private key.
        #[arg(long)]
        key: PathBuf,
        /// How many days until installed copies stop believing the feed.
        #[arg(long, default_value_t = 7)]
        days: u32,
    },
}

#[derive(Args)]
struct Feed {
    /// The feed's folder.
    #[arg(long)]
    feed: PathBuf,
    /// The root the app ships. The feed's own copy isn't trusted.
    #[arg(long)]
    root: PathBuf,
}

impl Feed {
    fn open(&self) -> Result<feed::Feed> {
        feed::Feed::open(&self.feed, &self.root)
    }
}

fn main() -> Result<()> {
    match Cli::parse().command {
        Command::MakeKey { key } => {
            println!("{}", keys::make(&key)?.fingerprint());
        }
        Command::MakeRoot {
            feed,
            root_key,
            backup,
            promotion_key,
            online_key,
            reference,
            days,
        } => {
            check_backup(&root_key, &backup)?;
            let promotion = keys::PublicKey::read(&promotion_key)?;
            let line = promotion.reference();
            let fingerprint = promotion.fingerprint();
            let keys = feed::Keys {
                root: root_key,
                promotion,
                online: keys::PublicKey::read(&online_key)?,
            };
            feed::start(&feed, &keys, days)?;
            fs::write(&reference, line)?;
            println!("The promotion key is {fingerprint}");
        }
        Command::Promote {
            version,
            release,
            feed,
            key,
            approve,
            publisher,
            days,
        } => {
            let packed = Packed::read(&release, version)?;
            let publisher = publisher.as_deref();
            check_publisher(&packed, publisher)?;
            check_approval(&packed, approve.as_deref())?;
            feed.open()?.approve(&packed, &key, days)?;
            let key = keys::SecretKey::read(&key)?;
            downloads::write(&release, &packed, publisher, &key)?;
        }
        Command::Withdraw {
            version,
            feed,
            key,
            days,
        } => feed.open()?.withdraw(version, &key, days)?,
        Command::Renew { feed, key, days } => feed.open()?.renew(&key, days)?,
        Command::Publish { feed, key, days } => println!("{}", feed.open()?.publish(&key, days)?),
        Command::Check { feed } => println!("{}", feed.open()?.check()?),
    }
    Ok(())
}

/// Checks who signed the programs. Before 1.0 nobody has to.
fn check_publisher(packed: &Packed, publisher: Option<&str>) -> Result<()> {
    let version = &packed.release.version;
    match publisher {
        Some(publisher) => publisher::check(packed, publisher)?,
        None if version.major == 0 => eprintln!(
            "Warning: {version} isn't signed for Windows. Put INSTALL.md, which says so, in the \
             release's notes."
        ),
        None => bail!(
            "from 1.0 every program has to be signed for Windows. Name who signed {version} with \
             --publisher."
        ),
    }
    Ok(())
}

/// Checks that the maintainer named the package they tested. Signing is never
/// the default.
fn check_approval(packed: &Packed, approved: Option<&str>) -> Result<()> {
    let Artifact { name, .. } = &packed.package;
    let digest = packed.package.sha256();
    match approved {
        None => bail!(
            "nothing is signed yet. If you tested exactly these files, approve them with\n  \
             --approve {digest}\nIt has to be the SHA-256 of the {name} you tested."
        ),
        // Windows prints a digest in capitals.
        Some(approved) => ensure!(
            approved.eq_ignore_ascii_case(&digest),
            "this {name} isn't the package you approved: its SHA-256 is {digest}"
        ),
    }
    Ok(())
}

/// Checks that the root key can be lost once.
fn check_backup(key: &Path, backup: &Path) -> Result<()> {
    let read = |path: &Path| -> Result<_> {
        let bytes = fs::read(path).with_context(|| format!("{} can't be read", path.display()))?;
        Ok((path.canonicalize()?, bytes))
    };
    let (key_file, key_bytes) = read(key)?;
    let (backup_file, backup_bytes) = read(backup)?;
    ensure!(
        key_file != backup_file,
        "{} is the same file as the root key, not a second copy",
        backup.display()
    );
    ensure!(
        key_bytes == backup_bytes,
        "{} isn't a copy of the root key",
        backup.display()
    );
    Ok(())
}
