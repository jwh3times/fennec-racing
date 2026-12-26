//! The hand-off to Velopack's updater.
//!
//! The updater is given a path. It waits for the app to exit, opens the file
//! there and installs what it reads, without checking it. So the app opens the
//! package first, refusing to share it for writing or deleting, checks it
//! through that handle, and puts a copy of the handle in the updater's process.
//! Windows then keeps those bytes at that path until the updater ends.

use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io;
use std::os::windows::ffi::OsStrExt as _;
use std::os::windows::fs::OpenOptionsExt as _;
use std::os::windows::io::{AsRawHandle as _, FromRawHandle as _, OwnedHandle};
use std::path::Path;

use windows::Win32::Foundation::{DUPLICATE_SAME_ACCESS, DuplicateHandle, HANDLE};
use windows::Win32::Storage::FileSystem::FILE_SHARE_READ;
use windows::Win32::System::Threading::{
    CREATE_NO_WINDOW, CreateProcessW, GetCurrentProcess, PROCESS_INFORMATION, STARTUPINFOW,
    TerminateProcess,
};
use windows::core::{HSTRING, PWSTR};

use crate::Then;

/// Opens a package so that nobody can change, move or delete it until every
/// copy of the handle is closed.
pub fn open(package: &Path) -> io::Result<File> {
    OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ.0)
        .open(package)
}

/// Starts the updater in `install` on a package from [`open`], once this
/// process exits.
pub fn start(
    install: &Path,
    (path, package): (&Path, File),
    log: &Path,
    then: Then,
) -> io::Result<()> {
    if let Some(folder) = log.parent() {
        fs::create_dir_all(folder)?;
    }
    let exe = install.join("Update.exe");
    let mut line = quoted(&exe);
    line.push(format!(" apply --silent --waitPid {} ", std::process::id()));
    if then == Then::Stop {
        line.push("--norestart ");
    }
    line.push("--log ");
    line.push(quoted(log));
    line.push(" --package ");
    line.push(quoted(path));
    let mut line: Vec<u16> = line.encode_wide().chain([0]).collect();

    let startup = STARTUPINFOW {
        cb: size_of::<STARTUPINFOW>() as u32,
        ..Default::default()
    };
    let mut started = PROCESS_INFORMATION::default();
    // It inherits nothing: a copy of the app's log pipe or output would stay
    // open for as long as the updater runs.
    // SAFETY: every pointer is to a live local, and the command line is
    // writable and ends in a NUL.
    unsafe {
        CreateProcessW(
            &HSTRING::from(exe.as_path()),
            Some(PWSTR(line.as_mut_ptr())),
            None,
            None,
            false,
            CREATE_NO_WINDOW,
            None,
            &HSTRING::from(install),
            &startup,
            &mut started,
        )?;
    }
    // SAFETY: both handles were just created for this process, and nothing else
    // closes them.
    let (updater, _thread) = unsafe {
        (
            OwnedHandle::from_raw_handle(started.hProcess.0),
            OwnedHandle::from_raw_handle(started.hThread.0),
        )
    };
    let updater = HANDLE(updater.as_raw_handle());
    let mut theirs = HANDLE::default();
    // SAFETY: the three handles are open. The copy belongs to the updater's
    // process, which closes it by ending.
    let held = unsafe {
        DuplicateHandle(
            GetCurrentProcess(),
            HANDLE(package.as_raw_handle()),
            updater,
            &mut theirs,
            0,
            false,
            DUPLICATE_SAME_ACCESS,
        )
    };
    if let Err(e) = held {
        // It is still waiting for this process, so it has touched nothing.
        // SAFETY: the handle is open, with full access.
        unsafe { TerminateProcess(updater, 1) }?;
        return Err(e.into());
    }
    Ok(())
}

/// A path as one argument. A Windows path can't hold a quote, and these all
/// name a file, so none ends in a backslash.
fn quoted(path: &Path) -> OsString {
    let mut argument = OsString::from("\"");
    argument.push(path);
    argument.push("\"");
    argument
}
