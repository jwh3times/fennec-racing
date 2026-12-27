//! What goes beside a promoted release's downloads: a signed description of
//! them, and how to check it before the first install. The update feed can't
//! help there, because only an installed copy trusts it.

use std::fs;
use std::path::Path;

use anyhow::Result;
use serde::Serialize;

use crate::keys::{IDENTITY, NAMESPACE, SecretKey};
use crate::packed::{Artifact, Packed, SUMS};

const REPOSITORY: &str = env!("CARGO_PKG_REPOSITORY");
const DESCRIPTION: &str = "release.json";
const SIGNATURE: &str = "release.json.sig";
const INSTRUCTIONS: &str = "INSTALL.md";

/// Everything the website compares before it offers a download.
#[derive(Serialize)]
struct Description<'a> {
    repository: &'a str,
    product: &'a str,
    package: &'a str,
    tag: String,
    version: String,
    channel: &'a str,
    os: &'a str,
    arch: &'a str,
    /// Whose Windows signature the programs carry, if they are signed.
    publisher: Option<&'a str>,
    promoted: String,
    files: [Download<'a>; 3],
}

#[derive(Serialize)]
struct Download<'a> {
    kind: &'a str,
    name: &'a str,
    url: String,
    size: usize,
    sha256: String,
}

impl<'a> Download<'a> {
    fn of(kind: &'a str, artifact: &'a Artifact, tag: &str) -> Self {
        let name = &artifact.name;
        Self {
            kind,
            name,
            url: format!("{REPOSITORY}/releases/download/{tag}/{name}"),
            size: artifact.bytes.len(),
            sha256: artifact.sha256(),
        }
    }
}

/// Writes the signed description and the instructions into the release's folder.
pub fn write(
    folder: &Path,
    packed: &Packed,
    publisher: Option<&str>,
    key: &SecretKey,
) -> Result<()> {
    let release = &packed.release;
    let version = release.version.to_string();
    let tag = format!("overlays/v{version}");
    let description = Description {
        repository: REPOSITORY,
        product: "overlays",
        package: &release.package,
        version: version.clone(),
        channel: &release.channel,
        os: &release.os,
        arch: &release.arch,
        publisher,
        promoted: jiff::Timestamp::now().to_string(),
        files: [
            Download::of("installer", &packed.installer, &tag),
            Download::of("portable", &packed.portable, &tag),
            Download::of("package", &packed.package, &tag),
        ],
        tag,
    };
    let mut description = serde_json::to_vec_pretty(&description)?;
    description.push(b'\n');
    fs::write(folder.join(SIGNATURE), key.sign_file(&description))?;
    fs::write(folder.join(DESCRIPTION), description)?;
    fs::write(folder.join(INSTRUCTIONS), instructions(packed, publisher))?;
    Ok(())
}

/// What the release's notes say about installing it.
fn instructions(packed: &Packed, publisher: Option<&str>) -> String {
    let version = &packed.release.version;
    let installer = &packed.installer.name;
    let portable = &packed.portable.name;
    let windows = match publisher {
        Some(publisher) => format!(
            "Fennec Overlays {version} is signed for Windows by **{publisher}**. If Windows names \
             another\npublisher, or none, don't run it.\n"
        ),
        None => format!(
            "Fennec Overlays {version} isn't signed for Windows, which starts with 1.0. Windows \
             treats the\ndownload with suspicion:\n\n\
             - **SmartScreen** says \"Windows protected your PC\". Check the download as below, \
             then choose\n  **More info**, then **Run anyway**.\n\
             - **Smart App Control**, where it is on, blocks Fennec Overlays. Turning it off is \
             your decision.\n"
        ),
    };
    format!(
        "## Installing\n\n\
         Run `{installer}`, or unzip `{portable}` and run\n`Fennec Overlays.exe`. Neither needs \
         administrator rights or an account.\n\n\
         {windows}\n\
         ## Checking the download\n\n\
         `{SUMS}` shows that a download is whole. To check that Fennec Racing approved it too:\n\n\
         1. Get `release-key.txt` from somewhere other than this release:\n   \
         [where to find it]({REPOSITORY}/blob/main/products/overlays/docs/verifying-a-download.md).\n\
         2. Put it in one folder with `{DESCRIPTION}`, `{SIGNATURE}` and your download, and run this\n   \
         there in PowerShell. It has to say `Good \"{NAMESPACE}\" signature`.\n\n\
         \x20  ```powershell\n\
         \x20  cmd /c \"ssh-keygen -Y verify -f release-key.txt -I {IDENTITY} -n {NAMESPACE} \
         -s {SIGNATURE} < {DESCRIPTION}\"\n\
         \x20  ```\n\n\
         3. Run `Get-FileHash <file>` for your download. Its hash has to be the `sha256` that\n   \
         `{DESCRIPTION}` gives for that file, and the `version` there has to be {version}. Capitals \
         don't matter.\n"
    )
}
