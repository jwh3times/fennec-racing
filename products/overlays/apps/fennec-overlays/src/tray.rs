//! The notification-area icon, with its menu and its notifications, and the
//! main thread's message loop.

use std::cell::RefCell;
use std::time::Duration;

use anyhow::{Context, Result};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIIF_RESPECT_QUIET_TIME, NIM_ADD,
    NIM_DELETE, NIM_MODIFY, NIM_SETVERSION, NIN_SELECT, NINF_KEY, NOTIFYICON_VERSION_4,
    NOTIFYICONDATAW, NOTIFYICONDATAW_0, Shell_NotifyIconW, ShellExecuteW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIconFromResourceEx, CreatePopupMenu, CreateWindowExW, DefWindowProcW,
    DestroyIcon, DestroyMenu, DestroyWindow, DispatchMessageW, GetMessageW, GetSystemMetrics,
    HICON, KillTimer, LR_DEFAULTCOLOR, MF_CHECKED, MF_GRAYED, MF_SEPARATOR, MF_STRING, MSG,
    PostMessageW, PostQuitMessage, RegisterClassW, RegisterWindowMessageW, SM_CXSMICON,
    SM_MENUDROPALIGNMENT, SW_SHOWNORMAL, SetForegroundWindow, SetTimer, TPM_LEFTALIGN,
    TPM_RIGHTALIGN, TPM_RIGHTBUTTON, TrackPopupMenuEx, TranslateMessage, WINDOW_EX_STYLE, WM_APP,
    WM_COMMAND, WM_CONTEXTMENU, WM_NULL, WM_TIMER, WNDCLASSW, WS_OVERLAPPED,
};
use windows::core::{HSTRING, w};

use crate::updates::Status;
use crate::{ico, settings};

/// The icon: the brand's mark, with a frame for each tray size (the optical
/// cut up to 32 px).
pub(crate) const ICON: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/tray.ico"));

/// The message the icon sends its window.
const CALLBACK: u32 = WM_APP + 1;

/// The message that brings a menu command to the message loop, in `wparam`.
const CHOSEN: u32 = WM_APP + 2;

/// A keyboard selection of the icon: `NIN_KEYSELECT`.
const NIN_KEYSELECT: u32 = NIN_SELECT | NINF_KEY;

/// The menu's commands.
const OPEN_FOLDER: usize = 1;
const QUIT: usize = 2;
const CHECK_FOR_UPDATES: usize = 3;
const AUTOMATIC: usize = 4;

/// The loop's timers, by id.
const CHECK_TIMER: usize = 1;
const COUNTERS_TIMER: usize = 2;

/// What the message loop asks its caller at each timer, and passes on from the
/// menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Request {
    /// Time to check whether to stop.
    Check,
    /// Time for a counters line.
    Counters,
    /// The driver chose **Check for updates**.
    CheckForUpdates,
    /// The driver chose **Check automatically**, which switches it.
    SwitchAutomatic,
}

/// The icon's state, for its window procedure on this thread.
struct State {
    data: NOTIFYICONDATAW,
    /// The message Explorer sends when the taskbar is made again, after it
    /// restarts: the icon must be added again.
    taskbar_created: u32,
    /// What the menu says about updates, and whether checks are automatic.
    updates: (Status, bool),
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

/// The icon, shown for as long as this lives, on the thread that made it.
pub struct Tray {
    window: HWND,
    icon: HICON,
}

impl Tray {
    /// Shows the icon, with timers for a check every `check` and a counters
    /// line every `counters`.
    pub fn new(check: Duration, counters: Duration) -> Result<Tray> {
        let icon = load_icon().context("loading the tray icon")?;
        // SAFETY: registers this module's window class and makes its hidden
        // window on this thread, which owns it until `drop`.
        let window = unsafe {
            let instance = GetModuleHandleW(None)?;
            let class = WNDCLASSW {
                lpfnWndProc: Some(window_proc),
                hInstance: instance.into(),
                lpszClassName: w!("fennec-tray"),
                ..Default::default()
            };
            // Already registered is fine: the window is made either way.
            RegisterClassW(&class);
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("fennec-tray"),
                w!("Fennec Overlays"),
                WS_OVERLAPPED,
                0,
                0,
                0,
                0,
                None,
                None,
                Some(instance.into()),
                None,
            )
        };
        let window = match window {
            Ok(window) => window,
            Err(e) => {
                // SAFETY: frees the icon just made, which nothing else holds.
                let _ = unsafe { DestroyIcon(icon) };
                return Err(anyhow::Error::from(e).context("making the tray icon's window"));
            }
        };
        let mut data = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: window,
            uID: 1,
            uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP | NIF_SHOWTIP,
            uCallbackMessage: CALLBACK,
            hIcon: icon,
            Anonymous: NOTIFYICONDATAW_0 {
                uVersion: NOTIFYICON_VERSION_4,
            },
            ..Default::default()
        };
        copy(&mut data.szTip, "Fennec Overlays");
        // SAFETY: registers a message name; the string is a static literal.
        let taskbar_created = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
        add(&data);
        STATE.with_borrow_mut(|s| {
            *s = Some(State {
                data,
                taskbar_created,
                updates: (Status::Unavailable, false),
            });
        });
        // SAFETY: timers on this thread's own window, killed on drop.
        unsafe {
            SetTimer(Some(window), CHECK_TIMER, millis(check), None);
            SetTimer(Some(window), COUNTERS_TIMER, millis(counters), None);
        }
        Ok(Tray { window, icon })
    }

    /// Has the menu show what the updates are doing, and whether checks are
    /// automatic.
    pub fn show_updates(&self, status: Status, automatic: bool) {
        STATE.with_borrow_mut(|s| {
            if let Some(state) = s {
                state.updates = (status, automatic);
            }
        });
    }

    /// Shows `text` as a notification, unless Windows is keeping them quiet.
    pub fn notify(&self, text: &str) {
        STATE.with_borrow(|s| {
            let Some(state) = s else { return };
            let mut data = state.data;
            data.uFlags = NIF_INFO;
            data.dwInfoFlags = NIIF_RESPECT_QUIET_TIME;
            copy(&mut data.szInfoTitle, "Fennec Overlays");
            copy(&mut data.szInfo, text);
            // SAFETY: passes a filled-in structure that outlives the call.
            if !unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) }.as_bool() {
                eprintln!("Fennec Overlays: a notification couldn't be shown");
            }
        });
    }

    /// Runs the message loop until **Quit** is chosen or `on` returns
    /// `false` at a tick.
    pub fn run(&self, mut on: impl FnMut(Request) -> bool) {
        let mut msg = MSG::default();
        // SAFETY: the standard message loop for this thread's windows.
        unsafe {
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                if msg.message == WM_TIMER && msg.hwnd == self.window {
                    let tick = match msg.wParam.0 {
                        CHECK_TIMER => Request::Check,
                        _ => Request::Counters,
                    };
                    if !on(tick) {
                        return;
                    }
                    continue;
                }
                if msg.message == CHOSEN && msg.hwnd == self.window {
                    let tick = match msg.wParam.0 {
                        CHECK_FOR_UPDATES => Request::CheckForUpdates,
                        _ => Request::SwitchAutomatic,
                    };
                    if !on(tick) {
                        return;
                    }
                    continue;
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        let state = STATE.with_borrow_mut(Option::take);
        // SAFETY: removes the icon and frees the window, its timers and the
        // icon this tray made, once.
        unsafe {
            if let Some(state) = state {
                let _ = Shell_NotifyIconW(NIM_DELETE, &state.data);
            }
            let _ = KillTimer(Some(self.window), CHECK_TIMER);
            let _ = KillTimer(Some(self.window), COUNTERS_TIMER);
            let _ = DestroyWindow(self.window);
            let _ = DestroyIcon(self.icon);
        }
    }
}

/// Puts `text` in `field`, cut to fit, with the NUL that ends it.
fn copy(field: &mut [u16], text: &str) {
    field.fill(0);
    let fits = field.len() - 1;
    for (to, from) in field[..fits].iter_mut().zip(text.encode_utf16()) {
        *to = from;
    }
}

fn millis(d: Duration) -> u32 {
    u32::try_from(d.as_millis()).unwrap_or(u32::MAX)
}

/// The icon at the size the notification area shows.
fn load_icon() -> Result<HICON> {
    // SAFETY: reads a system metric.
    let size = unsafe { GetSystemMetrics(SM_CXSMICON) }.max(16);
    let image = ico::pick(ICON, size as u32).context("the icon file is malformed")?;
    // SAFETY: makes an icon from an image in the embedded file; 0x0003_0000
    // is the icon format version every Windows since 3.0 reads.
    Ok(unsafe { CreateIconFromResourceEx(image, true, 0x0003_0000, size, size, LR_DEFAULTCOLOR) }?)
}

/// Adds the icon to the notification area.
fn add(data: &NOTIFYICONDATAW) {
    // SAFETY: passes a filled-in structure that outlives the calls.
    let added = unsafe { Shell_NotifyIconW(NIM_ADD, data) }.as_bool()
        && unsafe { Shell_NotifyIconW(NIM_SETVERSION, data) }.as_bool();
    if !added {
        eprintln!("Fennec Overlays: the tray icon couldn't be added");
    }
}

extern "system" fn window_proc(window: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        // With version 4, the event is the low word, and the anchor point is
        // in `wparam`.
        CALLBACK => {
            let event = (lparam.0 & 0xffff) as u32;
            if matches!(event, WM_CONTEXTMENU | NIN_SELECT | NIN_KEYSELECT) {
                let x = (wparam.0 & 0xffff) as i16;
                let y = ((wparam.0 >> 16) & 0xffff) as i16;
                show_menu(window, i32::from(x), i32::from(y));
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            match wparam.0 & 0xffff {
                OPEN_FOLDER => open_settings_folder(),
                // SAFETY: ends this thread's message loop.
                QUIT => unsafe { PostQuitMessage(0) },
                command @ (CHECK_FOR_UPDATES | AUTOMATIC) => {
                    // SAFETY: posts to this thread's own window.
                    let _ =
                        unsafe { PostMessageW(Some(window), CHOSEN, WPARAM(command), LPARAM(0)) };
                }
                _ => {}
            }
            LRESULT(0)
        }
        _ => {
            let restarted = STATE.with_borrow(|s| match s {
                Some(state) if msg == state.taskbar_created && state.taskbar_created != 0 => {
                    add(&state.data);
                    true
                }
                _ => false,
            });
            if restarted {
                return LRESULT(0);
            }
            // SAFETY: the default handling for a message this window doesn't
            // take.
            unsafe { DefWindowProcW(window, msg, wparam, lparam) }
        }
    }
}

/// The icon's menu, at `x`, `y`. The command chosen arrives as `WM_COMMAND`.
fn show_menu(window: HWND, x: i32, y: i32) {
    let updates = STATE.with_borrow(|s| s.as_ref().map(|state| state.updates));
    let (status, automatic) = updates.unwrap_or((Status::Unavailable, false));
    let (check, check_flags) = match status {
        Status::Unavailable => (w!("This copy can't update itself"), MF_GRAYED),
        Status::Idle => (w!("Check for updates"), MF_STRING),
        Status::Checking => (w!("Checking for updates"), MF_GRAYED),
        Status::Waiting => (w!("Checking for updates after this session"), MF_GRAYED),
    };
    // SAFETY: a popup menu made, shown and destroyed here, owned by this
    // thread's window. The foreground switch and the null message are what
    // let the menu close when the driver clicks elsewhere.
    unsafe {
        let Ok(menu) = CreatePopupMenu() else {
            return;
        };
        let _ = AppendMenuW(menu, MF_STRING, OPEN_FOLDER, w!("Open settings folder"));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
        let _ = AppendMenuW(menu, MF_STRING | check_flags, CHECK_FOR_UPDATES, check);
        if status != Status::Unavailable {
            let ticked = if automatic { MF_CHECKED } else { MF_STRING };
            let _ = AppendMenuW(
                menu,
                MF_STRING | ticked,
                AUTOMATIC,
                w!("Check automatically"),
            );
        }
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
        let _ = AppendMenuW(menu, MF_STRING, QUIT, w!("Quit Fennec Overlays"));
        let align = if GetSystemMetrics(SM_MENUDROPALIGNMENT) != 0 {
            TPM_RIGHTALIGN
        } else {
            TPM_LEFTALIGN
        };
        let _ = SetForegroundWindow(window);
        let _ = TrackPopupMenuEx(menu, (align | TPM_RIGHTBUTTON).0, x, y, window, None);
        let _ = PostMessageW(Some(window), WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(menu);
    }
}

/// Opens the settings folder in Explorer, creating it if missing.
fn open_settings_folder() {
    let folder = match settings::folder() {
        Ok(folder) => folder,
        Err(e) => {
            eprintln!("Fennec Overlays: {e:#}");
            return;
        }
    };
    let path = HSTRING::from(folder.as_os_str());
    // SAFETY: asks the shell to open a folder path that outlives the call.
    let done = unsafe { ShellExecuteW(None, w!("open"), &path, None, None, SW_SHOWNORMAL) };
    // Anything above 32 is success.
    if done.0 as usize <= 32 {
        eprintln!("Fennec Overlays: couldn't open {}", folder.display());
    }
}
