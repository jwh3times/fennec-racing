//! What a driver can check before the first install, when nothing on the PC
//! trusts Fennec Racing yet.

mod common;

use std::fs;
use std::process::{Command, Output};

use common::Desk;
use common::release::{INSTALLER, PORTABLE, Release, sha256};

/// A desk that has promoted 0.2.0.
fn promoted() -> (Desk, Release) {
    let desk = Desk::with_feed();
    let release = Release::new("0.2.0");
    release.write(&desk.path("release"));
    desk.succeed(&desk.promote("0.2.0", &[("--approve", &desk.approval())]));
    (desk, release)
}

/// The command the instructions give for checking the signature.
fn command(instructions: &str) -> &str {
    let mut commands = instructions
        .lines()
        .filter(|line| line.contains("ssh-keygen"));
    let command = commands.next().expect("no command to check the signature");
    assert_eq!(commands.next(), None);
    command
}

/// Checks a promoted release the way its instructions say to, in PowerShell.
fn verify(desk: &Desk) -> Output {
    let release = desk.path("release");
    let instructions = fs::read_to_string(release.join("INSTALL.md")).unwrap();
    fs::copy(
        desk.path("release-key.txt"),
        release.join("release-key.txt"),
    )
    .unwrap();
    Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command"])
        .arg(format!("{}; exit $LASTEXITCODE", command(&instructions)))
        .current_dir(release)
        .output()
        .unwrap()
}

#[test]
fn a_driver_can_check_who_approved_a_download() {
    let (desk, _) = promoted();

    let output = verify(&desk);

    let said = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{output:?}");
    assert!(
        said.contains("Good \"fennec-overlays-release\" signature"),
        "{said}"
    );
}

#[test]
fn a_changed_or_forged_description_is_noticed() {
    let (desk, _) = promoted();
    let file = desk.path("release").join("release.json");
    let signed = fs::read_to_string(&file).unwrap();
    fs::write(&file, signed.replace("0.2.0", "0.2.1")).unwrap();
    assert!(!verify(&desk).status.success(), "it was changed");

    fs::write(&file, signed).unwrap();
    assert!(verify(&desk).status.success());
    let impostor = Desk::with_feed();
    fs::copy(
        impostor.path("release-key.txt"),
        desk.path("release-key.txt"),
    )
    .unwrap();
    assert!(!verify(&desk).status.success(), "another key signed it");
}

/// The website offers a download only if all of this is what it expects.
#[test]
fn the_description_says_exactly_what_each_download_is() {
    let (desk, release) = promoted();
    let folder = desk.path("release");

    let described = fs::read(folder.join("release.json")).unwrap();
    let mut described: serde_json::Value = serde_json::from_slice(&described).unwrap();

    let promoted = described["promoted"].take();
    promoted
        .as_str()
        .unwrap()
        .parse::<jiff::Timestamp>()
        .unwrap();
    let file = |kind: &str, name: &str| {
        let bytes = fs::read(folder.join(name)).unwrap();
        serde_json::json!({
            "kind": kind,
            "name": name,
            "url": format!(
                "https://github.com/jwh3times/fennec-racing/releases/download/overlays/v0.2.0/{name}"
            ),
            "size": bytes.len(),
            "sha256": sha256(&bytes),
        })
    };
    assert_eq!(
        described,
        serde_json::json!({
            "repository": "https://github.com/jwh3times/fennec-racing",
            "product": "overlays",
            "package": "FennecRacing.Overlays",
            "tag": "overlays/v0.2.0",
            "version": "0.2.0",
            "channel": "win",
            "os": "windows",
            "arch": "x86_64",
            "publisher": null,
            "promoted": null,
            "files": [
                file("installer", INSTALLER),
                file("portable", PORTABLE),
                file("package", &release.package_name()),
            ],
        })
    );
}

/// The three things ADR 0003 has every release before 1.0 say.
#[test]
fn an_unsigned_release_warns_about_it() {
    let (desk, _) = promoted();

    let instructions = fs::read_to_string(desk.path("release").join("INSTALL.md")).unwrap();

    for said in [
        "Fennec Overlays 0.2.0 isn't signed for Windows",
        "**More info**, then **Run anyway**",
        "**Smart App Control**, where it is on, blocks",
        "SHA256SUMS.txt",
    ] {
        assert!(instructions.contains(said), "{said}: {instructions}");
    }
}

/// Running it again finishes a promotion that stopped before these were
/// written, but only the promotion key can.
#[test]
fn promoting_again_describes_the_downloads_again() {
    let (desk, _) = promoted();
    let digest = desk.approval();
    let file = desk.path("release").join("release.json");
    fs::remove_file(&file).unwrap();

    let args = [("--approve", digest.as_str()), ("--key", "online.key")];
    desk.refuse(&desk.promote("0.2.0", &args));
    assert!(!file.exists());

    desk.succeed(&desk.promote("0.2.0", &args[..1]));
    assert!(verify(&desk).status.success());
}
