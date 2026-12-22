//! One instance at a time: the first start holds a named mutex, and a second
//! start finds it held.

use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE};
use windows::Win32::System::Threading::CreateMutexW;
use windows::core::HSTRING;

/// The mutex every instance in this Windows session claims. It is the one Race
/// Engineer Overlays' `reo-app` claims, so the two never run at once: they
/// share a settings folder. The installer adds the new name beside it (#45).
pub const NAME: &str = r"Local\reo-app";

/// The claim on the mutex, held for as long as this lives.
#[derive(Debug)]
pub struct Instance(HANDLE);

impl Instance {
    /// Claims the named mutex `name`: `None` if another instance holds it.
    pub fn claim(name: &str) -> std::io::Result<Option<Instance>> {
        let wide = HSTRING::from(name);
        // SAFETY: creates or opens a named mutex without taking ownership of
        // it; holding the handle is the claim.
        let handle = unsafe { CreateMutexW(None, false, &wide) }?;
        // SAFETY: reads this thread's last error, which `CreateMutexW` just
        // set.
        if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
            // SAFETY: closes the handle just opened, once.
            let _ = unsafe { CloseHandle(handle) };
            return Ok(None);
        }
        Ok(Some(Instance(handle)))
    }
}

impl Drop for Instance {
    fn drop(&mut self) {
        // SAFETY: the handle came from `CreateMutexW` and is closed once,
        // here.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_claim_finds_the_first_one_held_until_it_goes() {
        let name = format!(r"Local\fennec-overlays-test-{}", std::process::id());
        let first = Instance::claim(&name).unwrap();
        assert!(first.is_some());
        assert!(Instance::claim(&name).unwrap().is_none());

        drop(first);
        assert!(Instance::claim(&name).unwrap().is_some());
    }

    #[test]
    fn claims_on_different_names_are_independent() {
        let id = std::process::id();
        let a = Instance::claim(&format!(r"Local\fennec-overlays-test-a-{id}")).unwrap();
        let b = Instance::claim(&format!(r"Local\fennec-overlays-test-b-{id}")).unwrap();
        assert!(a.is_some() && b.is_some());
    }
}
