//! The files `packaging/pack.mjs` makes, and whether they are one release.

use std::collections::BTreeMap;
use std::fs;
use std::io::{Cursor, Read};
use std::path::Path;

use anyhow::{Context, Result, ensure};
use aws_lc_rs::digest::{SHA256, digest};
use fennec_update::Release;
use semver::Version;
use zip::ZipArchive;

pub const SUMS: &str = "SHA256SUMS.txt";

/// What `packaging/check-update.mjs` leaves beside the files it passed.
pub const CHECKED: &str = "UPDATE-CHECK.txt";

/// The feed that installed copies read, as `packaging/packages.mjs` has it.
const FEED: &str = "https://updates.fennecracing.com/overlays/";

/// The file beside the app that says which feed it reads and whose approvals it
/// believes.
const SOURCE: &str = "update-feed.json";

/// The files in an archive, by their path there.
type Files = BTreeMap<String, Vec<u8>>;

/// One file of a release.
pub struct Artifact {
    pub name: String,
    pub bytes: Vec<u8>,
}

/// A release whose files agree with each other. Everything is read once, so
/// what was checked is what is signed.
pub struct Packed {
    pub release: Release,
    pub installer: Artifact,
    pub portable: Artifact,
    pub package: Artifact,
    /// The checksums of the other three, so its own digest stands for them all.
    pub sums: Artifact,
}

impl Artifact {
    fn read(folder: &Path, name: String) -> Result<Self> {
        let bytes = fs::read(folder.join(&name))
            .with_context(|| format!("{name} can't be read from {}", folder.display()))?;
        Ok(Self { name, bytes })
    }

    pub fn sha256(&self) -> String {
        sha256(&self.bytes)
    }
}

impl Packed {
    /// Reads `version` from `folder`, and refuses it if anything in it
    /// disagrees.
    pub fn read(folder: &Path, version: Version) -> Result<Self> {
        let release = Release::full(version);
        let id = &release.package;
        let channel = &release.channel;
        let packed = Self {
            installer: Artifact::read(folder, format!("{id}-{channel}-Setup.exe"))?,
            portable: Artifact::read(folder, format!("{id}-{channel}-Portable.zip"))?,
            package: Artifact::read(folder, release.file_name())?,
            sums: Artifact::read(folder, SUMS.to_owned())?,
            release,
        };
        packed.check_sums()?;
        check_manifest(&packed.package, &packed.release)?;
        packed.check_same_build()?;
        Ok(packed)
    }

    /// The installer, the ZIP and the package.
    pub fn artifacts(&self) -> [&Artifact; 3] {
        [&self.installer, &self.portable, &self.package]
    }

    /// The programs in the package, by their path there.
    pub fn programs(&self) -> Result<Vec<(String, Vec<u8>)>> {
        let mut files = unzip(&self.package)?;
        files.retain(|name, _| {
            let name = name.to_lowercase();
            name.ends_with(".exe") || name.ends_with(".dll")
        });
        Ok(files.into_iter().collect())
    }

    /// Checks that a copy of it can be updated later: that it reads the real
    /// feed, and believes `root`.
    pub fn check_source(&self, root: &[u8]) -> Result<()> {
        #[derive(serde::Deserialize)]
        struct Source {
            feed: String,
            root: String,
        }
        let wrong = || format!("its {SOURCE} would keep it from updating again");
        let source = unzip(&self.package)?
            .remove(&format!("lib/app/{SOURCE}"))
            .context("it has none. Commit the root as data/root.json, then pack it again")
            .with_context(wrong)?;
        let source: Source = serde_json::from_slice(&source).with_context(wrong)?;
        ensure!(
            source.feed == FEED,
            "{}: it reads {}, not {FEED}",
            wrong(),
            source.feed
        );
        ensure!(
            source.root.as_bytes() == root,
            "{}: it doesn't believe the root given with --root",
            wrong()
        );
        Ok(())
    }

    /// Checks that the checksums are for these three files, and no others.
    fn check_sums(&self) -> Result<()> {
        let sums =
            std::str::from_utf8(&self.sums.bytes).with_context(|| format!("{SUMS} isn't text"))?;
        let mut listed: Vec<_> = sums.lines().collect();
        for artifact in self.artifacts() {
            let line = format!("{}  {}", artifact.sha256(), artifact.name);
            let at = listed.iter().position(|listed| *listed == line);
            let at = at.with_context(|| {
                let name = &artifact.name;
                format!("{SUMS} doesn't have the checksum of this {name}")
            })?;
            listed.remove(at);
        }
        ensure!(listed.is_empty(), "{SUMS} also lists {}", listed.join(", "));
        Ok(())
    }

    /// Checks that the installer and the ZIP hold what the package does.
    fn check_same_build(&self) -> Result<()> {
        let package = &self.package.bytes;
        ensure!(
            self.installer
                .bytes
                .windows(package.len())
                .any(|w| w == package),
            "{} installs another build than {}",
            self.installer.name,
            self.package.name
        );
        let expected = portable(unzip(&self.package)?);
        let actual = unzip(&self.portable)?;
        let names = expected.keys().chain(actual.keys());
        for name in names {
            ensure!(
                expected.get(name) == actual.get(name),
                "{} has another {name} than {}",
                self.portable.name,
                self.package.name
            );
        }
        Ok(())
    }
}

/// Checks that `package` describes itself as `release`. An installed copy
/// believes what is signed and doesn't look.
pub fn check_manifest(package: &Artifact, release: &Release) -> Result<()> {
    let wrong = || format!("the manifest in {} isn't this release's", package.name);
    let manifest = unzip(package)?
        .remove(&format!("{}.nuspec", release.package))
        .context("it has none")
        .with_context(wrong)?;
    check_fields(&manifest, release).with_context(wrong)
}

fn check_fields(manifest: &[u8], release: &Release) -> Result<()> {
    let text = std::str::from_utf8(manifest)?;
    let manifest = roxmltree::Document::parse(text.trim_start_matches('\u{feff}'))?;
    let version = release.version.to_string();
    // Velopack's names for the only system and architecture there are.
    ensure!(release.os == "windows" && release.arch == "x86_64");
    for (field, expected) in [
        ("id", release.package.as_str()),
        ("version", &version),
        ("channel", &release.channel),
        ("os", "win"),
        ("rid", "win-x64"),
        ("machineArchitecture", "x64"),
    ] {
        let found: Vec<_> = manifest
            .descendants()
            .filter(|node| node.tag_name().name() == field)
            .map(|node| node.text().unwrap_or_default())
            .collect();
        ensure!(
            found == [expected],
            "its {field} is {found:?}, not {expected:?}"
        );
    }
    Ok(())
}

/// What the portable ZIP holds when it is made from a package's files.
fn portable(package: Files) -> Files {
    let mut files: Files = package
        .into_iter()
        .filter_map(|(name, contents)| {
            let name = name.strip_prefix("lib/app/")?;
            let name = match name.strip_suffix("_ExecutionStub.exe") {
                Some(title) => format!("{title}.exe"),
                None if name == "Squirrel.exe" => "Update.exe".to_owned(),
                None => format!("current/{name}"),
            };
            Some((name, contents))
        })
        .collect();
    files.insert(".portable".to_owned(), Vec::new());
    files
}

fn unzip(artifact: &Artifact) -> Result<Files> {
    let name = &artifact.name;
    let read = || -> Result<Files> {
        let mut archive = ZipArchive::new(Cursor::new(&artifact.bytes))?;
        let mut files = Files::new();
        for index in 0..archive.len() {
            let mut entry = archive.by_index(index)?;
            if entry.is_dir() {
                continue;
            }
            let entry_name = entry.name()?.into_owned();
            let mut contents = Vec::new();
            entry.read_to_end(&mut contents)?;
            files.insert(entry_name, contents);
        }
        Ok(files)
    };
    read().with_context(|| format!("{name} can't be unpacked"))
}

pub fn sha256(bytes: &[u8]) -> String {
    hex(digest(&SHA256, bytes).as_ref())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}
