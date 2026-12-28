# Recovering from a bad Fennec Overlays update

Proof for [#49](https://github.com/jwh3times/fennec-racing/issues/49), run 2026-12-27 on Windows 11
Pro 26300 with `vpk`, `Setup.exe` and `Update.exe` 1.2.161 and `tough` 0.24.1. It follows
[the proof for #48](automatic-updates.md) and settles the recovery cases that
[the proof for #46](trusted-update-install.md) left open.
[Recovering from a bad release](../recovering-from-a-bad-release.md) is the procedure.

**Question.** Can the maintainer stop an unsafe update and replace any key, and can a driver go back
without losing settings?

## Observed results

`node packaging/check-recovery.mjs` followed the procedure with `fennec-promote` and throwaway keys.
The packed app read the feed over HTTP on the same PC. 0.1.0 was the good version, 0.2.0 the bad one
and 0.3.0 the fix, all the same build packed again. One copy was installed by `Setup.exe` and one was
the portable ZIP.

| Step | Installed copy | Portable copy |
|---|---|---|
| 0.2.0 promoted | updated itself to it | downloaded it |
| `timestamp.json` taken off the feed | not tried | started, installed nothing, kept the download |
| 0.2.0 withdrawn | stayed on 0.2.0 and ran | deleted the download, stayed on 0.1.0 |
| Root, promotion and online keys replaced | followed | followed |
| 0.1.0 promoted again | its `release.json` verified with the new key and not the old one | |
| The 0.1.0 installer run over 0.2.0, with a version 2 layout saved | 0.1.0 installed, the layout kept as `layout.version-2.toml`, the theme untouched, a widget drawn | |
| 0.3.0 promoted | updated itself to it, the kept layout still there | updated itself to it |
| Root key replaced as lost | read the feed with the new root | read the same feed with the old root |

The version 2 layout was written by the script, because no build saves one yet. The widget was drawn
from a synthetic tape. Velopack's `Setup.exe --silent` installs an older version over a newer one
without asking, and Windows' entry then shows the older version. Run without `--silent` it wasn't
tried.

`cargo test -p fennec-update` and `cargo test -p fennec-promote` cover the rest with signed test feeds:

- **An interrupted save.** `tough` rewrites its files in place. It now works on a copy, and what it
  leaves is saved as one file, renamed into place. A half-written file beside it changes nothing.
- **A clock that was far ahead.** `tough` remembers the latest time it has seen even when it then
  finds everything expired, and would refuse the feed until that time came. That time is now
  forgotten unless the feed was believed.
- **A stolen root key.** A copy that had followed five roots of the thief's believed a reinstalled app
  that shipped a first root with another key.
- **Stolen promotion and online keys,** with version numbers run up to a million. Once the keys were
  replaced, copies took the maintainer's low numbers again.
- **A replaced promotion key** stops working. The new one signs what the old one approved only once the
  maintainer names it by its digest, after `renew` lists it.
- **A thief who can also change the server.** Going on from the server's copy would have listed the
  thief's version. Going on from the maintainer's own copy, installed copies returned to 0.2.0.
- **A thief's root left on the server** stopped a new install from reading the feed until it was
  deleted.
- **Two versions of the app on one PC** that ship different root keys share the saved file. Each kept
  its own memory of the feed, and neither took a withdrawn approval back.

Not tried: the real feed over HTTPS and any cache in front of it, real keys on offline drives, a power
cut on a real PC, a live iRacing session, and Windows versions other than the one above.

## For later tickets

- The website's download pointer has to be able to go back to an earlier `release.json`
  ([#59](https://github.com/jwh3times/fennec-racing/issues/59)).
- The job that republishes the feed needs a way to be stopped quickly, because it would end a
  suspension ([#117](https://github.com/jwh3times/fennec-racing/issues/117)).
