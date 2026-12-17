//! DTO админки раздела «Link» (Phase 44-16, D-05/D-12/D-13).
//!
//! Сами коды-приглашения и хэши секретов в DTO списков НЕ попадают (T-44-61):
//! код возвращается один раз — в [`InviteIssuedDto`] при выпуске.

use serde::{Deserialize, Serialize};
use specta::Type;

/// Допустимые сроки действия кода, часы (UI-SPEC §8.4).
pub const INVITE_TTL_HOURS: [i32; 3] = [1, 24, 168];

/// Запрос на выпуск кода-приглашения.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CreateInviteRequest {
    /// Адрес сервера для клиента. Пустая строка — адрес по умолчанию из сети сервера.
    pub host: String,
    /// Срок действия: 1, 24 или 168 часов.
    pub ttl_hours: i32,
}

/// Только что выпущенный код (показывается один раз).
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct InviteIssuedDto {
    #[specta(type = i32)]
    pub id: i64,
    pub code: String,
    #[specta(type = i32)]
    pub expires_at: i64,
    pub host: String,
}

/// Строка списка кодов (без самого кода).
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct InviteRowDto {
    #[specta(type = i32)]
    pub id: i64,
    #[specta(type = i32)]
    pub created_at: i64,
    pub created_by_full_name: String,
    #[specta(type = i32)]
    pub expires_at: i64,
    /// `active` | `used` | `expired` | `revoked`.
    pub status: String,
    pub used_by_hostname: Option<String>,
    /// Компьютер, выданный по коду (для запрета из строки кода).
    pub used_by_device_id: Option<String>,
}

/// Активный вход Link.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LinkLoginRowDto {
    #[specta(type = i32)]
    pub login_id: i64,
    #[specta(type = i32)]
    pub user_id: i64,
    pub full_name: String,
    pub login: String,
    pub hostname: String,
    /// `sso` | `password`.
    pub method: String,
    #[specta(type = i32)]
    pub created_at: i64,
}

/// Запрещённый компьютер.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct BannedDeviceDto {
    pub device_id: String,
    pub hostname: String,
    pub last_user_full_name: Option<String>,
    #[specta(type = i32)]
    pub revoked_at: i64,
}

/// Строка реестра всех компьютеров Link (без секретов и IP).
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LinkDeviceRowDto {
    pub device_id: String,
    pub hostname: String,
    pub os: String,
    pub arch: String,
    pub client_version: String,
    pub last_user_full_name: Option<String>,
    #[specta(type = i32)]
    pub first_seen_at: i64,
    #[specta(type = Option<i32>)]
    pub last_seen_at: Option<i64>,
    #[specta(type = Option<i32>)]
    pub enrolled_via_invite_id: Option<i64>,
    pub has_active_login: bool,
    pub banned: bool,
    #[specta(type = Option<i32>)]
    pub revoked_at: Option<i64>,
    /// "stable" | "test"; None для не-Windows.
    pub channel: Option<String>,
    /// "device" | "user"; None — назначения нет или не-Windows.
    pub channel_source: Option<String>,
    /// Целевая версия; None — сборки нет или не-Windows.
    pub target_version: Option<String>,
    /// Есть живое соединение канала (заполняется присутствием хаба).
    pub online: bool,
    pub update_state: Option<String>,
    pub update_reason: Option<String>,
    pub update_build: Option<String>,
    #[specta(type = Option<i32>)]
    pub update_state_at: Option<i64>,
    #[specta(type = Option<i32>)]
    pub last_check_at: Option<i64>,
    /// Запрошено «Обновить сейчас», клиент ещё не ответил.
    pub update_now_pending: bool,
    /// Код причины недоступности «Обновить сейчас»; None — доступно.
    pub update_now_block: Option<String>,
    /// Скрыт администратором из списка.
    pub hidden: bool,
    /// Более старая запись с тем же именем компьютера (кандидат на удаление).
    pub stale: bool,
}

/// Счётчик активных входов пользователя (карточка пользователя).
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct UserLinkStatusDto {
    #[specta(type = i32)]
    pub active_logins: i64,
}

/// Итог массового отзыва.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RevokeResultDto {
    pub revoked: i32,
}

/// Итог «Обновить сейчас» (D-05): `delivered` — сигнал ушёл на живое соединение.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct UpdateNowResultDto {
    pub delivered: bool,
}

/// Итог массового обновления отстающих (D-08).
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct UpdateLaggingResultDto {
    pub signaled: i32,
    pub queued: i32,
    pub skipped: i32,
}

/// Итог удаления компьютеров (D-16).
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DeleteDevicesResultDto {
    pub deleted: i32,
    pub skipped_online: i32,
}

/// Сборка Link в списке админки (Phase 45, UPD-02).
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LinkBuildDto {
    #[specta(type = i32)]
    pub id: i64,
    pub version: String,
    pub sha256: String,
    #[specta(type = i32)]
    pub size: i64,
    pub file_name: String,
    #[specta(type = i32)]
    pub uploaded_at: i64,
    pub uploaded_by_name: Option<String>,
    pub is_stable: bool,
    pub is_test: bool,
}

/// Участник тестового канала: компьютер или пользователь (Phase 45, D-14).
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LinkTestMemberDto {
    /// `device` или `user`.
    pub kind: String,
    pub subject_id: String,
    pub display_name: String,
    /// Логин пользователя или последний пользователь компьютера.
    pub secondary: Option<String>,
    #[specta(type = i32)]
    pub added_at: i64,
}

/// Результат загрузки сборки (Phase 45-12): `created = false` — та же сборка
/// уже была загружена (идемпотентный повтор); `replaced = true` — та же версия
/// с другим содержимым заменила прежний установщик.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LinkBuildUploadDto {
    pub build: LinkBuildDto,
    pub created: bool,
    /// Версия уже была загружена с другим содержимым: установщик заменён.
    pub replaced: bool,
}
