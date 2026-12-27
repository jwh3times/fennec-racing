//! A synthetic release with the layout `packaging/pack.mjs` gives a real one.
//! `packaging/check-promotion.mjs` does the same with real packages.

use std::collections::BTreeMap;
use std::fs;
use std::io::{Cursor, Write};
use std::path::Path;

use aws_lc_rs::digest::{SHA256, digest};
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

pub const INSTALLER: &str = "FennecRacing.Overlays-win-Setup.exe";
pub const PORTABLE: &str = "FennecRacing.Overlays-win-Portable.zip";
pub const SUMS: &str = "SHA256SUMS.txt";
pub const CHECKED: &str = "UPDATE-CHECK.txt";

pub type Files = BTreeMap<String, Vec<u8>>;

pub struct Release {
    pub version: String,
    /// The package's own description of itself.
    pub manifest: String,
    /// What is in the package's `lib/app`, but for the manifest's copy.
    pub app: Files,
    /// What comes before the package in the installer.
    pub installer: Vec<u8>,
}

impl Release {
    pub fn new(version: &str) -> Self {
        let manifest = format!(
            r#"<?xml version="1.0" encoding="utf-8"?>
<package xmlns="http://schemas.microsoft.com/packaging/2010/07/nuspec.xsd">
<metadata>
<id>FennecRacing.Overlays</id>
<title>Fennec Overlays</title>
<version>{version}</version>
<channel>win</channel>
<mainExe>fennec-overlays.exe</mainExe>
<os>win</os>
<rid>win-x64</rid>
<machineArchitecture>x64</machineArchitecture>
</metadata>
</package>"#
        );
        let app = [
            ("Fennec Overlays_ExecutionStub.exe", "the launcher"),
            ("LICENSE", "the licence"),
            ("Squirrel.exe", "the updater"),
            ("fennec-cli.exe", "the CLI"),
            ("fennec-overlays.exe", version),
        ];
        let app = app.map(|(name, contents)| (name.to_owned(), contents.into()));
        Self {
            version: version.to_owned(),
            manifest,
            app: app.into(),
            installer: b"the installer".to_vec(),
        }
    }

    /// Has the app update from `feed`, believing `root`.
    pub fn update_from(&mut self, feed: &str, root: &str) {
        let source = serde_json::json!({ "feed": feed, "root": root });
        self.app
            .insert("update-feed.json".into(), source.to_string().into());
    }

    pub fn package_name(&self) -> String {
        super::package(&self.version)
    }

    pub fn package(&self) -> Vec<u8> {
        let mut files: Files = self
            .app
            .iter()
            .map(|(name, contents)| (format!("lib/app/{name}"), contents.clone()))
            .collect();
        files.insert("[Content_Types].xml".into(), b"<Types/>".to_vec());
        files.insert("FennecRacing.Overlays.nuspec".into(), self.manifest());
        files.insert("lib/app/sq.version".into(), self.manifest());
        zip(&files)
    }

    /// What is in the portable ZIP.
    pub fn portable(&self) -> Files {
        let mut files: Files = self
            .app
            .iter()
            .map(|(name, contents)| {
                let name = match name.as_str() {
                    "Squirrel.exe" => "Update.exe".to_owned(),
                    "Fennec Overlays_ExecutionStub.exe" => "Fennec Overlays.exe".to_owned(),
                    name => format!("current/{name}"),
                };
                (name, contents.clone())
            })
            .collect();
        files.insert(".portable".into(), Vec::new());
        files.insert("current/sq.version".into(), self.manifest());
        files
    }

    /// The package's digest.
    pub fn digest(&self) -> String {
        sha256(&self.package())
    }

    /// Writes the release into a folder of its own.
    pub fn write(&self, folder: &Path) {
        self.write_with(folder, &self.portable(), &self.package());
    }

    /// Writes the release with another ZIP, or another package in its installer.
    pub fn write_with(&self, folder: &Path, portable: &Files, installed: &[u8]) {
        fs::create_dir_all(folder).unwrap();
        fs::write(folder.join(self.package_name()), self.package()).unwrap();
        fs::write(folder.join(PORTABLE), zip(portable)).unwrap();
        let installer = [&self.installer, installed].concat();
        fs::write(folder.join(INSTALLER), installer).unwrap();
        let sums: String = [INSTALLER, PORTABLE, &self.package_name()]
            .map(|name| {
                let digest = sha256(&fs::read(folder.join(name)).unwrap());
                format!("{digest}  {name}\n")
            })
            .concat();
        let checked = format!("{}  {SUMS}\n", sha256(sums.as_bytes()));
        fs::write(folder.join(SUMS), sums).unwrap();
        // As if `packaging/check-update.mjs` had passed on them.
        fs::write(folder.join(CHECKED), checked).unwrap();
    }

    fn manifest(&self) -> Vec<u8> {
        self.manifest.clone().into_bytes()
    }
}

pub fn sha256(bytes: &[u8]) -> String {
    let digest = digest(&SHA256, bytes);
    digest.as_ref().iter().map(|b| format!("{b:02x}")).collect()
}

fn zip(files: &Files) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, contents) in files {
        let options = SimpleFileOptions::default();
        zip.start_file(name.as_str(), options).unwrap();
        zip.write_all(contents).unwrap();
    }
    zip.finish().unwrap().into_inner()
}
