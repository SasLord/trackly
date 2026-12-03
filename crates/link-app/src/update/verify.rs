//! Проверка цели обновления и скачанного файла (D-04): независимо от сервера.

use std::io::Read;
use std::path::Path;

use link_proto::{check_target_consistency, ReleaseDescriptor, UpdateTarget};
use sha2::{Digest, Sha256};

use super::UpdateError;

/// Подпись дескриптора вшитым списком ключей и сверка полей цели с подписанным.
pub fn verify_target(
    target: &UpdateTarget,
    keys: &[&str],
) -> Result<ReleaseDescriptor, UpdateError> {
    Ok(check_target_consistency(target, keys)?)
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    bytes.iter().fold(String::new(), |mut s, b| {
        let _ = write!(s, "{b:02x}");
        s
    })
}

/// Потоковая проверка размера и sha256 файла.
pub fn verify_file(
    path: &Path,
    expected_sha256: &str,
    expected_size: u64,
) -> Result<(), UpdateError> {
    let mut f = std::fs::File::open(path)?;
    if f.metadata()?.len() != expected_size {
        return Err(UpdateError::HashMismatch);
    }
    let mut h = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    if hex(&h.finalize()) != expected_sha256 {
        return Err(UpdateError::HashMismatch);
    }
    Ok(())
}
