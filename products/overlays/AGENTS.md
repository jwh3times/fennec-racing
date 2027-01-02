# Fennec Overlays

Read the [suite rules](../../AGENTS.md) first. They own agent configuration,
guard settings, issue routing and releases. Run the native commands below
from `products/overlays/` on Windows. The [import record](IMPORT.md) explains
which identifiers and historical decisions belong to the pinned snapshot.

## What this is

Fennec Overlays: sim-racing overlays built from scratch for performance, with a Rust core and native
Direct2D widgets, configured in an in-overlay edit mode. Fennec Overlays 1.0 is for iRacing, with
more sims to follow. "reo" is the former codename: it stays only where the
[compatibility names](IMPORT.md#compatibility-names) say so. Licensed AGPL-3.0-only. Don't add
dependencies with incompatible licenses (MIT, Apache-2.0, BSD, MPL-2.0 and LGPL are fine, and fonts
under the SIL Open Font License 1.1, shipped with their `OFL.txt`).

Run `cargo` from `products/overlays/`: `.cargo/config.toml` there links the C runtime into the
programs, and `packaging/pack.mjs` refuses a build without it.

Read [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) before structural changes. It records the
stack decision, the performance budget, the crate roles, the measured numbers and the route to 1.0.

[`GLOSSARY.md`](GLOSSARY.md) holds the domain language: sims, tapes, the widgets and the
configuration terms. Use its terms, and not the words it lists to avoid.

## Commands

```bash
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo fmt --all --check
cargo build --release --locked -p fennec-cli        # the developer CLI, target/release/fennec-cli.exe
cargo build --release --locked -p fennec-overlays   # the overlay app, target/release/fennec-overlays.exe

# Validate the core against a recorded race (no sim needed). A tape is a
# .fennec-tape, a legacy .reo-tape or an irDashies .irdt; the format is detected
# from the file.
target/release/fennec-cli check tapes/ai-race-10min.irdt
target/release/fennec-cli watch --tape tapes/ai-race-10min.irdt --speed 10
target/release/fennec-cli vars  --tape <tape>      # every variable with its current value
target/release/fennec-cli session --raw --tape <tape>
target/release/fennec-cli record --tape tapes/ai-race-10min.irdt   # convert to a .fennec-tape in tapes/

# Draw the overlay from a tape over the desktop (--tape and --speed are hidden
# developer flags). Ctrl+C or the tray icon's Quit stops it. Only one
# instance runs at a time: a second start prints "already running" and exits. It logs to
# the terminal and to %LOCALAPPDATA%\Fennec Racing\Overlays\logs\fennec-overlays.log
target/release/fennec-overlays --tape tapes/ai-race-10min.irdt --speed 4

# Live (iRacing running)
target/release/fennec-cli watch
target/release/fennec-cli record            # record to tapes/; Ctrl+C or the sim exiting stops it
target/release/fennec-overlays              # waits for iRacing and draws over it; Ctrl+C or Quit stops it

# Set FENNEC_BRAND_KIT to the approved ZIP's absolute path before building and keep it set
# for packing and rehearsals. Build everything, then pack the installer and portable ZIP in
# target/packaging/release/
cargo build --workspace --release --locked
node packaging/pack.mjs
# Install, uninstall and reinstall them on this PC, then clean up. Not in CI. It won't start where
# Fennec Overlays is installed.
node packaging/check-installer.mjs
# Update portable copies and a real install with Velopack's updater, then clean up. Same conditions,
# and iRacing closed. It draws a widget on the desktop now and then. fennec-promote needs a pass.
# Run it after changing crates/update, the app's start-up or updates.rs, packaging/ or the vpk
# version.
node packaging/check-update.mjs
# Rehearse promoting them with throwaway keys. Not in CI. It installs nothing. Run it after changing
# apps/fennec-promote, packaging/ or the vpk version.
node packaging/check-promotion.mjs
# Rehearse withdrawing a bad version and recovering from it, with throwaway keys and a real install,
# then clean up. Same conditions as check-update.mjs. Run it after changing crates/update,
# apps/fennec-promote, newer.rs, packaging/ or the vpk version.
node packaging/check-recovery.mjs
```

`rust-toolchain.toml` pins the compiler (Rust 1.100, the same as `rust-version` in `Cargo.toml`);
rustup installs it on the first `cargo` run.

Run `node scripts/check-cargo-version.mjs` to verify that the workspace version in
`Cargo.toml` matches `VERSION`. Run the checker's tests with
`node --test scripts/check-cargo-version.test.mjs`. Use the
[suite checks](../../docs/agents/open-pr.md) from the monorepo root.

## Layout

- `crates/model`: the sim-agnostic model. The only contract between sim adapters and everything
  downstream. Adapters must not leak sim-specific types past it.
- `crates/irsdk`: iRacing shared-memory reader.
- `crates/iracing`: iRacing adapter onto the model.
- `crates/tape`: the tape format (`.fennec-tape`), the recorder and the player, and the read-only
  readers for the legacy `.reo-tape` and irDashies' `.irdt`. The CLI holds no format code.
- `crates/service`: the telemetry service: one snapshot per sim tick, its derived state (Relative's
  for now), and the lock-free hand-off to widgets. Depends only on `crates/model`. Its public
  `testing` module holds a scripted `TelemetrySource` and model-value builders, for the service's
  and the widgets' tests.
- `crates/ui`: the drawing layer: the style table (`Style`, carrying the theme), the `Widget`
  trait, and a Direct2D and DirectWrite `Canvas`, with an `Offscreen` target on WARP for tests.
  Knows nothing of windows, monitors or sims.
- `crates/widgets`: the widgets, one module each (Relative so far): each builds a view from the
  service's `Snapshot` and draws it with `crates/ui`. Never depends on a sim crate or on
  `crates/overlay`.
- `crates/overlay`: the overlay runtime: placement (`place::place`, a pure function from the
  layout and the connected monitors to surfaces and widget rectangles), click-through windows and
  DirectComposition surfaces on the monitors that have a widget, rebuilt on a display change and
  on `Running::reload`, and the render thread, woken by the service and paced by each swap chain,
  which loads the settings (`Settings`: the widgets and the theme) and counts the frames each
  surface presents and shows (`frames`). Depends on `crates/ui`, never on a sim.
- `crates/update`: trusted updates: downloads the package approved in signed (TUF) metadata, checks
  it again and hands it, locked, to Velopack's `Update.exe`, which checks nothing itself. Full
  packages only. The caller chooses the staging folder: never use Velopack's `packages`. The app's
  `updates.rs` decides when it runs. Its public `testing` module and `update-rehearsal` program are for tests
  and the `packaging/` rehearsals.
- `apps/fennec-overlays`: the end-user app (`fennec-overlays`): wires the adapter (or a tape, for
  development), the service, the overlay runtime and the widgets together, and reads the driver's
  layout and theme files from `%APPDATA%\Fennec Racing\Overlays\`, again whenever one is saved. On
  its first run `import.rs` copies them from Race Engineer Overlays' folder, and at each start
  `newer.rs` sets aside those from a newer version. `updates.rs` checks for
  updates, downloads them and installs them at the next start, and does nothing while `sim.rs` says
  a sim is connected or may be. A windowless tray app,
  one instance at a time; it logs everything written to stderr, with a counters line about once a
  minute, to `%LOCALAPPDATA%\Fennec Racing\Overlays\logs\`.
- `apps/fennec-cli`: developer CLI (`fennec-cli`).
- `apps/fennec-promote`: the maintainer's release promotion (`fennec-promote`), never shipped: signs
  the approval of one tested package and keeps the update feed
  ([promoting](docs/promoting-a-release.md),
  [recovering](docs/recovering-from-a-bad-release.md)). Never run it with real keys, and never write a
  private key inside a checkout. Its tests make their own.
- `data/`: the data files Fennec Overlays ships, embedded in `fennec-overlays`: the default layout
  (`layout.toml`), the default theme (`theme.toml`) and the updates' settings (`updates.toml`), each
  copied to the driver's settings folder on first run, unless the driver's own was copied from Race
  Engineer Overlays. From the launch on, also the feed's `root.json`, which `pack.mjs` puts beside
  the app. Without it a build never updates itself.
- `packaging/`: `pack.mjs`, which makes the Velopack installer and the portable ZIP with the `vpk`
  version pinned in `dotnet-tools.json`, `check-installer.mjs`, which tries them out,
  `check-update.mjs`, which checks that only an approved package is ever installed,
  `check-promotion.mjs`, which checks that they can be promoted, and `check-recovery.mjs`, which
  recovers from a bad one. The package ID,
  `FennecRacing.Overlays`, is permanent.
- `docs/`: architecture, the maintainer's promotion and recovery procedures, how a driver checks a download,
  numbered decisions and dated research.
- `assets/brand/favicon.ico`: development fallback without the kit. The app's build script
  and Velopack use `packaging/icon.mjs` for the verified lime tile.
- `tapes/`: ignored local recordings for manual validation. Use synthetic
  data in tests and never commit recordings.

## Rules for every change

1. **Model units are SI** (m, s, L, rad, m/s). Pedals and fractions are `0.0..=1.0`. Anything a
   sim doesn't provide is `None`, never a sentinel. Translate sim sentinels (`-1`, `0`, `32767`,
   `604800`) in the adapter.
2. **No allocation per tick on hot paths.** `Telemetry` is reused, and handles (`Var<T>`) are
   resolved once per connection.
3. **Shared memory is written by another process.** Only copy out of it; never hold references
   into it. Validate tick counts after copying.
4. **`unsafe` needs a `// SAFETY:` comment** (enforced by clippy).
5. **Tests use synthetic data:** shared-memory images from `fennec_irsdk::testing::ImageBuilder`,
   and plain model values above the adapter (`fennec_service::testing`'s scripted source). A
   regression test must fail without its fix: check that before trusting it.
6. iRacing strings are Windows-1252, and its session YAML is not always valid YAML (unquoted
   names). Go through `fennec_iracing::session::sanitize`.
7. **Telemetry recordings stay out of git** (`*.fennec-tape`, `*.reo-tape`, `*.irdt`, `*.lmudt`
   are ignored). They carry driver names and customer IDs, the session's IDs and the recorder's
   car setup; tests build synthetic data instead. The compatibility fixtures
   (`crates/tape/tests/fixtures/`, `apps/fennec-overlays/fixtures/`) are synthetic too, and frozen:
   never regenerate or update them.
