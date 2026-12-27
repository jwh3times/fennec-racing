//! How a signed approval describes a package.

use semver::Version;
use serde::{Deserialize, Serialize};
use tough::schema::Target;

/// What a package is. Whoever approves a package signs this with its length
/// and digest, as the target's `custom` fields.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Release {
    /// Velopack's package ID.
    pub package: String,
    pub version: Version,
    /// Velopack's channel.
    pub channel: String,
    pub os: String,
    pub arch: String,
    /// `full`: a whole package. A delta is never installed.
    pub kind: String,
}

impl Release {
    /// The full package of `version`, with the identity every install has.
    pub fn full(version: Version) -> Self {
        Self {
            package: "FennecRacing.Overlays".to_owned(),
            version,
            channel: "win".to_owned(),
            os: "windows".to_owned(),
            arch: "x86_64".to_owned(),
            kind: "full".to_owned(),
        }
    }

    /// The name Velopack gives the package's file. The approval has to use the
    /// same one, so a feed can't choose where a download is written.
    pub fn file_name(&self) -> String {
        format!("{}-{}-{}.nupkg", self.package, self.version, self.kind)
    }

    /// The full package that has this file name, if one does.
    pub(crate) fn from_file_name(name: &str) -> Option<Self> {
        let (_, version) = name.strip_suffix("-full.nupkg")?.split_once('-')?;
        let release = Self::full(version.parse().ok()?);
        (release.file_name() == name).then_some(release)
    }

    /// What `target`'s approval says it is, if it says so in full.
    pub(crate) fn of(target: &Target) -> Option<Self> {
        let fields = target.custom.clone().into_iter().collect();
        serde_json::from_value(serde_json::Value::Object(fields)).ok()
    }
}
