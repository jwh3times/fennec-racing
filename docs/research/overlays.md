# Overlays from ZIP to installer

The [v0.1.65 installation instructions](https://github.com/jwh3times/RaceEngineerOverlays/blob/v0.1.65/README.md#installing-reo) describe a manual
replacement. ZIP users need a first-install link and instructions to quit the old app.
Test that first launch with a customized ZIP profile, then test an automatic update separately.

## Windows profile

- Keep [the existing folder and create-only-if-missing behavior](https://github.com/jwh3times/RaceEngineerOverlays/blob/v0.1.65/apps/reo-app/src/settings.rs)
  for `%APPDATA%\reo\layout.toml` and `%APPDATA%\reo\theme.toml`, or import both before
  creating defaults. [Layout](https://github.com/jwh3times/RaceEngineerOverlays/blob/v0.1.65/apps/reo-app/src/layout.rs) and [theme](https://github.com/jwh3times/RaceEngineerOverlays/blob/v0.1.65/apps/reo-app/src/theme.rs) both use
  integer `version = 1`. The [reader](https://github.com/jwh3times/RaceEngineerOverlays/blob/v0.1.65/apps/reo-app/src/versioned.rs) rejects other versions.
  Preserve the originals if converting them.
- The [instance mutex](https://github.com/jwh3times/RaceEngineerOverlays/blob/v0.1.65/apps/reo-app/src/instance.rs) is `Local\reo-app`. Keep checking it while
  the ZIP can coexist so two overlays cannot run in the same session.
  [Logs](https://github.com/jwh3times/RaceEngineerOverlays/blob/v0.1.65/apps/reo-app/src/logs.rs) live separately under `%LOCALAPPDATA%\reo\logs\`.
  Update support instructions if that path changes.

## Versions and downloads

- [Release builds](https://github.com/jwh3times/RaceEngineerOverlays/blob/v0.1.65/docs/agents/releases.md) stamp `reo-app.exe` and `reo.exe`
  from the tag. [Version calculation](https://github.com/jwh3times/RaceEngineerOverlays/blob/v0.1.65/scripts/next-version.mjs) takes the line and
  build floor from `VERSION` and increments the highest matching three-part tag.
  Under [ADR 0001](../adr/0001-one-monorepo-for-both-products.md), both products restart
  at v0.1.0 with independent tags, `overlays/vX.Y.Z` and `insights/vX.Y.Z`.
  The legacy ZIP has no updater. Ship the first installer and update feed only from
  fennec-racing so no installed updater has to accept a lower version. Increase versions
  independently for each product after the reset.
- [fennecracing.com](https://github.com/jwh3times/RaceEngineerOverlays/blob/v0.1.65/site/public/main.js) queries the old repository's latest release.
  The [picker](https://github.com/jwh3times/RaceEngineerOverlays/blob/v0.1.65/site/public/release.js) requires `v<major>.<minor>.<build>` and exact
  tag-specific URLs for a positive-size [Windows x64 ZIP](https://github.com/jwh3times/RaceEngineerOverlays/releases/download/v0.1.65/race-engineer-overlays-v0.1.65-windows-x64.zip)
  and [SHA256SUMS.txt](https://github.com/jwh3times/RaceEngineerOverlays/releases/download/v0.1.65/SHA256SUMS.txt).
  A renamed repository, prefixed tag or installer alone fails that check. Switch the API,
  picker, [fallback links](https://github.com/jwh3times/RaceEngineerOverlays/blob/v0.1.65/site/public/index.html) and README together.
  Keep [historical downloads](https://github.com/jwh3times/RaceEngineerOverlays/releases/tag/v0.1.65) accessible.

## Planned updater

The [release plan](https://github.com/jwh3times/RaceEngineerOverlays/blob/v0.1.65/docs/ARCHITECTURE.md) retains both executable names.
Choose the Velopack package ID before distributing the first installer. It becomes fixed
on the single alpha-through-1.0 channel. Verify that only promoted builds reach users,
checks respect opt-out and live sessions, and updates apply on restart. The plan calls
for Setup.exe, portable ZIP and update packages, with signing starting at 1.0.
The [published ZIP release](https://github.com/jwh3times/RaceEngineerOverlays/releases/tag/v0.1.65) provides no installer upgrade evidence.
