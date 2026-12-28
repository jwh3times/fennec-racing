### Added

- You can go back to an older version without losing settings. If a newer version saved a file the older
  one can't read, the older one keeps it under another name, such as `layout.version-2.toml`, and
  starts from its default. A notification says so, once no session is running. Automatic update checks
  never turn on because you went back.
- `fennec-promote change-root` replaces the root of the update feed or any of its keys, and installed
  copies follow. `make-root --replaces` starts a new root when the old root key is lost.
- `docs/recovering-from-a-bad-release.md` says what the maintainer does about an unsafe release, or a
  stolen or lost key. `packaging/check-recovery.mjs` rehearses it.

### Changed

- When an update package isn't the one that was approved, the log gives the SHA-256 of both.
- `fennec-promote` approves a new release only if it ships the feed's newest root. The last good release
  can still be approved again after a key was replaced.

### Fixed

- Losing power while the app saves what it knows about updates can no longer make it accept an update
  that was withdrawn.
- A PC clock that was set far ahead no longer blocks updates after it is put right.
- A version you asked for with **Check for updates**, and then left for an older one, no longer installs
  itself again while automatic checks are off.
