//! Process counters for opt-in diagnostics. These have different semantics
//! on each OS, so always emit the counter name and compare within a platform.

#[cfg(target_os = "macos")]
pub const COUNTER: &str = "phys_footprint";
#[cfg(windows)]
pub const COUNTER: &str = "working_set";
#[cfg(target_os = "linux")]
pub const COUNTER: &str = "vm_rss";
#[cfg(not(any(target_os = "macos", windows, target_os = "linux")))]
pub const COUNTER: &str = "unavailable";

#[cfg(target_os = "macos")]
pub fn bytes() -> Option<u64> {
    let mut usage = std::mem::MaybeUninit::<libc::rusage_info_v0>::uninit();
    // SAFETY: the v0 flavor writes a rusage_info_v0 into the caller's buffer.
    // Its contents are only inspected after the kernel reports success.
    unsafe {
        let rc = libc::proc_pid_rusage(
            libc::getpid(),
            libc::RUSAGE_INFO_V0,
            usage.as_mut_ptr().cast(),
        );
        (rc == 0).then(|| usage.assume_init().ri_phys_footprint)
    }
}

#[cfg(windows)]
pub fn bytes() -> Option<u64> {
    use windows_sys::Win32::System::{
        ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS},
        Threading::GetCurrentProcess,
    };
    let size = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
    let mut memory = PROCESS_MEMORY_COUNTERS {
        cb: size,
        ..Default::default()
    };
    // SAFETY: the pseudo-handle is for this process and needs no CloseHandle.
    // The writable structure and its size describe the same allocation.
    let ok = unsafe { GetProcessMemoryInfo(GetCurrentProcess(), &mut memory, size) };
    (ok != 0).then_some(memory.WorkingSetSize as u64)
}

#[cfg(target_os = "linux")]
pub fn bytes() -> Option<u64> {
    rss(&std::fs::read_to_string("/proc/self/status").ok()?)
}

#[cfg(any(test, target_os = "linux"))]
fn rss(status: &str) -> Option<u64> {
    let mut fields = status
        .lines()
        .find_map(|line| line.strip_prefix("VmRSS:"))?
        .split_whitespace();
    let kib = fields.next()?.parse::<u64>().ok()?;
    if fields.next()? != "kB" {
        return None;
    }
    kib.checked_mul(1024)
}

#[cfg(not(any(target_os = "macos", windows, target_os = "linux")))]
pub fn bytes() -> Option<u64> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linux_rss_is_resident_kib_and_never_virtual_or_peak_size() {
        assert_eq!(
            rss("VmSize: 800 kB\nVmHWM: 100 kB\nVmRSS:\t 42 kB\n"),
            Some(42 * 1024)
        );
        assert_eq!(rss("VmSize: 800 kB"), None);
        assert_eq!(rss("VmRSS: 42 B"), None);
        assert_eq!(rss("VmRSS: 18446744073709551615 kB"), None);
    }

    #[test]
    #[cfg(any(target_os = "macos", windows, target_os = "linux"))]
    fn the_current_process_has_a_nonzero_memory_sample() {
        assert!(bytes().is_some_and(|value| value > 0), "{COUNTER}");
    }
}
