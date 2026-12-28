//! Free space on the volume of a directory (55.4, T-55.4-11).

use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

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

    // A share (`\\\\server\\share`) is accepted only with a trailing backslash.
    let wide: Vec<u16> = dir
        .as_os_str()
        .encode_wide()
        .chain([u16::from(b'\\'), 0])
        .collect();
    let mut free = 0u64;
    // SAFETY: `wide` ends with NUL and, like `free`, outlives the call.
    unsafe { GetDiskFreeSpaceExW(PCWSTR(wide.as_ptr()), Some(&mut free), None, None) }.ok()?;
    Some(free)
}

/// Space promised to uploads whose bodies are still arriving. Without it
/// several uploads admitted together would each count the same free space.
#[derive(Default, Clone)]
pub(crate) struct Promised(Arc<PromisedInner>);

#[derive(Default)]
struct PromisedInner {
    total: AtomicU64,
    /// Admissions compare and add one at a time.
    gate: Mutex<()>,
}

/// Part of the disk held for one upload until it is stored or dropped.
pub(crate) struct Reservation {
    owner: Promised,
    bytes: u64,
}

impl Promised {
    /// `None` when `bytes` more would break the reserve. Bytes an upload has
    /// already written are counted twice until it ends: near the reserve this
    /// refuses early, never late.
    pub(crate) fn reserve(
        &self,
        available: impl FnOnce() -> Option<u64>,
        bytes: u64,
    ) -> Option<Reservation> {
        let _one = self.0.gate.lock().unwrap_or_else(|e| e.into_inner());
        let taken = self.0.total.load(Ordering::Acquire);
        if !fits(available(), taken.saturating_add(bytes)) {
            return None;
        }
        self.0.total.fetch_add(bytes, Ordering::AcqRel);
        Some(Reservation {
            owner: self.clone(),
            bytes,
        })
    }
}

impl Drop for Reservation {
    fn drop(&mut self) {
        self.owner.0.total.fetch_sub(self.bytes, Ordering::AcqRel);
    }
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
    fn parallel_uploads_do_not_share_the_same_space() {
        let p = Promised::default();
        let free = || Some(RESERVE_BYTES + 100);
        let first = p.reserve(free, 60).expect("первая помещается");
        assert!(p.reserve(free, 41).is_none(), "место уже обещано");
        let second = p.reserve(free, 40).expect("остаток");
        drop(first);
        assert!(p.reserve(free, 61).is_none());
        assert!(p.reserve(free, 60).is_some());
        drop(second);
        assert!(p.reserve(free, 100).is_some());
        assert!(p.reserve(|| None, u64::MAX).is_some(), "объём неизвестен");
    }

    #[test]
    fn volume_reports_space() {
        assert!(available(&std::env::temp_dir()).is_some_and(|n| n > 0));
    }
}
