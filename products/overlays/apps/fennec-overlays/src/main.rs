//! Fennec Overlays, the end-user app: the iRacing adapter (or a tape, for
//! development), the telemetry service, the overlay runtime and the widgets,
//! wired together.
//!
//! The driver starts it and leaves it running, before or after iRacing. It
//! has no window and no console: it shows an icon in the notification area,
//! whose menu opens the settings folder, checks for updates and quits, and only
//! one runs at a time.
//! It logs to `%LOCALAPPDATA%\Fennec Racing\Overlays\logs\`, with a counters
//! line about once a minute. Widgets are placed from the driver's layout file
//! and drawn in their theme file (`layout.toml` and `theme.toml` in
//! `%APPDATA%\Fennec Racing\Overlays\`), each copied on first run from Race
//! Engineer Overlays' settings or else the shipped default, and read again
//! within a second of being saved. Started from a terminal, it writes its log
//! there too and Ctrl+C stops it. An installed copy updates itself, never during
//! a session.

// No console window: fennec-overlays is a tray app. Tests keep the console.
#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]

#[cfg_attr(not(windows), allow(dead_code))]
mod layout;
#[cfg_attr(not(windows), allow(dead_code))]
mod os;
#[cfg_attr(not(windows), allow(dead_code))]
mod theme;
mod versioned;

#[cfg(windows)]
mod changes;
#[cfg(windows)]
mod counters;
#[cfg(windows)]
mod ico;
#[cfg(windows)]
mod import;
#[cfg(windows)]
mod instance;
#[cfg(windows)]
mod logs;
#[cfg(windows)]
mod newer;
#[cfg(windows)]
mod settings;
#[cfg(windows)]
mod sim;
#[cfg(windows)]
mod tape;
#[cfg(windows)]
mod threads;
#[cfg(windows)]
mod tray;
#[cfg(windows)]
mod updates;

#[cfg(windows)]
fn main() -> std::process::ExitCode {
    app::main()
}

#[cfg(not(windows))]
fn main() {
    eprintln!("fennec-overlays draws overlays with Direct2D and runs only on Windows");
    std::process::exit(1);
}

#[cfg(windows)]
mod app {
    use std::path::PathBuf;
    use std::process::ExitCode;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::{Duration, Instant};

    use anyhow::{Context, Result, anyhow};
    use clap::Parser;
    use fennec_iracing::IRacingSource;
    use fennec_model::TelemetrySource;
    use fennec_overlay::place::Place;
    use fennec_overlay::{BoxedWidget, Settings, Source, Wake};
    use fennec_service::{ConnectionState, Reader, Service, Snapshot};
    use fennec_widgets::Relative;
    use windows::Win32::Storage::FileSystem::{
        CreateFileW, FILE_FLAGS_AND_ATTRIBUTES, FILE_GENERIC_READ, FILE_GENERIC_WRITE,
        FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
    };
    use windows::Win32::System::Console::{
        ATTACH_PARENT_PROCESS, AttachConsole, GetStdHandle, STD_ERROR_HANDLE, STD_OUTPUT_HANDLE,
        SetConsoleCtrlHandler, SetStdHandle,
    };
    use windows::Win32::UI::HiDpi::{
        DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
    };
    use windows::core::{BOOL, w};

    use crate::changes::Changes;
    use crate::counters::{self, Cpu};
    use crate::instance::{self, Instance};
    use crate::layout::{Kind, Layout};
    use crate::logs::{self, Logger};
    use crate::settings::{self, Files};
    use crate::sim::{Sim, Watched};
    use crate::tape::TapeSource;
    use crate::tray::{Request, Tray};
    use crate::updates::{Event, Updates};
    use crate::{os, threads, updates};

    /// How often the main thread checks whether to stop.
    const CHECK: Duration = Duration::from_millis(250);

    /// How often the log gets a counters line.
    const COUNTERS: Duration = Duration::from_secs(60);

    /// Set by Ctrl+C in the terminal fennec-overlays was started from.
    static STOP: AtomicBool = AtomicBool::new(false);

    /// What Velopack starts the app with, followed by a version, as it installs,
    /// updates and uninstalls it. It waits for the app to finish, and there is
    /// nothing to do: it makes and removes the shortcuts itself. The `velopack`
    /// crate answers these too, but by default it also installs whatever package
    /// it finds as the app starts, unchecked. `updates` does that part instead.
    const VELOPACK_HOOKS: [&str; 4] = [
        "--veloapp-install",
        "--veloapp-updated",
        "--veloapp-obsolete",
        "--veloapp-uninstall",
    ];

    #[derive(Parser)]
    #[command(
        name = "fennec-overlays",
        version,
        about = "Fennec Overlays waits for iRacing and draws over it.",
        after_help = "Right-click Fennec Overlays in the notification area and choose Open settings folder to edit layout.toml or theme.toml."
    )]
    struct Args {
        /// Play a tape (a `.fennec-tape`, a `.reo-tape` or an irDashies `.irdt`) instead of
        /// the live sim. For development.
        #[arg(long, hide = true)]
        tape: Option<PathBuf>,
        /// How fast to play the tape: 2 is twice real time.
        #[arg(long, default_value_t = 1.0, hide = true, requires = "tape")]
        speed: f64,
        /// How many seconds to wait, with no sim there, before the tape plays.
        #[arg(long, default_value_t = 0, hide = true, requires = "tape")]
        tape_after: u16,
        /// How many seconds apart the counters lines are, while a tape plays.
        #[arg(long, default_value_t = 60, hide = true, requires = "tape",
              value_parser = clap::value_parser!(u16).range(1..))]
        counters: u16,
    }

    /// The service's snapshots, as the overlay reads them.
    struct Snapshots(Reader);

    impl Source for Snapshots {
        type Data = Snapshot;

        fn read(&mut self) -> (&Snapshot, bool) {
            let latest = self.0.read();
            (latest.snapshot, latest.is_new)
        }

        /// Nothing is drawn while the sim isn't connected with a session.
        fn shows(snapshot: &Snapshot) -> bool {
            matches!(snapshot.connection, ConnectionState::Live(_))
        }
    }

    pub fn main() -> ExitCode {
        let first = std::env::args_os().nth(1).unwrap_or_default();
        if VELOPACK_HOOKS.iter().any(|hook| first == *hook) {
            return ExitCode::SUCCESS;
        }
        attach_console();
        let args = match Args::try_parse() {
            Ok(args) => args,
            Err(e) => {
                let _ = e.print();
                return if e.use_stderr() {
                    ExitCode::FAILURE
                } else {
                    ExitCode::SUCCESS
                };
            }
        };
        if !(args.speed > 0.0 && args.speed.is_finite()) {
            eprintln!("Fennec Overlays: --speed must be above 0");
            return ExitCode::FAILURE;
        }

        // A second instance finds the first one's claim and leaves, before it
        // touches the first one's log or settings.
        let _instance = match Instance::claim_all(&instance::NAMES) {
            Ok(Some(claims)) => claims,
            Ok(None) => {
                eprintln!("Fennec Overlays: already running");
                return ExitCode::SUCCESS;
            }
            Err(e) => {
                eprintln!("Fennec Overlays: checking for another instance: {e}");
                return ExitCode::FAILURE;
            }
        };
        let logger = logs::folder()
            .and_then(|folder| Ok(logs::open(&folder)?))
            .and_then(|log| Ok(Logger::start(log)?));
        let logger = match logger {
            Ok(logger) => Some(logger),
            Err(e) => {
                eprintln!("Fennec Overlays: no log file: {e:#}");
                None
            }
        };
        threads::name_this_thread("fennec-overlays");
        eprintln!("Fennec Overlays {}: starting", env!("CARGO_PKG_VERSION"));

        let result = run_app(&args);
        let code = match &result {
            Ok(()) => {
                eprintln!("Fennec Overlays: stopped");
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("Fennec Overlays: {e:#}");
                ExitCode::FAILURE
            }
        };
        if let Some(logger) = logger
            && let Err(e) = logger.stop()
        {
            eprintln!("Fennec Overlays: the log stopped early: {e}");
        }
        code
    }

    /// Checks the Windows version, then runs the overlay until it is quit.
    fn run_app(args: &Args) -> Result<()> {
        let version = os::current();
        os::check(version).map_err(|why| anyhow!(why))?;
        eprintln!("Fennec Overlays: Windows {version}");
        // Sizes are device-independent and each monitor's own scaling
        // applies, so the whole process is per-monitor DPI aware (v2).
        // SAFETY: sets this process's DPI awareness before any window exists.
        unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) }
            .context("making the process per-monitor DPI aware")?;
        threads::lower_priority().context("lowering the process priority")?;
        // SAFETY: registers a handler that only sets a flag; it is never
        // removed, and the flag outlives it.
        let _ = unsafe { SetConsoleCtrlHandler(Some(on_ctrl), true) };

        let files = Files::find();
        match &args.tape {
            Some(path) => {
                let after = Duration::from_secs(args.tape_after.into());
                let tape = TapeSource::open(path, args.speed, after)?;
                run(tape, files, Duration::from_secs(args.counters.into()))
            }
            None => {
                eprintln!("Fennec Overlays: waiting for iRacing");
                run(IRacingSource::live(), files, COUNTERS)
            }
        }
    }

    /// Started from a terminal, fennec-overlays writes there too. A terminal starts a
    /// windowed program with no standard handles, so once attached to its
    /// console, stdout and stderr are pointed at it unless they were already
    /// set, as by a redirection. Started any other way there is no console,
    /// and nothing to do.
    fn attach_console() {
        // SAFETY: attaches to the parent's console, if it has one.
        if unsafe { AttachConsole(ATTACH_PARENT_PROCESS) }.is_err() {
            return;
        }
        // SAFETY: reads this process's stderr handle.
        let stderr = unsafe { GetStdHandle(STD_ERROR_HANDLE) }.unwrap_or_default();
        if !stderr.is_invalid() {
            return;
        }
        // SAFETY: opens the attached console's output, kept open for the
        // process's life as its stdout and stderr.
        unsafe {
            let Ok(console) = CreateFileW(
                w!("CONOUT$"),
                (FILE_GENERIC_READ | FILE_GENERIC_WRITE).0,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                None,
                OPEN_EXISTING,
                FILE_FLAGS_AND_ATTRIBUTES(0),
                None,
            ) else {
                return;
            };
            let _ = SetStdHandle(STD_OUTPUT_HANDLE, console);
            let _ = SetStdHandle(STD_ERROR_HANDLE, console);
        }
    }

    /// Ctrl+C, Ctrl+Break or the terminal closing: stop.
    extern "system" fn on_ctrl(_event: u32) -> BOOL {
        STOP.store(true, Ordering::Relaxed);
        BOOL::from(true)
    }

    fn run<S: TelemetrySource + 'static>(
        source: S,
        files: Files,
        counters: Duration,
    ) -> Result<()> {
        let tray = Tray::new(CHECK, counters)?;

        let wake = Wake::new().context("creating the render thread's wake event")?;
        let sim = Arc::new(Sim::default());
        let (mut service, reader) = Service::new(Watched {
            source,
            sim: sim.clone(),
        });
        let waker = wake.clone();
        service.set_notifier(move || waker.wake());
        let service = service.spawn().context("starting the telemetry service")?;

        let mut changes = Changes::new(files.paths());
        let updates_file = files.updates.clone();
        let mut updates_changes = Changes::new(updates_file.clone());
        let mut automatic = settings::automatic_updates(updates_file.as_deref());
        let mut updates = Updates::new(find_updates(), sim);
        if let Some(notice) = &files.notice {
            updates.tell(notice.clone());
        }
        let overlay = fennec_overlay::spawn(Snapshots(reader), load_settings(files), wake);
        let overlay = match overlay {
            Ok(overlay) => overlay,
            Err(e) => {
                let _ = service.stop();
                return Err(anyhow!(e).context("starting the render thread"));
            }
        };

        let mut cpu = Cpu::default();
        let mut frames = Vec::new();
        let mut threads_now = Vec::new();
        let mut since = Instant::now();
        tray.run(|tick| match tick {
            Request::Check => {
                if changes.poll() {
                    eprintln!(
                        "Fennec Overlays: a settings file changed; loading the settings again"
                    );
                    overlay.reload();
                }
                if updates_changes.poll() {
                    automatic = settings::automatic_updates(updates_file.as_deref());
                }
                match updates.poll(Instant::now(), automatic) {
                    Some(Event::Restart(version)) => {
                        eprintln!("Fennec Overlays: restarting to install version {version}");
                        return false;
                    }
                    Some(Event::Notify(text)) => tray.notify(&text),
                    None => {}
                }
                tray.show_updates(updates.status(), automatic);
                !STOP.load(Ordering::Relaxed) && !overlay.is_finished()
            }
            Request::Counters => {
                overlay.take_frames(&mut frames);
                if let Err(e) = threads::sample(&mut threads_now) {
                    eprintln!("Fennec Overlays: reading the threads' CPU: {e}");
                }
                let used = cpu.interval(&threads_now);
                let line =
                    counters::line(since.elapsed(), &frames, &used, counters::private_bytes());
                since = Instant::now();
                eprintln!("Fennec Overlays: {line}");
                true
            }
            Request::CheckForUpdates => {
                updates.check_now();
                true
            }
            Request::SwitchAutomatic => {
                if let Some(path) = &updates_file {
                    match updates::save(path, !automatic) {
                        Ok(()) => automatic = !automatic,
                        Err(e) => eprintln!("Fennec Overlays: writing {}: {e}", path.display()),
                    }
                }
                true
            }
        });
        drop(tray);
        drop(updates);

        // The overlay first, then the service, which drops the adapter and
        // its session parser: every thread the app started is joined.
        let drawn = overlay.stop();
        let served = service.stop();
        match drawn {
            Ok(Ok(())) => {}
            Ok(Err(e)) => return Err(anyhow!(e).context("the render thread stopped")),
            Err(_) => return Err(anyhow!("the render thread panicked")),
        }
        served.map_err(|_| anyhow!("the telemetry service panicked"))?;
        Ok(())
    }

    /// How this copy updates itself, or `None`, with the reason logged.
    fn find_updates() -> Option<fennec_update::Config> {
        let found = std::env::current_exe()
            .map_err(Into::into)
            .and_then(|exe| updates::find(&exe, &logs::local_folder()?));
        found
            .inspect_err(|e| eprintln!("Fennec Overlays: no updates for this copy: {e:#}"))
            .ok()
    }

    /// What the overlay loads each time it asks (at start, on every display
    /// change and when a settings file changes): the widgets from the layout
    /// file and the theme from the theme file. A file that can't be read or
    /// parsed is logged, and keeps what it gave last, or at start the
    /// shipped default. A file unchanged since it was read keeps what it gave.
    fn load_settings(files: Files) -> impl FnMut() -> Settings<Snapshot> + Send + 'static {
        let mut layout = settings::layout(files.layout);
        let mut theme = settings::theme(files.theme);
        move || Settings {
            widgets: layout.load().map(widgets),
            style: theme.load(),
        }
    }

    /// A widget for each entry in `layout`, with its place.
    fn widgets(layout: Layout) -> Vec<(BoxedWidget<Snapshot>, Place)> {
        layout
            .widgets
            .into_iter()
            .map(|e| {
                let widget: BoxedWidget<Snapshot> = match e.kind {
                    Kind::Relative { each_side } => Box::new(Relative::new(each_side)),
                };
                (widget, e.place)
            })
            .collect()
    }
}
