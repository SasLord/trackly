//! Free space on the volume of a directory (55.4, T-55.4-11).

use std::path::Path;

/// Uploads stop while the volume has less than this left: the database and its
/// journal usually live on the same disk and must stay writable.
pub(crate) const RESERVE_BYTES: u64 = 512 * 1024 * 1024;

/// Bytes available to this process, `None` when the system does not say.
#[cfg(unix)]
pub(crate) fn available(dir: &Path) -> Option<u64> {
    let v = rustix::fs::statvfs(dir).ok()?;
    v.f_bavail.checked_mul(v.f_frsize)
}

#[cfg(windows)]
pub(crate) fn available(dir: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;

    let wide: Vec<u16> = dir.as_os_str().encode_wide().chain([0]).collect();
    let mut free = 0u64;
    // SAFETY: `wide` ends with NUL and, like `free`, outlives the call.
    unsafe { GetDiskFreeSpaceExW(PCWSTR(wide.as_ptr()), Some(&mut free), None, None) }.ok()?;
    Some(free)
}

/// True when `incoming` more bytes leave the reserve intact. An unknown amount
/// of space does not block work.
pub(crate) fn fits(available: Option<u64>, incoming: u64) -> bool {
    available.is_none_or(|free| free.saturating_sub(incoming) >= RESERVE_BYTES)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reserve_is_kept() {
        assert!(fits(Some(RESERVE_BYTES + 10), 10));
        assert!(!fits(Some(RESERVE_BYTES + 10), 11));
        assert!(!fits(Some(5), 10));
        assert!(fits(None, u64::MAX));
    }

    #[test]
    fn volume_reports_space() {
        assert!(available(&std::env::temp_dir()).is_some_and(|n| n > 0));
    }
}
