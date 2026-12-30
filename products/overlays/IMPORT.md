# Fennec Overlays import

This Windows rehearsal uses
[Race Engineer Overlays at 06064bed](https://github.com/jwh3times/RaceEngineerOverlays/tree/06064bedccbedc40a918f610757ae1ae7fb2d84f).
The original repository still owns normal development, downloads and release history. The embedded
snapshot icon remains for development without the [approved kit](../../assets/brand/README.md).
Branded builds and the installer share the verified Overlays tile. The version line remains
as built at the pin. The crates and executables have
[new names](#names-changed-since-the-pin). No Insights checkout, account, recording or running sim
is required.

## Reproduce the selection

Follow the [snapshot procedure](../../docs/import-snapshots.md) with the
[Overlays pin](../../scripts/import-pins.json). Verify two raw inventories before
selecting files. Both had 564 entries and the same SHA-256 digest
`f3e58faf9c9a1dd9a7ea44e0f983bb61b3d6dbd09021cd676d704b6a9be9d0a7`.

For the second pass, walk the raw manifest's files in their original order.
Keep `assets/brand/favicon.ico` (embedded by the tray and its test),
`scripts/check-cargo-version.mjs` and `scripts/check-cargo-version.test.mjs`.
Keep `.gitattributes` so the staged product has the source checkout rules.
For each remaining match below append a private exclusion rule in the order
`path`, `sha256`, `reason`, `exclude`. Use the source path and digest, the exact
reason below and `true`. Keep every unmatched file in place without transforms.

| Source paths relative to the pin | Reason |
| --- | --- |
| `.agents/`, `.claude/`, `.github/`, `docs/agents/`, `.nvmrc`, `CLAUDE.md`, `SECURITY.md`, `CONTRIBUTING.md`, `skills-lock.json` | `suite` |
| Remaining `assets/` and all of `site/` | `legacy site or unused artwork` |
| Remaining `scripts/` | `shared script or retired site and campaign tooling` |

The root owns policy, shared tools and agent configuration. Source workflows
stay in the original repository. The legacy site and its fonts and notices
stay together there. The product retains its own [license](LICENSE).

Repeat create and check with that private plan. Both selected inventories
retained 112 files and recorded 452 exclusions with manifest SHA-256
`12149f57fc84982ab6681763021de222257afa2c4b279ba6d96dc8321194fa09`.
From the verified scratch tree, `git write-tree --prefix=products/overlays/`
must match the initial import's product tree
`0fab321507112de650862070fa06d789ca8049eb`. Compare the paths, modes and
blob IDs from `git ls-files --stage products/overlays` at both roots before
adapting. Keep reports and the scratch index outside the monorepo.

## Adaptations

From the suite root, compare with the selected tree using
`git diff -M 40e8890f81e1ba1947c9ca5eda738f3138c4b7d1 HEAD -- products/overlays`.
The initial import changed only documentation after selection. Later changes are listed here.

- For the CI rehearsal, the thread priority test in
  [threads.rs](apps/fennec-overlays/src/threads.rs) waits for its worker to start before
  sampling. Reconcile this test-only adaptation against
  [Overlays issue #136](https://github.com/jwh3times/RaceEngineerOverlays/issues/136)
  on the next refresh. This adaptation changes no runtime code.

- The [poll allocation tests](crates/iracing/src/parser/poll_allocations.rs) run inside
  the parser's test module so they can control when its worker takes a revision. The
  buffer reuse test now forces a pending revision to be displaced before measuring
  the next poll. Run them with `cargo test --locked -p fennec-iracing --lib poll_allocations`.

- New recordings are `.fennec-tape` files, for
  [suite issue #34](https://github.com/jwh3times/fennec-racing/issues/34). `.reo-tape` files stay
  readable and are never written to. In a tape with an index, a block whose kind is damaged is now
  an error instead of being skipped or ending playback. Synthetic
  [tape](crates/tape/tests/fixtures/reo-tape-v1.bin),
  [layout](apps/fennec-overlays/fixtures/layout-v1.toml) and
  [theme](apps/fennec-overlays/fixtures/theme-v1.toml) fixtures hold the version 1 formats as they
  were at the pin. Regenerate none of them on a refresh. `.gitignore` also ignores `*.fennec-tape`,
  and `.gitattributes` marks `*.bin` as binary.

- The crates, the executables and what they name have Fennec names, for
  [suite issue #35](https://github.com/jwh3times/fennec-racing/issues/35). See
  [the names below](#names-changed-since-the-pin). The app and the CLI also gained tests that
  start the built programs.

- Settings and logs have Fennec folders, and the app copies a driver's old layout and theme on its
  first run, for [suite issue #45](https://github.com/jwh3times/fennec-racing/issues/45). `packaging/`
  makes a Velopack installer and a portable ZIP, and needs the .NET SDK. `.cargo/config.toml` links
  the C runtime into the programs, so they need nothing else installed.

- `crates/update` and [check-update.mjs](packaging/check-update.mjs) are new, for
  [suite issue #46](https://github.com/jwh3times/fennec-racing/issues/46): they
  [prove](docs/research/trusted-update-install.md) that only an approved update package can be
  installed. For [suite issue #48](https://github.com/jwh3times/fennec-racing/issues/48) the app
  [updates itself](docs/ARCHITECTURE.md#updates) with it. For
  [suite issue #49](https://github.com/jwh3times/fennec-racing/issues/49) it saves what it has seen of
  the feed in one step, and the app sets settings files from a newer version aside.

- `apps/fennec-promote` and [check-promotion.mjs](packaging/check-promotion.mjs) are new, for
  [suite issue #47](https://github.com/jwh3times/fennec-racing/issues/47): the maintainer's
  [release promotion](docs/promoting-a-release.md). It doesn't ship. For
  [suite issue #49](https://github.com/jwh3times/fennec-racing/issues/49) it also
  [recovers from a bad release](docs/recovering-from-a-bad-release.md), as
  [check-recovery.mjs](packaging/check-recovery.mjs) rehearses.

- [README](README.md) and [agent guidance](AGENTS.md) point to suite policy,
  describe the rehearsal and omit the legacy site and duplicate agent setup.
- [Changelog](CHANGELOG.md) nests all 66 original versions under “Before Fennec Racing”.
  The [fragment guide](changelog.d/README.md) labels the old workflow as historical.
- This record documents selection and verification. Paths in the original decisions and
  research describe the source repository at the time. The
  [architecture](docs/ARCHITECTURE.md) uses the names here. The [suite release settings](../../docs/agents/releases.md)
  govern this rehearsal.

## Names changed since the pin

Apply these to the source's files on a refresh. The folders under `crates/` keep their
names.

| At the pin | Here |
| --- | --- |
| `apps/reo-app`, package and executable `reo-app` | `apps/fennec-overlays`, `fennec-overlays` |
| `apps/reo-cli`, package `reo-cli`, executable `reo` | `apps/fennec-cli`, `fennec-cli` |
| Packages `reo-iracing`, `-irsdk`, `-model`, `-overlay`, `-service`, `-tape`, `-ui`, `-widgets` | The same with `fennec-` |
| The app's main thread and log line prefix, `reo-app` | `fennec-overlays` |
| Every other thread, window class and log line prefix, starting `reo-` | The same with `fennec-` |
| Log files `reo-app.log` and `reo-app.1.log` | `fennec-overlays.log` and `fennec-overlays.1.log` |
| Settings folder `%APPDATA%\reo\` | `%APPDATA%\Fennec Racing\Overlays\` |
| Log folder `%LOCALAPPDATA%\reo\logs\` | `%LOCALAPPDATA%\Fennec Racing\Overlays\logs\` |
| "reo" in the tray tooltip, window titles, messages and shipped file comments | "Fennec Overlays", or "this build" |
| The `repository` in `Cargo.toml` | This repository |

The product reads no environment variables of its own, so there were none to rename.

## Compatibility names

These old names are deliberate, and permanent.

| Name | Where | Why it stays |
| --- | --- | --- |
| `%APPDATA%\reo\` | [settings.rs](apps/fennec-overlays/src/settings.rs), the app's tests and `packaging/` | Where Race Engineer Overlays kept a driver's layout and theme. The first run copies them from there and never writes to it. |
| `Local\reo-app` | [instance.rs](apps/fennec-overlays/src/instance.rs) and the app's tests | The instance lock the old app holds. This app claims it before its own, `Local\FennecRacing.Overlays`, so the two never run at once. |
| `reo-app.exe` | [this-pc.mjs](packaging/this-pc.mjs) | The old app's program. The installer, update and recovery checks won't start while it runs. |
| `.reo-tape`, `REO-TAPE`, `REOINDEX`, `Format::LegacyReo` | [the tape crate](crates/tape/src/format.rs), its tests and the ignore rules | Identify recordings made before Fennec Racing, which stay readable. |
| [reo-tape-v1.bin](crates/tape/tests/fixtures/reo-tape-v1.bin), and "reo" inside the version 1 [layout](apps/fennec-overlays/fixtures/layout-v1.toml) and [theme](apps/fennec-overlays/fixtures/theme-v1.toml) | Test fixtures | Frozen copies of what the old app wrote. |

The rest is history and keeps the names of its time: the changelog and its
[fragment guide](changelog.d/README.md), the decisions in `docs/adr/`, the research in
`docs/research/`, links to the original repository and its issues, the former names in the
[glossary](GLOSSARY.md), the published download's file names in the [README](README.md) and the
[architecture](docs/ARCHITECTURE.md), and the "Race Engineer Overlays identity 1.0" that the default
theme's colours come from.

## Verify on Windows

Use Rust 1.100 and Node 26. From this folder run `node scripts/check-cargo-version.mjs`,
`node --test scripts/check-cargo-version.test.mjs`, `cargo build --workspace --release --locked`
and `cargo test --workspace --locked`. Capture the `--version` of
`fennec-overlays.exe` and `fennec-cli.exe` through a pipe and compare with `VERSION`.

To check the installer, the portable ZIP and updating, run `node packaging/pack.mjs`, then
`node packaging/check-installer.mjs`, `node packaging/check-update.mjs` and
`node packaging/check-recovery.mjs`. All three install and remove Fennec Overlays for the current user. `node packaging/check-promotion.mjs` rehearses promoting
them, and installs nothing. All but `check-installer.mjs` need the .NET SDK.

For the historical replay, run `fennec-cli check <tape>` on a recording made before the rename,
and on its copy from `fennec-cli record --tape <tape> --out <new>`. Everything but the timings and
the file name must match. The tests do the same with the synthetic legacy tape. Recordings hold
personal data: keep them and their reports out of Git.

From the suite root run the following with a separate fresh `CARGO_TARGET_DIR`
for the delegated build. Check that `products/insights/` is absent when verifying
independence on this import.

```sh
node scripts/product.mjs build overlays
node scripts/product.mjs test overlays
node scripts/product.mjs validate overlays
node scripts/check-docs.mjs
```
