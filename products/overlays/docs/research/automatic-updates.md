# Fennec Overlays updating itself

Proof for [#48](https://github.com/jwh3times/fennec-racing/issues/48), run 2026-12-27 on Windows 11
Pro 26300 with `vpk` and `Update.exe` 1.2.161 and `tough` 0.24.1. It follows
[the proof for #46](trusted-update-install.md), whose hand-off it uses.
[The architecture](../ARCHITECTURE.md#updates) says how the updates work.

**Question.** Does the packed app update itself to the approved version, and keep running when an
update can't be had or can't be believed?

## Observed results

`node packaging/check-update.mjs` let the packed app do the work, reading a feed served over HTTP on
the same PC and signed with throwaway keys. 0.2.0 was the same build packed again.

| Case | Copy | Result |
|---|---|---|
| Nothing approved | portable | checked, kept running |
| A higher version approved | portable | downloaded, not installed, kept running |
| The feed hung up half-way through the download | portable | nothing kept, then a widget drawn in a session |
| Started again with the feed out of reach | portable | not installed, the download kept, then a widget drawn in a session |
| The download changed, and the feed's own file too | portable | refused and deleted, then a widget drawn in a session |
| Started into a session, with an approved package waiting | portable | widget drawn, no request made to the feed, nothing installed |
| Started twice | installed by `Setup.exe` | downloaded, then installed as it started; 0.2.0 started by itself, identical to the package; shortcuts and Windows' entry kept |
| 0.2.0 started with the feed out of reach | installed by `Setup.exe` | ran; it uninstalled cleanly |

The sessions were a synthetic tape, which started once the same run of the app had logged the failure.
"Drawn" is what the app presented, by its own counters, not what a monitor showed. The cases from #46
with a swapped, changed, withdrawn or expired package ran again with the same results, with up to 131
swaps refused in a run. The app's own restart replaced that record's last case.

`cargo test -p fennec-update` and `cargo test -p fennec-overlays` cover the rest with a stand-in for
the updater: when checks are due, a session starting at any moment, a download cut short, a version
that didn't install, a folder that can't be written to, and what the driver is told.

Not tried: the real feed over HTTPS, a live iRacing session, a power cut during installation,
antivirus software holding the package, and Windows versions other than the one above.

## For later tickets

- An update doesn't replace `Update.exe`, so a fix to the updater needs a new install, or a step of
  its own.
- The gaps the first proof lists for [#49](https://github.com/jwh3times/fennec-racing/issues/49)
  remain.
