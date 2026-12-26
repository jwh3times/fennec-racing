# Installing exactly the approved update on Windows

Proof for [#46](https://github.com/jwh3times/fennec-racing/issues/46), run 2026-12-26 on Windows 11
Pro 26300 with `vpk` and `Update.exe` 1.2.161 and `tough` 0.24.1.

**Question.** Can Velopack's separate updater be made to install exactly the package the maintainer
approved, after the app exits, and nothing else?

## Short answer

Yes, if the app checks the package and then keeps it locked until the updater has finished. The
updater checks nothing itself. `crates/update` does this, and the shipped app doesn't use it yet.

**Automatic installation stays off unless `node packaging/check-update.mjs` passes** on the build
being released. Run it again when `crates/update`, the app's start-up, the packaging or the pinned
`vpk` version changes. CI doesn't run it.

## Observed results

`check-update.mjs` packs the same build twice as 0.2.0, with one file that differs: one package to
approve and one to swap in. Every row used the real `Update.exe`.

| Case | Copy | Result |
|---|---|---|
| Control: the updater alone, given a package nobody approved | portable | **installed** |
| Approved, staged, handed over while another program keeps trying to replace it | portable | 0.2.0 installed, every file identical to the package's; every swap refused until the updater ended (46 to 74 a run) |
| Staged, then its bytes changed | portable | refused, nothing changed |
| Staged, then its approval withdrawn | portable | nothing to install, nothing changed |
| Staged, then the approval expired | portable | refused, nothing changed |
| App started with an approved package staged, and a copy in Velopack's own `packages` folder | portable | 0.1.0 started, nothing changed |
| Approved, staged, handed over with a restart | installed by `Setup.exe` | 0.2.0 installed, identical; shortcuts kept; Windows lists 0.2.0; the new version started; it uninstalled cleanly |

`cargo test -p fennec-update` covers the rest without the real updater:

- **Not an update:** other products, channels, systems and architectures; delta packages; versions
  that aren't higher.
- **Not believed:** wrong signatures, expired or replayed metadata and an unreachable feed.
- **Not staged:** a download that differs from the approval in content or length.
- **After the app exits:** the staged file can't be written, deleted, replaced or moved, nor its
  folder renamed.

Not tried: a feed over HTTP, a power cut during installation, antivirus software holding the package,
and Windows versions other than the one above.

## What the updater does

Read from [Velopack 1.2.161's source](https://github.com/velopack/velopack/tree/1.2.161), and
consistent with the runs above.

- `Update.exe apply` checks no signature, digest or version. It opens the package once, by path,
  after the app exits.
- It waits **60 seconds** for the app, then carries on and stops every process running from the
  install folder.
- Without a package path it can parse, it installs the newest package in the install's `packages`
  folder. Packages are therefore staged elsewhere.
- The `velopack` crate installs a waiting package as the app starts, by default, and accepts deltas.
  `crates/update` doesn't use the crate: it starts `Update.exe` itself.

## How the hand-off works

1. Fetch the approval again. Stop if it can't be confirmed, or no longer names the staged package.
2. Open the staged package, sharing it for reading only, and check its length and SHA-256 through
   that handle.
3. Start `Update.exe` with the app's process ID and the package's path, and copy the handle into its
   process. If the copy fails, stop the updater, which is still waiting.
4. The app exits. The updater's copy of the handle keeps the file unchanged until the updater ends.

This protects against a damaged, replaced or withdrawn package. It can't protect against a program
already running as the driver, which could change the installed app directly.

`tough` forgets the newest metadata it has seen, on every refresh, once a signing key has changed
since the root it starts from. That would let a withdrawn approval come back. `crates/update` starts
from the newest root it has kept instead of always from the shipped one.

## For later tickets

- **Promotion ([#47](https://github.com/jwh3times/fennec-racing/issues/47)):** sign the
  `fennec_update::Release` fields with each package, and check that they match the package's own
  manifest. The client believes the signed fields and doesn't read the manifest.
- **The app's updates ([#48](https://github.com/jwh3times/fennec-racing/issues/48)):**
  - Exit promptly after the hand-off, because of the 60 seconds.
  - `crates/update` reads only `file:` feeds until `tough`'s `http` feature is on.
  - A failed clean-up of the staging folder fails that check, and the next one tries again.
  - An update doesn't replace `Update.exe`, so a fix to the updater needs a new install, or a step
    of its own.
- **Recovery ([#49](https://github.com/jwh3times/fennec-racing/issues/49)):** a PC whose clock was once
  far ahead refuses updates until that time passes, because `tough` remembers the latest time it saw.
