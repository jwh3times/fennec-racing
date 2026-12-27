# Verifying a download

How to check a Fennec Overlays installer or ZIP before you run it. There are no automatic updates yet,
so check each version you download.

**There is nothing to verify yet.** No release has been promoted, and the release key hasn't been
made. When it has, this page will show its fingerprint.

## What each check tells you

| Check | What it shows |
| --- | --- |
| `SHA256SUMS.txt` | The download is whole. Whoever can replace the download can replace this too |
| `release.json` and its signature | Fennec Racing approved this exact file, as this version |
| Windows' own signature | Who published it. Only from 1.0: every 0.x release is unsigned, so Windows warns about it |

## Get the release key

The signature only helps if the key comes from somewhere other than the download. Get
`release-key.txt` from one of these, and compare it with the other:

- this folder of the repository, `products/overlays/docs/release-key.txt`;
- the download page on fennecracing.com.

`ssh-keygen -l -f release-key.txt` prints its fingerprint. If the two places differ, don't install,
and [report it](../../../SECURITY.md).

## Check the download

1. From the release, download `release.json` and `release.json.sig` as well. Put them in one folder
   with `release-key.txt` and the installer or ZIP.
2. Open PowerShell in that folder and run:

   ```powershell
   cmd /c "ssh-keygen -Y verify -f release-key.txt -I fennec-racing -n fennec-overlays-release -s release.json.sig < release.json"
   ```

   It has to say `Good "fennec-overlays-release" signature for fennec-racing`. If it says anything
   else, don't install. `ssh-keygen` is part of Windows' **OpenSSH Client**. If it is missing, add
   that in Windows' **Optional features**.
3. Run `Get-FileHash <file>` on the installer or ZIP. In `release.json`, find the entry with that
   file's `name`: its `sha256` has to be the same. Capitals don't matter.
4. Check that `version` in `release.json` is the version you meant to install. An old release still
   has a good signature.
