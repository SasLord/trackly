//! Потоковая загрузка установщика по пину (D-10): только через `LinkHttp`, второго клиента нет.

use std::path::{Path, PathBuf};
use std::time::Duration;

use link_proto::{UpdateTarget, MAX_INSTALLER_BYTES, PATH_UPDATE_DOWNLOAD};
use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;

use super::verify::{hex, verify_file, verify_target};
use super::UpdateError;
use crate::http_client::LinkHttp;

/// Общий лимит времени на скачивание.
pub const DOWNLOAD_TOTAL_TIMEOUT: Duration = Duration::from_secs(15 * 60);
/// Лимит ожидания очередной порции тела.
pub const IDLE_READ_TIMEOUT: Duration = Duration::from_secs(30);

/// Убрать из каталога загрузок всё, кроме `keep` (устаревшие .part и .exe).
fn clean_dir(dir: &Path, keep: Option<&Path>) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten() {
        let p = e.path();
        let ext = p.extension().and_then(|x| x.to_str());
        if matches!(ext, Some("part") | Some("exe")) && Some(p.as_path()) != keep {
            let _ = std::fs::remove_file(&p);
        }
    }
}

/// Очистка каталога загрузок при старте (IN-05): после успешного обновления установщик
/// (до 150 МиБ) больше не нужен. Вызывается до первой проверки, когда ничего не ожидает установки.
pub fn clean_updates_dir(dir: &Path) {
    clean_dir(dir, None);
}

/// Убрать недокачанные `.part`; готовые установщики остаются.
fn clean_parts(dir: &Path) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten() {
        let p = e.path();
        if p.extension().and_then(|x| x.to_str()) == Some("part") {
            let _ = std::fs::remove_file(&p);
        }
    }
}

/// Скачать и проверить установщик назначенной сборки. Возвращает путь `<sha256>.exe`.
/// Подпись проверяется ДО сети; размер и sha256 после загрузки (T-45-36).
pub async fn download_installer(
    http: &LinkHttp,
    target: &UpdateTarget,
    dir: &Path,
    keys: &[&str],
) -> Result<PathBuf, UpdateError> {
    let desc = verify_target(target, keys)?;
    std::fs::create_dir_all(dir)?;
    let final_path = dir.join(format!("{}.exe", desc.sha256));
    if verify_file(&final_path, &desc.sha256, desc.size).is_ok() {
        clean_dir(dir, Some(&final_path));
        return Ok(final_path);
    }
    // Файл прежней назначенной сборки не трогаем до успешной загрузки новой (WR-03):
    // уберём только недокачанные `.part`; устаревшие .exe удалит `clean_dir` после успеха.
    clean_parts(dir);

    let limit = desc.size.min(MAX_INSTALLER_BYTES);
    let part = dir.join(format!("{}.part", desc.sha256));
    let query = format!("{PATH_UPDATE_DOWNLOAD}?sha256={}", desc.sha256);
    let mut resp = http.get_stream(&query, DOWNLOAD_TOTAL_TIMEOUT).await?;

    let res = write_body(&mut resp, &part, limit).await;
    let hash = match res {
        Ok(h) => h,
        Err(e) => {
            let _ = std::fs::remove_file(&part);
            return Err(e);
        }
    };
    if hash != desc.sha256 {
        let _ = std::fs::remove_file(&part);
        return Err(UpdateError::HashMismatch);
    }
    if let Err(e) = verify_file(&part, &desc.sha256, desc.size) {
        let _ = std::fs::remove_file(&part);
        return Err(e);
    }
    std::fs::rename(&part, &final_path)?;
    clean_dir(dir, Some(&final_path));
    tracing::info!("установщик версии {} скачан и проверен", desc.version);
    Ok(final_path)
}

/// Писать тело в файл, считая sha256 на лету; превышение лимита прерывает загрузку.
async fn write_body(
    resp: &mut reqwest::Response,
    part: &Path,
    limit: u64,
) -> Result<String, UpdateError> {
    let mut file = tokio::fs::File::create(part).await?;
    let mut h = Sha256::new();
    let mut total: u64 = 0;
    loop {
        let chunk = tokio::time::timeout(IDLE_READ_TIMEOUT, resp.chunk())
            .await
            .map_err(|_| UpdateError::Http(crate::http_client::HttpError::Network))?
            .map_err(|_| UpdateError::Http(crate::http_client::HttpError::Network))?;
        let Some(chunk) = chunk else { break };
        total += chunk.len() as u64;
        if total > limit {
            return Err(UpdateError::SizeExceeded);
        }
        h.update(&chunk);
        file.write_all(&chunk).await?;
    }
    file.flush().await?;
    drop(file);
    Ok(hex(&h.finalize()))
}
