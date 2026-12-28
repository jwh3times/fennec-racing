//! `fennec-promote`: how the maintainer promotes a tested release.
//!
//! It never builds, downloads or uploads anything. It checks files that already
//! exist, signs that they are approved, and keeps the update feed in a folder
//! that is copied to the server as it is. `docs/promoting-a-release.md` has the
//! procedure, and `docs/recovering-from-a-bad-release.md` what to do when a
//! release or a key goes bad.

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

use packed::{CHECKED, Packed, SUMS};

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
    /// Start a feed, with a root that names who may sign. Done offline, once, and
    /// again if the root key is lost.
    MakeRoot {
        /// The feed's folder.
        #[arg(long)]
        feed: PathBuf,
        /// The feed's newest root, if every copy of its key is lost. The feed
        /// goes on from a new one, which copies get with their next update.
        #[arg(long)]
        replaces: Option<PathBuf>,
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
    /// Replace the root before it lapses, or any of the keys. Done offline.
    ChangeRoot {
        #[command(flatten)]
        feed: Feed,
        /// The root's private key.
        #[arg(long)]
        root_key: PathBuf,
        /// The private key that takes the root key's place.
        #[arg(long, requires = "backup")]
        new_root_key: Option<PathBuf>,
        /// A second copy of the new root key, kept somewhere else.
        #[arg(long, requires = "new_root_key")]
        backup: Option<PathBuf>,
        /// The public key that will approve releases from now on.
        #[arg(long, requires = "reference")]
        promotion_key: Option<PathBuf>,
        /// Where to write the new promotion key's reference.
        #[arg(long, requires = "promotion_key")]
        reference: Option<PathBuf>,
        /// The public key that will keep the feed fresh from now on.
        #[arg(long)]
        online_key: Option<PathBuf>,
        /// How many days the root lasts from now.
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
        #[command(flatten)]
        signing: Signing,
        /// The SHA-256 of the SHA256SUMS.txt that lists the files that were tested.
        #[arg(long)]
        approve: Option<String>,
        /// Whose Windows signature every program has to carry. Needed from 1.0.
        #[arg(long)]
        publisher: Option<String>,
    },
    /// Withdraw a release's approval. Publish the feed afterwards.
    Withdraw {
        /// The version to withdraw.
        version: Version,
        #[command(flatten)]
        feed: Feed,
        #[command(flatten)]
        signing: Signing,
    },
    /// Let the approvals last longer. Publish the feed afterwards.
    Renew {
        #[command(flatten)]
        feed: Feed,
        #[command(flatten)]
        signing: Signing,
        /// The root that named the last promotion key, if it was replaced since
        /// these approvals were signed.
        #[arg(long)]
        previous_root: Option<PathBuf>,
        /// The SHA-256 of the approvals to sign again, with --previous-root.
        #[arg(long, requires = "previous_root")]
        approve: Option<String>,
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
    /// The feed's newest root, from your own copy. The feed's isn't trusted.
    #[arg(long)]
    root: PathBuf,
}

impl Feed {
    fn open(&self) -> Result<feed::Feed> {
        feed::Feed::open(&self.feed, &self.root)
    }
}

/// How a command that changes the approvals signs them.
#[derive(Args)]
struct Signing {
    /// The promotion private key.
    #[arg(long)]
    key: PathBuf,
    /// How many days all of the feed's approvals last from now.
    #[arg(long, default_value_t = 90)]
    days: u32,
}

fn main() -> Result<()> {
    match Cli::parse().command {
        Command::MakeKey { key } => {
            println!("{}", keys::make(&key)?.fingerprint());
        }
        Command::MakeRoot {
            feed,
            replaces,
            root_key,
            backup,
            promotion_key,
            online_key,
            reference,
            days,
        } => {
            check_backup(&root_key, &backup)?;
            let promotion = keys::PublicKey::read(&promotion_key)?;
            let fingerprint = promotion.fingerprint();
            let keys = feed::Keys {
                root_key,
                promotion,
                online: keys::PublicKey::read(&online_key)?,
            };
            feed::start(&feed, &keys, &reference, replaces.as_deref(), days)?;
            println!("The promotion key is {fingerprint}");
        }
        Command::ChangeRoot {
            feed,
            root_key,
            new_root_key,
            backup,
            promotion_key,
            reference,
            online_key,
            days,
        } => {
            if let (Some(key), Some(backup)) = (&new_root_key, &backup) {
                check_backup(key, backup)?;
            }
            let read = |path: &PathBuf| keys::PublicKey::read(path);
            let promotion = promotion_key.as_ref().map(read).transpose()?;
            let fingerprint = promotion.as_ref().map(keys::PublicKey::fingerprint);
            let new = feed::NewKeys {
                root_key: new_root_key.as_deref(),
                promotion: promotion.zip(reference.as_deref()),
                online: online_key.as_ref().map(read).transpose()?,
            };
            let root = feed.open()?.change_root(&root_key, new, days)?;
            if let Some(fingerprint) = fingerprint {
                println!("The promotion key is {fingerprint}");
            }
            println!("The next release has to ship {}", root.display());
        }
        Command::Promote {
            version,
            release,
            feed,
            signing: Signing { key, days },
            approve,
            publisher,
        } => {
            let packed = Packed::read(&release, version)?;
            let publisher = publisher.as_deref();
            check_publisher(&packed, publisher)?;
            check_approval(&packed, approve.as_deref())?;
            check_updates(&release, &packed)?;
            feed.open()?.approve(&packed, &key, days)?;
            let key = keys::SecretKey::read(&key)?;
            downloads::write(&release, &packed, publisher, &key)?;
        }
        Command::Withdraw {
            version,
            feed,
            signing: Signing { key, days },
        } => feed.open()?.withdraw(version, &key, days)?,
        Command::Renew {
            feed,
            signing: Signing { key, days },
            previous_root,
            approve,
        } => {
            let feed = feed.open()?;
            match previous_root {
                None => feed.renew(&key, days)?,
                Some(previous) => feed.sign_again(&key, &previous, approve.as_deref(), days)?,
            }
        }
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

/// Checks that the maintainer named the files they tested, by the checksums of
/// all three. Signing is never the default.
fn check_approval(packed: &Packed, approved: Option<&str>) -> Result<()> {
    let digest = packed.sums.sha256();
    match approved {
        None => bail!(
            "nothing is signed yet. If you tested exactly these files, approve them with\n  \
             --approve {digest}\nIt has to be the SHA-256 of the {SUMS} you tested them with."
        ),
        // Windows prints a digest in capitals.
        Some(approved) => ensure!(
            approved.eq_ignore_ascii_case(&digest),
            "these aren't the files you approved: the SHA-256 of their {SUMS} is {digest}"
        ),
    }
    Ok(())
}

/// Checks that updating was tried with these files. A copy that installs them
/// has nothing else to install the next version with.
fn check_updates(folder: &Path, packed: &Packed) -> Result<()> {
    let passed = fs::read_to_string(folder.join(CHECKED)).unwrap_or_default();
    ensure!(
        passed.trim_end() == format!("{}  {SUMS}", packed.sums.sha256()),
        "these files have no {CHECKED} of their own. Run packaging/check-update.mjs on them: it \
         leaves one when it passes."
    );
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
