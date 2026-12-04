//! Кадрированное тело загрузки сборки Link (Phase 45-12, D-11).
//!
//! Формат (один и тот же в обоих транспортах, один разбор):
//! `[u32 BE длина дескриптора][дескриптор][u32 BE длина подписи][подпись UTF-8][установщик до конца]`.
//! Установщик пишется потоком во временный файл со счётом sha256 и размера;
//! в память целиком не читается. Лимиты: дескриптор до 16 КиБ, подпись до 4 КиБ,
//! установщик до `MAX_INSTALLER_BYTES`.

use std::io::Write;

use sha2::{Digest, Sha256};
use tempfile::NamedTempFile;
use thiserror::Error;

pub const MAX_DESCRIPTOR_BYTES: usize = 16 * 1024;
pub const MAX_SIGNATURE_BYTES: usize = 4 * 1024;
/// Накладные расходы кадра сверх установщика (две длины и два лимитированных поля).
pub const FRAME_OVERHEAD: u64 = (8 + MAX_DESCRIPTOR_BYTES + MAX_SIGNATURE_BYTES) as u64;

#[derive(Debug, Error)]
pub enum FrameError {
    #[error("кадр обрезан")]
    Truncated,
    #[error("дескриптор или подпись слишком велики")]
    HeaderTooLarge,
    #[error("установщик слишком велик")]
    InstallerTooLarge,
    #[error("установщик пуст")]
    EmptyInstaller,
    #[error("подпись не является UTF-8")]
    BadUtf8,
    #[error("ошибка записи: {0}")]
    Io(#[from] std::io::Error),
}

/// Разобранный кадр: установщик уже лежит в `staged`.
pub struct ParsedFrame {
    pub descriptor: Vec<u8>,
    pub signature: String,
    pub staged: NamedTempFile,
    pub size: u64,
    pub sha256: String,
}

enum State {
    DescLen,
    Desc(usize),
    SigLen,
    Sig(usize),
    Installer,
}

/// Потоковый разборщик кадра: `push` на каждый кусок тела, затем `finish`.
pub struct FrameParser {
    state: State,
    buf: Vec<u8>,
    descriptor: Vec<u8>,
    signature: String,
    staged: NamedTempFile,
    hasher: Sha256,
    size: u64,
    max_installer: u64,
}

impl FrameParser {
    pub fn new(staged: NamedTempFile, max_installer: u64) -> Self {
        Self {
            state: State::DescLen,
            buf: Vec::new(),
            descriptor: Vec::new(),
            signature: String::new(),
            staged,
            hasher: Sha256::new(),
            size: 0,
            max_installer,
        }
    }

    pub fn push(&mut self, mut chunk: &[u8]) -> Result<(), FrameError> {
        while !chunk.is_empty() {
            let need = match self.state {
                State::DescLen | State::SigLen => 4,
                State::Desc(n) | State::Sig(n) => n,
                State::Installer => {
                    self.size += chunk.len() as u64;
                    if self.size > self.max_installer {
                        return Err(FrameError::InstallerTooLarge);
                    }
                    self.hasher.update(chunk);
                    write_off_worker(self.staged.as_file_mut(), chunk)?;
                    return Ok(());
                }
            };
            let take = (need - self.buf.len()).min(chunk.len());
            self.buf.extend_from_slice(&chunk[..take]);
            chunk = &chunk[take..];
            if self.buf.len() < need {
                continue;
            }
            let field = std::mem::take(&mut self.buf);
            self.state = match self.state {
                State::DescLen => {
                    let n = be_len(&field);
                    if n > MAX_DESCRIPTOR_BYTES {
                        return Err(FrameError::HeaderTooLarge);
                    }
                    State::Desc(n)
                }
                State::Desc(_) => {
                    self.descriptor = field;
                    State::SigLen
                }
                State::SigLen => {
                    let n = be_len(&field);
                    if n > MAX_SIGNATURE_BYTES {
                        return Err(FrameError::HeaderTooLarge);
                    }
                    State::Sig(n)
                }
                State::Sig(_) => {
                    self.signature = String::from_utf8(field).map_err(|_| FrameError::BadUtf8)?;
                    State::Installer
                }
                State::Installer => unreachable!(),
            };
            // Нулевая длина поля: переход без данных.
            self.settle_empty()?;
        }
        self.settle_empty()
    }

    /// Поля нулевой длины завершаются без единого байта тела.
    fn settle_empty(&mut self) -> Result<(), FrameError> {
        loop {
            match self.state {
                State::Desc(0) => {
                    self.state = State::SigLen;
                }
                State::Sig(0) => {
                    self.state = State::Installer;
                }
                _ => return Ok(()),
            }
        }
    }

    pub fn finish(mut self) -> Result<ParsedFrame, FrameError> {
        if !matches!(self.state, State::Installer) {
            return Err(FrameError::Truncated);
        }
        if self.size == 0 {
            return Err(FrameError::EmptyInstaller);
        }
        self.staged.as_file_mut().flush()?;
        Ok(ParsedFrame {
            descriptor: self.descriptor,
            signature: self.signature,
            staged: self.staged,
            size: self.size,
            sha256: hex_lower(&self.hasher.finalize()),
        })
    }
}

/// Запись порции установщика на диск без блокировки рабочего потока tokio:
/// в многопоточном рантайме — через `block_in_place` (формат кадра и состояние
/// разборщика не меняются); без рантайма или в `current_thread` (тесты, где
/// `block_in_place` паникует) — обычная синхронная запись.
fn write_off_worker(file: &mut std::fs::File, chunk: &[u8]) -> std::io::Result<()> {
    use tokio::runtime::{Handle, RuntimeFlavor};
    match Handle::try_current() {
        Ok(h) if h.runtime_flavor() == RuntimeFlavor::MultiThread => {
            tokio::task::block_in_place(|| file.write_all(chunk))
        }
        _ => file.write_all(chunk),
    }
}

fn be_len(b: &[u8]) -> usize {
    u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as usize
}

fn hex_lower(b: &[u8]) -> String {
    use std::fmt::Write as _;
    b.iter()
        .fold(String::with_capacity(b.len() * 2), |mut s, x| {
            let _ = write!(s, "{x:02x}");
            s
        })
}

/// Разбор готового буфера (Tauri raw-invoke): тот же разборщик.
pub fn parse_frame(
    body: &[u8],
    staged: NamedTempFile,
    max_installer: u64,
) -> Result<ParsedFrame, FrameError> {
    let mut p = FrameParser::new(staged, max_installer);
    p.push(body)?;
    p.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Золотой вектор; тот же hex использует гейт UI (JS-построитель кадра).
    const GOLDEN_HEX: &str = "0000000241420000000243444d5a";

    fn unhex(s: &str) -> Vec<u8> {
        (0..s.len() / 2)
            .map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap())
            .collect()
    }

    fn tmp() -> NamedTempFile {
        NamedTempFile::new().unwrap()
    }

    #[test]
    fn golden_vector_parses_into_three_parts() {
        let body = unhex(GOLDEN_HEX);
        assert_eq!(
            body,
            [0, 0, 0, 2, 0x41, 0x42, 0, 0, 0, 2, 0x43, 0x44, 0x4D, 0x5A]
        );
        let f = parse_frame(&body, tmp(), 1024).unwrap();
        assert_eq!(f.descriptor, b"AB");
        assert_eq!(f.signature, "CD");
        assert_eq!(f.size, 2);
        assert_eq!(std::fs::read(f.staged.path()).unwrap(), b"MZ");
        let mut h = Sha256::new();
        h.update(b"MZ");
        assert_eq!(f.sha256, hex_lower(&h.finalize()));
    }

    #[test]
    fn byte_by_byte_push_equals_whole_buffer() {
        let body = unhex(GOLDEN_HEX);
        let mut p = FrameParser::new(tmp(), 1024);
        for b in &body {
            p.push(std::slice::from_ref(b)).unwrap();
        }
        let f = p.finish().unwrap();
        assert_eq!(f.descriptor, b"AB");
        assert_eq!(f.signature, "CD");
        assert_eq!(f.size, 2);
    }

    #[test]
    fn truncated_frame_is_rejected() {
        let body = unhex(GOLDEN_HEX);
        for cut in 0..10 {
            assert!(
                matches!(
                    parse_frame(&body[..cut], tmp(), 1024),
                    Err(FrameError::Truncated)
                ),
                "cut {cut}"
            );
        }
    }

    #[test]
    fn empty_installer_is_rejected() {
        let body = unhex("000000024142000000024344");
        assert!(matches!(
            parse_frame(&body, tmp(), 1024),
            Err(FrameError::EmptyInstaller)
        ));
    }

    #[test]
    fn oversized_lengths_are_rejected() {
        let mut body = (MAX_DESCRIPTOR_BYTES as u32 + 1).to_be_bytes().to_vec();
        body.extend_from_slice(b"xx");
        assert!(matches!(
            parse_frame(&body, tmp(), 1024),
            Err(FrameError::HeaderTooLarge)
        ));
        let mut body = vec![0, 0, 0, 0];
        body.extend_from_slice(&(MAX_SIGNATURE_BYTES as u32 + 1).to_be_bytes());
        assert!(matches!(
            parse_frame(&body, tmp(), 1024),
            Err(FrameError::HeaderTooLarge)
        ));
        let mut body = unhex("0000000241420000000243440000");
        body.extend_from_slice(&[0u8; 2000]);
        assert!(matches!(
            parse_frame(&body, tmp(), 1024),
            Err(FrameError::InstallerTooLarge)
        ));
    }
}

#[cfg(test)]
mod off_worker_tests {
    use super::*;

    fn frame(installer: &[u8]) -> Vec<u8> {
        let mut v = Vec::new();
        v.extend_from_slice(&3u32.to_be_bytes());
        v.extend_from_slice(b"abc");
        v.extend_from_slice(&2u32.to_be_bytes());
        v.extend_from_slice(b"sg");
        v.extend_from_slice(installer);
        v
    }

    /// IN-02: тот же разбор и в многопоточном рантайме (block_in_place), и в
    /// current_thread, и без рантайма — результат побайтно одинаков.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn multi_thread_runtime_parses_same_frame() {
        let data = frame(b"installer-bytes");
        let t = NamedTempFile::new().unwrap();
        let mut p = FrameParser::new(t, 1024);
        for c in data.chunks(4) {
            p.push(c).unwrap();
        }
        let f = p.finish().unwrap();
        assert_eq!(f.descriptor, b"abc");
        assert_eq!(f.signature, "sg");
        assert_eq!(f.size, 15);
        assert_eq!(std::fs::read(f.staged.path()).unwrap(), b"installer-bytes");
    }

    #[tokio::test]
    async fn current_thread_runtime_does_not_panic() {
        let t = NamedTempFile::new().unwrap();
        let mut p = FrameParser::new(t, 1024);
        p.push(&frame(b"xyz")).unwrap();
        assert_eq!(p.finish().unwrap().size, 3);
    }
}
