# Installing exactly the approved update on Windows

Proof for [#46](https://github.com/jwh3times/fennec-racing/issues/46), run 2026-12-26 on Windows 11
Pro 26300 with `vpk` and `Update.exe` 1.2.161 and `tough` 0.24.1.

**Question.** Can Velopack's separate updater be made to install exactly the package the maintainer
approved, after the app exits, and nothing else?

## Short answer

Yes, if the app checks the package and then keeps it locked until the updater has finished. The
updater checks nothing itself. `crates/update` does this. Since
[#48](https://github.com/jwh3times/fennec-racing/issues/48) the app uses it, as
[the architecture](../ARCHITECTURE.md#updates) describes.

**A release isn't promoted unless `node packaging/check-update.mjs` passes** on its files:
`fennec-promote` asks for the record it leaves. Run it too when `crates/update`, the app's start-up,
the packaging or the pinned `vpk` version changes. CI doesn't run it.

## Observed results

`check-update.mjs` packs the same build twice as 0.2.0, with one file that differs: one package to
approve and one to swap in. The rows that install used the real `Update.exe`. In the others it was
there and ready, and the check confirms that it never ran.

| Case | Copy | Result |
|---|---|---|
| Control: the updater alone, given a package nobody approved | portable | **installed** |
| Approved, staged, handed over while another program keeps trying to replace it | portable | 0.2.0 installed, every file identical to the package's; every swap refused until the updater ended (46 to 131 a run) |
| Staged, then its bytes changed | portable | refused, nothing changed |
| Staged, then its approval withdrawn | portable | nothing to install, nothing changed |
| Staged, then the approval expired | portable | refused, nothing changed |
| App started with an approved package staged, and a copy in Velopack's own `packages` folder | portable | 0.1.0 started, nothing changed |
| Approved, staged, handed over with a restart | installed by `Setup.exe` | 0.2.0 installed, identical; shortcuts kept; Windows lists 0.2.0; the new version started; it uninstalled cleanly |

### The app updating itself

Added for #48 and run 2026-12-27 on the same PC. The packed app did the work itself, reading a feed
served over HTTP on that PC. The control and the cases with a swapped, withdrawn or expired package
ran again with the same results. The app's own restart replaced the last row above.

| Case | Copy | Result |
|---|---|---|
| Nothing approved | portable | checked, kept running |
| A higher version approved | portable | downloaded, not installed, kept running |
| Started again with the feed out of reach | portable | 0.1.0 kept running, the download kept |
| The download changed, half of another left over, and the feed's own file changed | portable | refused, all of it deleted, 0.1.0 kept running |
| Started into a session (a synthetic tape), with an approved package waiting | portable | widget drawn, no request made to the feed, nothing installed |
| Started twice | installed by `Setup.exe` | downloaded, then installed as it started; 0.2.0 started by itself, identical to the package; shortcuts and Windows' entry kept |
| 0.2.0 started with the feed out of reach | installed by `Setup.exe` | ran; it uninstalled cleanly |

The session case ran after the failures, so it also shows widgets being drawn after them.

`cargo test -p fennec-update` covers the rest without the real updater:

- **Not an update:** other products, channels, systems and architectures; delta packages; versions
  that aren't higher.
- **Not believed:** wrong signatures, expired or replayed metadata and an unreachable feed.
- **Not staged:** a download that differs from the approval in content or length, or was cut short.
- **Stopped at once:** a check or a download, when a session starts or the app quits.
- **Tried once:** a version the updater was handed and didn't install, until the driver asks again.
- **After the app exits:** the staged file can't be written, deleted, replaced or moved, nor its
  folder renamed.

Not tried: the real feed over HTTPS, a power cut during installation, antivirus software holding the
package, a live iRacing session and Windows versions other than the one above.

## What the updater does

Read from [Velopack 1.2.161's source](https://github.com/velopack/velopack/tree/1.2.161), and
consistent with the runs above.

- `Update.exe apply` checks no signature, digest or version. It opens the package by path,
  after the app exits, and unpacks it through that one handle.
- If it can't write to the install folder, it starts itself again as administrator and opens the
  package a second time. The first one waits up to 10 minutes, holding the lock. An install for one user
  doesn't need this.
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
3. Create the `Update.exe` process suspended, with the app's process ID and the package's path. Copy
   the handle into it, and only then let it run. If either step fails, end it.
4. The app exits. The updater's copy of the handle keeps the file unchanged until the updater ends.

This protects against a damaged, replaced or withdrawn package. It can't protect against a program
already running as the driver, which could change the installed app directly.

`tough` forgets the newest metadata it has seen, on every refresh, once the timestamp or snapshot key
has changed since the root it starts from. That would let a withdrawn approval come back.
`crates/update` starts from the newest root it has kept instead of always from the shipped one. The
gaps left for #49 are listed below.

## For later tickets

- **Promotion ([#47](https://github.com/jwh3times/fennec-racing/issues/47)):** sign the
  `fennec_update::Release` fields with each package, and check that they match the package's own
  manifest. The client believes the signed fields and doesn't read the manifest.
- **The app's updates ([#48](https://github.com/jwh3times/fennec-racing/issues/48)):**
  done. An update still doesn't replace `Update.exe`, so a fix to the updater needs a new install, or
  a step of its own.
- **Recovery ([#49](https://github.com/jwh3times/fennec-racing/issues/49)):**
  - **Interrupted refresh:** `tough` rewrites its files in place. If the PC stops during that, the
    newest root or timestamp seen can be lost, and an older approval that hasn't expired would be
    believed again. Short expiry limits this.
  - **Lost or stolen root key:** the kept root wins while its version is higher than the shipped
    one's. A reinstall only recovers if the new root's version is higher than any the old key signed,
    or if it clears the trust folder.
  - **Clock:** a PC whose clock was once far ahead refuses updates until that time passes, because
    `tough` remembers the latest time it saw.
