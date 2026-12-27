//! Whether every program in a release carries the publisher's Windows
//! signature, as Windows itself judges it.

use std::fs;
use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, ensure};
use tempfile::TempDir;

use crate::packed::Packed;

/// Prints a line for each file in the folder it runs in: its name, whether
/// Windows believes its signature, whether that has a timestamp, so it outlives
/// the certificate, and who signed it.
const ASK_WINDOWS: &str = r#"
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = New-Object Text.UTF8Encoding $false
foreach ($file in Get-ChildItem -LiteralPath . -File) {
    $signature = Get-AuthenticodeSignature -LiteralPath $file.FullName
    $signer = ''
    if ($signature.SignerCertificate) {
        $signer = $signature.SignerCertificate.GetNameInfo('SimpleName', $false)
    }
    $stamped = $null -ne $signature.TimeStamperCertificate
    "$($file.Name)|$($signature.Status)|$stamped|$signer"
}
"#;

/// Checks that `publisher` signed the installer and every program in the
/// package. The ZIP holds the same programs.
pub fn check(packed: &Packed, publisher: &str) -> Result<()> {
    let mut programs = packed.programs()?;
    let installer = &packed.installer;
    programs.push((installer.name.clone(), installer.bytes.clone()));

    let folder = TempDir::with_prefix("fennec-promote-")?;
    for (index, (name, program)) in programs.iter().enumerate() {
        fs::write(folder.path().join(file_name(index, name)), program)?;
    }
    let answers = ask_windows(folder.path())?;
    for (index, (name, _)) in programs.iter().enumerate() {
        let file = file_name(index, name);
        let mut answer = answers
            .lines()
            .map(|line| line.splitn(4, '|').collect::<Vec<_>>())
            .filter(|answer| answer[0] == file);
        let answer = answer
            .next()
            .with_context(|| format!("Windows didn't say who signed {name}"))?;
        ensure!(
            answer[1..] == ["Valid", "True", publisher],
            "{name} isn't signed by {publisher} with a timestamp: \
             signature {}, timestamp {}, signer \"{}\"",
            answer[1],
            answer[2],
            answer[3]
        );
    }
    Ok(())
}

/// A name for a program that can't be mistaken for another's.
fn file_name(index: usize, name: &str) -> String {
    let extension = name.rsplit('.').next().unwrap_or_default();
    format!("{index}.{extension}")
}

fn ask_windows(folder: &Path) -> Result<String> {
    let windows = std::env::var_os("SystemRoot").context("this needs Windows")?;
    let powershell = Path::new(&windows).join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    let output = Command::new(powershell)
        .args(["-NoProfile", "-NonInteractive", "-Command", ASK_WINDOWS])
        // Under a newer PowerShell this names modules that this one can't load.
        .env_remove("PSModulePath")
        .current_dir(folder)
        .output()
        .context("PowerShell can't be started")?;
    ensure!(
        output.status.success(),
        "Windows couldn't check the signatures: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(String::from_utf8(output.stdout)?)
}
