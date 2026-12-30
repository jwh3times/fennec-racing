# Fennec Overlays

This [migration snapshot](IMPORT.md) builds independently on Windows.
The installer and tray share the lime Fennec Overlays icon. The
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

The published download is still Race Engineer Overlays, from the
[original repository](https://github.com/jwh3times/RaceEngineerOverlays/releases/latest): its
`reo-app.exe` is the overlay and `reo.exe` the developer CLI. Fennec Overlays has no published
download yet. [Packing it](#packing-the-installer-and-the-zip) makes both of these:

- **The installer**, `FennecRacing.Overlays-win-Setup.exe`. Run it: it needs no administrator rights
  and no account. It installs for you alone, in `%LOCALAPPDATA%\FennecRacing.Overlays\`, adds a
  desktop and a Start menu shortcut, and starts the app.
- **The portable ZIP**, `FennecRacing.Overlays-win-Portable.zip`. Unzip it into a folder of your
  choice, and run `Fennec Overlays.exe` from there.

Look for its icon in the notification area: it is running, and it shows Relative once you're in an
iRacing session.

The alpha isn't signed (signing starts with 1.0), so Windows treats the download with suspicion:

- **SmartScreen** says "Windows protected your PC" the first time you run it. Choose **More
  info**, then **Run anyway**.
- **Smart App Control**, where it is on, blocks Fennec Overlays. Turning it off is your decision.
- **`SHA256SUMS.txt`**, made beside the installer and the ZIP, verifies them. In PowerShell,
  `(Get-FileHash <file>).Hash.ToLower()` prints a file's SHA-256, which must match its line in
  `SHA256SUMS.txt`. Once there are published downloads, you can also
  [check who approved one](docs/verifying-a-download.md).

### Updates

Fennec Overlays looks for a newer version when it starts and every four hours. It downloads one in the
background, and installs it the next time you start the app: the app opens, closes and comes back a
few seconds later as the new version. Only versions Fennec Racing has approved are installed.

- **Never while you race.** It does nothing while iRacing is in a session. If you start Fennec Overlays
  during one, the update waits for another start.
- **When you like.** The icon's menu has **Check for updates**, and **Check automatically**, which turns
  the rest off. An update you asked for still installs at the next start.
- **Offline is fine.** Everything works without a connection. An update waits until it can be checked.
- **If an update fails,** the version you have keeps working. The log says why. The updater's own log is
  `update.log` beside it.

There is no update feed before the launch, so the menu says **This copy can't update itself**. To move
to a newer version, quit the app, then run the new installer or replace the ZIP's folder. That also
works if an update can't be installed, as in a folder you can't write to.

### Going back to an older version

If a new version causes trouble, quit the app and run the older version's installer, or replace the
ZIP's folder with the older one. A version Fennec Racing has withdrawn isn't installed again. If the
one you are leaving hasn't been withdrawn, turn off **Check automatically**, or it comes back.

Settings the older version can't read are kept beside the new ones in
`%APPDATA%\Fennec Racing\Overlays\`, with the version of their format in the name, such as
`layout.version-2.toml`, and a notification says so. The older version starts from its defaults, but
never turns **Check automatically** back on. Once you are on a newer version again, quit the app,
delete or rename `layout.toml`, and give the kept file its old name back.

### Uninstalling

To uninstall, quit the app and remove **Fennec Overlays** in Windows' **Installed apps**, or delete
the ZIP's folder. Your settings and logs stay, as does a downloaded update, and installing again uses
them.

### Coming from Race Engineer Overlays

Race Engineer Overlays can't update itself to Fennec Overlays, so install Fennec Overlays once by
hand. Version numbers start again at 0.1.0. Quit Race Engineer Overlays first: only one of the two
runs at a time.

On its first start Fennec Overlays copies your layout and theme from `%APPDATA%\reo\` to
`%APPDATA%\Fennec Racing\Overlays\`. It never changes the originals, and never replaces a file
that is already in the new folder. If it is interrupted, the next start finishes the copy.

If it can't read one of the old files, it copies the other, uses the default for that one and tries
again at each start. The log says what is wrong. Fix the old file, or put your own in the new
folder. Once nothing is left to copy, it writes `import-complete` in the new folder and doesn't look
again, so if your old files turn up later, copy them to the new folder yourself. You can then delete
the Race Engineer Overlays program. Its old settings folder is yours to keep or delete.

### Running `fennec-overlays`

Start `fennec-overlays.exe` before or after iRacing, and leave it running: it waits for the sim, and
shows its widgets only while you're in a session. It has no window. Its icon in the notification
area has **Open settings folder**, which opens `%APPDATA%\Fennec Racing\Overlays\`, the
[updates](#updates) and **Quit Fennec Overlays**, which stops it. Only one runs at a time: starting it again leaves
the first one running.

Run iRacing in **borderless** or **windowed** mode. Exclusive fullscreen draws over every other
window, overlays included, so Fennec Overlays can't show over it.

`fennec-overlays` logs to `%LOCALAPPDATA%\Fennec Racing\Overlays\logs\fennec-overlays.log`, and
keeps the previous run's log beside it as `fennec-overlays.1.log`. Don't attach either, or the
updater's `update.log`, to a public bug report ([getting help](../../SUPPORT.md)). About once a minute
the log gets a counters line: frames presented and shown on each monitor, the CPU each thread used,
and private memory.

`fennec-overlays` places its widgets from a layout file, `layout.toml` in its settings folder, which
it copies from Race Engineer Overlays or writes from the shipped default on its first run. The file
puts each widget on a monitor (`primary`, or a monitor's device path, which `fennec-overlays` logs
for each monitor it finds), at an anchor with an offset and a scale; its comments describe every
setting. A widget whose monitor isn't connected is left out until the monitor returns.

It draws them in a theme file, `theme.toml` in the same folder, which gets there the same way: the
font, the sizes and spacing, the colours, and Relative's columns. Every setting in it must be
present, and its comments describe each one. A colour is `"#RRGGBB"`, or
`{ rgb = "#RRGGBB", alpha = 0.94 }` to see through it. If the font isn't installed, the widgets are
drawn in Segoe UI.

`fennec-overlays` reads these two files at start, whenever a monitor is added or removed or changes
resolution or scaling, and whenever you save one while it runs: the change shows within about half a
second. A file it can't read, that doesn't parse, or of a version it doesn't know keeps the last
layout or theme it could read (the shipped default, until it has read one), and the log says why.
Both formats will change when edit mode arrives.

`updates.toml`, in the same folder, holds whether it checks for updates by itself. The menu changes it,
and so can you. If the file can't be read, it doesn't check by itself, and the log says why.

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

For a branded local build, use Node 26 and set `FENNEC_BRAND_KIT` to the absolute path of
the [approved ZIP](../../assets/brand/README.md) before running Cargo. Without the variable,
development builds and tests use the snapshot icon. A supplied kit must pass verification.
The tray uses the original pixel cuts at 16 and 20 px. Windows draws its native menu in the
system theme. The icon leaves Relative and your saved theme alone.

```bash
cargo build --release --locked -p fennec-cli         # target/release/fennec-cli.exe
cargo build --release --locked -p fennec-overlays    # target/release/fennec-overlays.exe, the overlay app
cargo test --workspace --locked
```

### Packing the installer and the ZIP

This also needs Node 26 and the .NET SDK, which fetches the pinned version of Velopack's `vpk` tool.
Keep `FENNEC_BRAND_KIT` set for the build, packaging and rehearsals. Packing requires the
verified icon in the executable. Keep these packages local pending redistribution clearance.

```bash
cargo build --workspace --release --locked
node packaging/pack.mjs               # the installer, the ZIP and SHA256SUMS.txt, in target/packaging/release
node packaging/check-installer.mjs    # installs, uninstalls and reinstalls it on this PC, then cleans up
node packaging/check-update.mjs       # updates copies of it and a real install, then cleans up
node packaging/check-promotion.mjs    # promotes it with throwaway keys in a scratch folder
node packaging/check-recovery.mjs     # withdraws a bad version and recovers from it on this PC, then cleans up
```

[Promoting a release](docs/promoting-a-release.md) is how the maintainer offers one to drivers, and
[Recovering from a bad release](docs/recovering-from-a-bad-release.md) is how they take one back.

## Contributing

See [CONTRIBUTING.md](../../CONTRIBUTING.md) and [AGENTS.md](AGENTS.md). Report security issues as in
[SECURITY.md](../../SECURITY.md).

## License

[AGPL-3.0-only](LICENSE).
