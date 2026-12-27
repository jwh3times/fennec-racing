//! The hand-off to Velopack's updater.
//!
//! The updater is given a path. It waits for the app to exit, opens the file
//! there and installs what it reads, without checking it. So the app opens the
//! package first, refusing to share it for writing or deleting, checks it
//! through that handle, and puts a copy of the handle in the updater's process
//! before letting it run. Windows then keeps those bytes at that path until the
//! updater ends.

use std::ffi::{OsStr, OsString};
use std::fs::{self, File, OpenOptions};
use std::io;
use std::os::windows::ffi::OsStrExt as _;
use std::os::windows::fs::OpenOptionsExt as _;
use std::os::windows::io::{AsRawHandle as _, FromRawHandle as _, OwnedHandle};
use std::path::{Path, PathBuf, absolute};

use windows::Win32::Foundation::{DUPLICATE_SAME_ACCESS, DuplicateHandle, HANDLE};
use windows::Win32::Storage::FileSystem::{FILE_FLAG_DELETE_ON_CLOSE, FILE_SHARE_READ};
use windows::Win32::System::Threading::{
    CREATE_NO_WINDOW, CREATE_SUSPENDED, CreateProcessW, GetCurrentProcess, PROCESS_INFORMATION,
    ResumeThread, STARTUPINFOW, TerminateProcess,
};
use windows::core::{HSTRING, PWSTR};

use crate::Then;

/// A package nobody can change, move or delete until every copy of its handle
/// is closed.
pub struct LockedPackage {
    path: PathBuf,
    file: File,
}

impl LockedPackage {
    pub fn open(path: &Path) -> io::Result<Self> {
        // The updater runs in another folder, so it needs the path in full.
        let path = absolute(path)?;
        let file = OpenOptions::new()
            .read(true)
            .share_mode(FILE_SHARE_READ.0)
            .open(&path)?;
        Ok(Self { path, file })
    }

    pub fn file(&self) -> &File {
        &self.file
    }

    /// Starts the updater in `install` on this package. It installs it once
    /// this process exits.
    pub fn install_on_exit(self, install: &Path, log: &Path, then: Then) -> io::Result<()> {
        let install = absolute(install)?;
        let log = absolute(log)?;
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
        line.push(quoted(&log));
        line.push(" --package ");
        line.push(quoted(&self.path));
        let updater = Suspended::start(&exe, &line, &install)?;
        updater.hold(&self.file)?;
        updater.resume()
    }
}

/// Checks that the driver can write to `folder`, which the updater has to do.
pub fn check_writable(folder: &Path) -> io::Result<()> {
    let probe = folder.join(format!("fennec-{}.tmp", std::process::id()));
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .custom_flags(FILE_FLAG_DELETE_ON_CLOSE.0)
        .open(probe)?;
    Ok(())
}

/// A process that hasn't run yet. Dropped, it never does.
struct Suspended {
    process: OwnedHandle,
    thread: OwnedHandle,
    resumed: bool,
}

impl Suspended {
    fn start(exe: &Path, line: &OsStr, folder: &Path) -> io::Result<Self> {
        let mut line: Vec<u16> = line.encode_wide().chain([0]).collect();
        let startup = STARTUPINFOW {
            cb: size_of::<STARTUPINFOW>() as u32,
            ..Default::default()
        };
        let mut started = PROCESS_INFORMATION::default();
        // It inherits nothing: a copy of the app's log pipe or output would
        // stay open for as long as the updater runs.
        // SAFETY: every pointer is to a live local, and the command line is
        // writable and ends in a NUL.
        unsafe {
            CreateProcessW(
                &HSTRING::from(exe),
                Some(PWSTR(line.as_mut_ptr())),
                None,
                None,
                false,
                CREATE_NO_WINDOW | CREATE_SUSPENDED,
                None,
                &HSTRING::from(folder),
                &startup,
                &mut started,
            )?;
        }
        // SAFETY: both handles were just created for this process, and nothing
        // else closes them.
        let (process, thread) = unsafe {
            (
                OwnedHandle::from_raw_handle(started.hProcess.0),
                OwnedHandle::from_raw_handle(started.hThread.0),
            )
        };
        Ok(Self {
            process,
            thread,
            resumed: false,
        })
    }

    /// Gives it a copy of `file`'s handle, which it closes by ending.
    fn hold(&self, file: &File) -> io::Result<()> {
        let mut theirs = HANDLE::default();
        // SAFETY: the three handles are open, and `theirs` is a live local.
        unsafe {
            DuplicateHandle(
                GetCurrentProcess(),
                HANDLE(file.as_raw_handle()),
                HANDLE(self.process.as_raw_handle()),
                &mut theirs,
                0,
                false,
                DUPLICATE_SAME_ACCESS,
            )?;
        }
        Ok(())
    }

    fn resume(mut self) -> io::Result<()> {
        // SAFETY: the handle is open, and belongs to the process's only thread.
        if unsafe { ResumeThread(HANDLE(self.thread.as_raw_handle())) } == u32::MAX {
            return Err(io::Error::last_os_error());
        }
        self.resumed = true;
        Ok(())
    }
}

impl Drop for Suspended {
    fn drop(&mut self) {
        if !self.resumed {
            // If this fails too, it stays suspended and installs nothing.
            // SAFETY: the handle is open, with full access.
            let _ = unsafe { TerminateProcess(HANDLE(self.process.as_raw_handle()), 1) };
        }
    }
}

/// A path as one argument. A Windows path can't hold a quote, and these all
/// name a file, so none ends in a backslash.
fn quoted(path: &Path) -> OsString {
    let mut argument = OsString::from("\"");
    argument.push(path);
    argument.push("\"");
    argument
}

#[cfg(test)]
mod tests {
    use std::os::windows::io::AsHandle as _;

    use windows::Win32::Foundation::{WAIT_OBJECT_0, WAIT_TIMEOUT};
    use windows::Win32::System::Threading::WaitForSingleObject;

    use super::*;

    /// The updater must not run before it holds the package.
    #[test]
    fn a_suspended_process_runs_only_once_resumed() {
        let folder =
            std::env::temp_dir().join(format!("fennec-update-suspended-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let mark = folder.join("ran");
        let cmd = Path::new(&std::env::var_os("SystemRoot").unwrap()).join(r"System32\cmd.exe");
        let start = || {
            let line = OsStr::new("cmd.exe /d /c echo ran> ran");
            let suspended = Suspended::start(&cmd, line, &folder).unwrap();
            let process = suspended.process.as_handle().try_clone_to_owned().unwrap();
            (suspended, process)
        };
        let wait = |process: &OwnedHandle, milliseconds| {
            // SAFETY: the handle is open.
            unsafe { WaitForSingleObject(HANDLE(process.as_raw_handle()), milliseconds) }
        };

        let (dropped, process) = start();
        assert_eq!(wait(&process, 1_000), WAIT_TIMEOUT, "ran before it was let");
        drop(dropped);
        assert_eq!(wait(&process, 30_000), WAIT_OBJECT_0, "still there");
        assert!(!mark.exists(), "ran though it was dropped");

        let (resumed, process) = start();
        resumed.resume().unwrap();
        assert_eq!(wait(&process, 30_000), WAIT_OBJECT_0, "never ended");
        assert!(mark.exists(), "didn't run once resumed");

        fs::remove_dir_all(&folder).unwrap();
    }
}
