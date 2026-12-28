//! The keys, each in a file of its own, and what they sign for a driver to
//! check without an installed copy.
//!
//! A private key is unencrypted PKCS #8, so where it is kept is what protects
//! it. Its public half is written beside it as an OpenSSH public key, because
//! Windows comes with `ssh-keygen`, which can check a signature made with it.

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use aws_lc_rs::digest::{SHA256, SHA512, digest};
use aws_lc_rs::rand::SystemRandom;
use aws_lc_rs::signature::{Ed25519KeyPair, KeyPair};
use base64::Engine;
use base64::engine::general_purpose::{STANDARD, STANDARD_NO_PAD};
use tough::schema::key::{Ed25519Key, Ed25519Scheme, Key};

/// What OpenSSH calls the only kind of key made here.
const KIND: &str = "ssh-ed25519";
/// Who a signature is from, in the key reference and `ssh-keygen -I`.
pub const IDENTITY: &str = "fennec-racing";
/// What a signature is for, in `ssh-keygen -n`. One made for something else is
/// no use here.
pub const NAMESPACE: &str = "fennec-overlays-release";

/// The public half of a key.
#[derive(Clone, PartialEq, Eq)]
pub struct PublicKey(Vec<u8>);

impl PublicKey {
    /// Reads an OpenSSH public key file.
    pub fn read(path: &Path) -> Result<Self> {
        let text = fs::read_to_string(path)
            .with_context(|| format!("{} can't be read", path.display()))?;
        Self::parse(&text)
            .with_context(|| format!("{} isn't an Ed25519 public key", path.display()))
    }

    fn parse(text: &str) -> Option<Self> {
        let mut words = text.split_whitespace();
        if words.next()? != KIND {
            return None;
        }
        let blob = STANDARD.decode(words.next()?).ok()?;
        let key = Self(blob.get(blob.len().checked_sub(32)?..)?.to_vec());
        (key.blob() == blob).then_some(key)
    }

    /// The key as OpenSSH writes it in binary.
    fn blob(&self) -> Vec<u8> {
        [field(KIND.as_bytes()), field(&self.0)].concat()
    }

    /// The key as one line of an OpenSSH file, without a comment.
    pub fn line(&self) -> String {
        format!("{KIND} {}", STANDARD.encode(self.blob()))
    }

    /// The line `ssh-keygen -Y verify` reads the key from.
    pub fn reference(&self) -> String {
        format!("{IDENTITY} {}\n", self.line())
    }

    /// What a person compares, as `ssh-keygen -l` prints it.
    pub fn fingerprint(&self) -> String {
        let digest = digest(&SHA256, &self.blob());
        format!("SHA256:{}", STANDARD_NO_PAD.encode(digest))
    }

    /// A key that a root names.
    pub fn from_tuf(key: &Key) -> Result<Self> {
        match key {
            Key::Ed25519 { keyval, .. } => Ok(Self(keyval.public.to_vec())),
            _ => bail!("the root names a key that isn't Ed25519"),
        }
    }

    /// The key as a root names it.
    pub fn tuf(&self) -> Key {
        Key::Ed25519 {
            keyval: Ed25519Key {
                public: self.0.clone().into(),
                _extra: HashMap::new(),
            },
            scheme: Ed25519Scheme::Ed25519,
            _extra: HashMap::new(),
        }
    }
}

/// Makes a private key in `path` and its public half beside it.
pub fn make(path: &Path) -> Result<PublicKey> {
    let folder = std::path::absolute(path)?;
    let folder = folder.parent().context("a key needs a file name")?;
    let folder = folder
        .canonicalize()
        .with_context(|| format!("there is no folder {}", folder.display()))?;
    if let Some(checkout) = folder.ancestors().find(|f| f.join(".git").exists()) {
        bail!(
            "{} is a Git checkout. Keep private keys out of every repository.",
            checkout.display()
        );
    }
    let pkcs8 = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new())
        .context("the system gave no random numbers")?;
    write_new(path, pkcs8.as_ref())?;
    let public = SecretKey::read(path)?.public();
    let line = format!("{} {IDENTITY}\n", public.line());
    write_new(&public_file(path), line.as_bytes())?;
    Ok(public)
}

/// The private half of a key.
pub struct SecretKey(Ed25519KeyPair);

impl SecretKey {
    /// Reads a key that `make` made.
    pub fn read(path: &Path) -> Result<Self> {
        let key = fs::read(path).with_context(|| format!("{} can't be read", path.display()))?;
        Ed25519KeyPair::from_pkcs8(&key)
            .map(Self)
            .with_context(|| format!("{} isn't a key made by make-key", path.display()))
    }

    pub fn public(&self) -> PublicKey {
        PublicKey(self.0.public_key().as_ref().to_vec())
    }

    /// Signs a file's bytes for `ssh-keygen -Y verify`, as OpenSSH's
    /// `PROTOCOL.sshsig` describes. What is signed starts with a word of its
    /// own, so it can't be taken for the feed's metadata.
    pub fn sign_file(&self, bytes: &[u8]) -> String {
        const MAGIC: &[u8] = b"SSHSIG";
        let hash = "sha512";
        let about = [
            field(NAMESPACE.as_bytes()),
            // Reserved.
            field(b""),
            field(hash.as_bytes()),
        ]
        .concat();
        let digest = field(digest(&SHA512, bytes).as_ref());
        let signature = self.0.sign(&[MAGIC, &about, &digest].concat());
        let signature = [field(KIND.as_bytes()), field(signature.as_ref())].concat();
        let version = 1_u32.to_be_bytes();
        let key = field(&self.public().blob());
        let blob = [MAGIC, &version, &key, &about, &field(&signature)].concat();

        let encoded = STANDARD.encode(blob);
        let mut armored = String::from("-----BEGIN SSH SIGNATURE-----\n");
        for line in encoded.as_bytes().chunks(70) {
            armored.push_str(std::str::from_utf8(line).expect("base64 is ASCII"));
            armored.push('\n');
        }
        armored + "-----END SSH SIGNATURE-----\n"
    }
}

/// Where the public half of the key in `path` is written.
fn public_file(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".pub");
    name.into()
}

fn write_new(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut file = File::create_new(path).with_context(|| {
        let path = path.display();
        format!("{path} can't be made. A key is never replaced.")
    })?;
    file.write_all(bytes)?;
    file.sync_all()?;
    Ok(())
}

/// A length and then the bytes, as OpenSSH joins them.
fn field(bytes: &[u8]) -> Vec<u8> {
    let length = u32::try_from(bytes.len()).expect("a field is short");
    [&length.to_be_bytes(), bytes].concat()
}
