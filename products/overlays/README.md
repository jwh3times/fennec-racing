# Fennec Overlays

This [migration snapshot](IMPORT.md) builds independently on Windows.
It keeps the original tray icon and, until the installer moves them, the
original settings and log folders ([compatibility names](IMPORT.md#compatibility-names)). The
[original repository](https://github.com/jwh3times/RaceEngineerOverlays)
still publishes releases. See the [glossary](GLOSSARY.md) and
[release history](CHANGELOG.md).

Fast, native sim-racing overlays: a Rust telemetry core, and widgets drawn with Direct2D into one
transparent overlay per monitor and arranged in an in-overlay edit mode. Fennec Overlays 1.0 is for
iRacing; Le Mans Ultimate, ACC and AMS2 follow after it, behind the same model.

The goal is overlays that cost the sim nothing you'd notice on a triple-1440p rig, with no
garbage-collection stutter. Fennec Overlays holds a firm performance budget on frame time, CPU and
memory, checked on the rig before every promoted release. See
[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) for the budget, the stack decision, the measurements so
far and the route to 1.0.

## Status

Early. The telemetry core is done: it reads iRacing's shared memory (about 1.2 µs per tick) and maps
it onto a sim-agnostic model. The stack is chosen after a live spike on the rig: native Direct2D,
one surface per monitor. The model calls the person racing the driver, and a car not on the lap has
no lap position (`None`), not iRacing's `-1` sentinel. Fennec Overlays records and replays its own
tapes (`fennec-cli record`). The telemetry service publishes one snapshot per sim tick, with the
derived state Relative needs, and `fennec-cli check` runs it over a whole tape. The overlay app,
`fennec-overlays`, draws the first widget, Relative, over iRacing: a dark timing slab of the nearest
cars ahead and behind, each with its class colour, licence, iRating and time, the driver's row
marked in lime, cars lapping or lapped in their own colours and cars in the pits faded. Where each
widget sits and how it looks come from a layout file and a theme file, and a change saved to either
shows while `fennec-overlays` runs.

## Installing Fennec Overlays

Fennec Overlays is an alpha. It needs Windows 10 22H2 or Windows 11.

The published download is still Race Engineer Overlays, built from the original repository, so its
programs have their old names: `reo-app.exe` is the overlay, which logs to `reo-app.log` and
`reo-app.1.log`, and `reo.exe` is the developer CLI.
[Building from source](#building-from-source) here makes `fennec-overlays.exe` and
`fennec-cli.exe`.

1. Download `race-engineer-overlays-v<version>-windows-x64.zip` from the
   [latest release](https://github.com/jwh3times/RaceEngineerOverlays/releases/latest).
2. Unzip it into a folder of your choice, and run `reo-app.exe` from there.
3. Look for its icon in the notification area: it is running, and it shows Relative once you're in
   an iRacing session.

The alpha isn't signed (signing starts with 1.0), so Windows treats the download with suspicion:

- **SmartScreen** says "Windows protected your PC" the first time you run it. Choose **More
  info**, then **Run anyway**.
- **Smart App Control**, where it is on, blocks Fennec Overlays. Turning it off is your decision.
- **`SHA256SUMS.txt`**, published beside the zip in the release, verifies the download. In
  PowerShell, `(Get-FileHash <zip>).Hash.ToLower()` prints the zip's SHA-256, which must match the
  zip's line in `SHA256SUMS.txt`.

Every merge to the original repository's `main` publishes a release. Its zip holds `reo-app.exe` and
`reo.exe`, with `README.md`, `LICENSE`, `SECURITY.md` and the release notes as `RELEASE-NOTES.md`.
There are no automatic updates yet: to move to a newer release, quit the app and replace its folder
with the new zip's. Your layout and theme stay in `%APPDATA%\reo\`. An installer with updates
replaces the zip later in the alpha.

### Running `fennec-overlays`

Start `fennec-overlays.exe` before or after iRacing, and leave it running: it waits for the sim, and
shows its widgets only while you're in a session. It has no window. Its icon in the notification
area has **Open settings folder**, which opens `%APPDATA%\reo\`, and **Quit**, which stops it. Only
one runs at a time: starting it again leaves the first one running.

Run iRacing in **borderless** or **windowed** mode. Exclusive fullscreen draws over every other
window, overlays included, so Fennec Overlays can't show over it.

`fennec-overlays` logs to `%LOCALAPPDATA%\reo\logs\fennec-overlays.log`, and keeps the previous
run's log beside it as `fennec-overlays.1.log`. Don't attach either to a public bug report
([getting help](../../SUPPORT.md)). About once a minute the log gets a counters line: frames
presented and shown on each monitor, the CPU each thread used, and private memory.

`fennec-overlays` places its widgets from a layout file, `%APPDATA%\reo\layout.toml`, which it
writes from the shipped default on its first run. The file puts each widget on a monitor (`primary`,
or a monitor's device path, which `fennec-overlays` logs for each monitor it finds), at an anchor
with an offset and a scale; its comments describe every setting. A widget whose monitor isn't
connected is left out until the monitor returns.

It draws them in a theme file, `%APPDATA%\reo\theme.toml`, also written from the shipped default on
its first run: the font, the sizes and spacing, the colours, and Relative's columns. Every setting
in it must be present, and its comments describe each one. A colour is `"#RRGGBB"`, or
`{ rgb = "#RRGGBB", alpha = 0.94 }` to see through it. If the font isn't installed, the widgets
are drawn in Segoe UI.

`fennec-overlays` reads both files at start, whenever a monitor is added or removed or changes
resolution or scaling, and whenever you save one while it runs: the change shows within about half a
second. A file it can't read, that doesn't parse, or of a version it doesn't know keeps the last
layout or theme it could read (the shipped default, until it has read one), and the log says why.
Both formats will change when edit mode arrives.

## The developer CLI, `fennec-cli`

A developer tool for recording and inspecting telemetry, live from iRacing or from a tape. A
tape is a `.fennec-tape`, a `.reo-tape` from an earlier build or an irDashies `.irdt`; the CLI tells
them apart from the file. It only ever reads the last two, and never changes them.

```bash
fennec-cli watch                     # a running summary line, live from iRacing
fennec-cli watch --tape <tape> --speed 10
fennec-cli vars --tape <tape>        # every SDK variable with its current value
fennec-cli session --raw --tape <tape>
fennec-cli check <tape>              # replay a whole tape through the adapter and the telemetry service, and report timings and sanity statistics
fennec-cli record                    # record a live iRacing run to tapes/, until Ctrl+C or the sim exits
fennec-cli record --tape <tape>      # convert a tape to a .fennec-tape, or re-write one cut off mid-recording
```

`fennec-cli record` names a tape `tapes/<yyyy-mm-dd-hhmm>-<track>-<session type>.fennec-tape`, or
takes `--out <path>`, and never overwrites a file.

### Tapes and privacy

A tape holds iRacing's raw data: other drivers' names and iRacing customer IDs, your own customer
ID, the session's IDs (enough to look the race up on iRacing) and your car setup. Nothing is
removed. Keep your tapes to yourself: don't post them or attach them to issues. `fennec-cli record`
says this every time it runs.

## Building from source

Run these commands from `products/overlays/` on Windows,
with the Rust toolchain from [rustup](https://rustup.rs/). `rust-toolchain.toml` pins Rust
1.100, which rustup installs on the first build.

```bash
cargo build --release --locked -p fennec-cli         # target/release/fennec-cli.exe
cargo build --release --locked -p fennec-overlays    # target/release/fennec-overlays.exe, the overlay app
cargo test --workspace --locked
```

## Contributing

See [CONTRIBUTING.md](../../CONTRIBUTING.md) and [AGENTS.md](AGENTS.md). Report security issues as in
[SECURITY.md](../../SECURITY.md).

## License

[AGPL-3.0-only](LICENSE).
