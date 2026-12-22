//! Протокол обновления Link: DTO, версии и проверка подписи дескриптора.
//! Одну и ту же реализацию вызывают клиент и сервер (D-04). Закрытого ключа в
//! репозитории нет, здесь только открытые.

use base64::{engine::general_purpose::STANDARD, Engine as _};
use minisign_verify::{PublicKey, Signature};
use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const PATH_UPDATE_CHECK: &str = "/api/v1/link_update_check";
pub const PATH_UPDATE_DOWNLOAD: &str = "/api/v1/link_update_download";

/// Кадры канала устройства (D-10).
pub const FRAME_UPDATE_HINT: &str = "update_hint";
pub const FRAME_UPDATE_NOW: &str = "update_now";
pub const FRAME_CLIENT_STATE: &str = "client_state";
pub const PATH_DEVICE_WS: &str = "/api/v1/link_device_ws";
/// Пути входа и устройства: одна запись для клиента и сервера (W-1).
pub const PATH_ENROLL: &str = "/api/v1/link_enroll";
pub const PATH_AUTH_LOGIN: &str = "/api/v1/link_auth_login";
pub const PATH_AUTH_SSO: &str = "/api/v1/link_auth_sso";
pub const PATH_RESUME: &str = "/api/v1/link_resume";
pub const PATH_LOGOUT: &str = "/api/v1/link_logout";
pub const PATH_DEVICE_STATUS: &str = "/api/v1/link_device_status";
pub const PATH_PREFS_GET: &str = "/api/v1/link_prefs_get";
/// Версия протокола служебных кадров (поле `protocol` в hello), которую понимает Link.
pub const SUPPORTED_WS_PROTOCOL: u32 = 1;
/// Предел размера кадра client_state (D-09).
pub const CLIENT_STATE_MAX_BYTES: usize = 1024;

/// Состояния обновления, которые сообщает компьютер.
pub const UPDATE_STATE_DOWNLOADING: &str = "downloading";
pub const UPDATE_STATE_DOWNLOADED: &str = "downloaded";
pub const UPDATE_STATE_INSTALLING: &str = "installing";
pub const UPDATE_STATE_ERROR: &str = "error";

/// Причины ошибки обновления.
pub const UPDATE_REASON_DOWNLOAD: &str = "download";
pub const UPDATE_REASON_SIGNATURE: &str = "signature";
pub const UPDATE_REASON_INSTALL: &str = "install";

/// Белый список состояний: точное сравнение, без trim и регистра (T-45.1-01).
pub fn is_valid_update_state(s: &str) -> bool {
    matches!(
        s,
        UPDATE_STATE_DOWNLOADING
            | UPDATE_STATE_DOWNLOADED
            | UPDATE_STATE_INSTALLING
            | UPDATE_STATE_ERROR
    )
}

/// Белый список причин ошибки: точное сравнение.
pub fn is_valid_update_reason(s: &str) -> bool {
    matches!(
        s,
        UPDATE_REASON_DOWNLOAD | UPDATE_REASON_SIGNATURE | UPDATE_REASON_INSTALL
    )
}

/// Верхняя граница размера установщика: 150 МиБ.
pub const MAX_INSTALLER_BYTES: u64 = 150 * 1024 * 1024;

/// Вшитый список открытых ключей: base64 всего текста `.pub`, как его печатает
/// tauri signer. Принимается любой ключ списка (D-05).
pub const UPDATE_PUBLIC_KEYS: &[&str] = &[
    // K1: текущий ключ, им CI подписывает дескрипторы релизов.
    "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDlCQTM5M0Y3NTVDMTNGOQpSV1Q1RTF4MVB6bTZDY0xtOXE2Si9pRHlzVE4wS3hPVU5SOFhuaWFhaFBLbFJYSW1Cb1BITU12Tgo=",
    // K2: следующий ключ (ротация); закрытая часть хранится офлайн, в CI не кладётся.
    "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDEwNjlEMEIzMUMzOUE3Q0YKUldUUHB6a2NzOUJwRUwrenhCUlFOTDNKbXoyTXZNNG1VMGgya21BcXIrTERRMHJwS3BVdnVUanoK",
];

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCheckRequest {
    pub current_version: String,
}

/// Ответ сервера: цель обновления. Признака «новее/старее» нет (D-12).
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateTarget {
    pub version: String,
    pub sha256: String,
    pub size: u64,
    /// Текст JSON дескриптора ровно в том виде, в каком он подписан.
    pub descriptor: String,
    /// Текст файла `.sig` (base64), как печатает tauri signer.
    pub signature: String,
}

/// Подписанный дескриптор сборки.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseDescriptor {
    pub version: String,
    pub file: String,
    pub sha256: String,
    pub size: u64,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum VerifyError {
    #[error("неверный формат подписи или ключа")]
    Format,
    #[error("подпись не совпала ни с одним ключом")]
    BadSignature,
    #[error("дескриптор некорректен")]
    BadDescriptor,
}

/// Версия строго вида X.Y.Z: три непустые группы цифр, без суффиксов (D-13).
pub fn is_valid_version(v: &str) -> bool {
    let parts: Vec<&str> = v.split('.').collect();
    parts.len() == 3
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
}

fn decode_text(b64: &str) -> Result<String, VerifyError> {
    let bytes = STANDARD
        .decode(b64.trim())
        .map_err(|_| VerifyError::Format)?;
    String::from_utf8(bytes).map_err(|_| VerifyError::Format)
}

/// Проверяет подпись дескриптора любым ключом списка. Подпись tauri signer
/// имеет prehashed-алгоритм «ED»; minisign-verify определяет его по самой
/// подписи, `allow_legacy = true` повторяет вызов tauri-plugin-updater.
pub fn verify_descriptor(
    keys: &[&str],
    descriptor: &[u8],
    signature_b64: &str,
) -> Result<(), VerifyError> {
    let sig_text = decode_text(signature_b64)?;
    let sig = Signature::decode(&sig_text).map_err(|_| VerifyError::Format)?;
    let mut decoded = Vec::with_capacity(keys.len());
    for k in keys {
        let text = decode_text(k)?;
        decoded.push(PublicKey::decode(&text).map_err(|_| VerifyError::Format)?);
    }
    for pk in &decoded {
        if pk.verify(descriptor, &sig, true).is_ok() {
            return Ok(());
        }
    }
    Err(VerifyError::BadSignature)
}

pub fn parse_descriptor(bytes: &[u8]) -> Result<ReleaseDescriptor, VerifyError> {
    let d: ReleaseDescriptor =
        serde_json::from_slice(bytes).map_err(|_| VerifyError::BadDescriptor)?;
    let sha_ok = d.sha256.len() == 64
        && d.sha256
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
    if !is_valid_version(&d.version)
        || !sha_ok
        || d.size == 0
        || d.size > MAX_INSTALLER_BYTES
        || d.file.is_empty()
        || d.file.contains('/')
        || d.file.contains('\\')
    {
        return Err(VerifyError::BadDescriptor);
    }
    Ok(d)
}

/// Подпись, разбор и сверка полей цели с подписанным дескриптором.
pub fn check_target_consistency(
    target: &UpdateTarget,
    keys: &[&str],
) -> Result<ReleaseDescriptor, VerifyError> {
    verify_descriptor(keys, target.descriptor.as_bytes(), &target.signature)?;
    let d = parse_descriptor(target.descriptor.as_bytes())?;
    if d.version != target.version || d.sha256 != target.sha256 || d.size != target.size {
        return Err(VerifyError::BadDescriptor);
    }
    Ok(d)
}

#[cfg(test)]
mod state_tests {
    use super::*;

    #[test]
    fn update_state_whitelist() {
        for ok in ["downloading", "downloaded", "installing", "error"] {
            assert!(is_valid_update_state(ok), "{ok}");
        }
        for bad in ["", "Error", " error", "done", "downloading "] {
            assert!(!is_valid_update_state(bad), "{bad:?}");
        }
    }

    #[test]
    fn update_reason_whitelist() {
        for ok in ["download", "signature", "install"] {
            assert!(is_valid_update_reason(ok), "{ok}");
        }
        for bad in ["", "Install", "other", "install "] {
            assert!(!is_valid_update_reason(bad), "{bad:?}");
        }
    }

    #[test]
    fn frame_names() {
        assert_eq!(FRAME_UPDATE_HINT, "update_hint");
        assert_eq!(FRAME_UPDATE_NOW, "update_now");
        assert_eq!(FRAME_CLIENT_STATE, "client_state");
    }
}
