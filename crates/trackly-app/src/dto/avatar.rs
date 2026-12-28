//! DTO аватарок (Phase 55.3), общие для команд Tauri и axum.
//!
//! `version` — ключ текущего фото, он же часть адреса картинки. `None` — фото нет.
//! `reject_code` — отказ, который интерфейс показывает текстом; чужое фото без
//! права на него — это `AppError::Forbidden`, а не код.

use serde::{Deserialize, Serialize};
use specta::Type;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AvatarItemDto {
    #[specta(type = i32)]
    pub user_id: i64,
    /// Растёт при каждом изменении, не сбрасывается: клиент по нему отбрасывает
    /// опоздавшие события.
    #[specta(type = i32)]
    pub rev: i64,
    pub version: Option<String>,
}

/// Версии всех фото, включая стёртые (`version: None`), и права вызывающего.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AvatarSnapshotDto {
    pub items: Vec<AvatarItemDto>,
    /// Может ли вызывающий менять СВОЁ фото (D-05).
    pub can_change: bool,
    pub heic_supported: bool,
    #[specta(type = i32)]
    pub max_bytes: i64,
}

/// Итог сохранения, правки кадра или удаления.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AvatarSaveDto {
    pub reject_code: Option<String>,
    #[specta(type = Option<i32>)]
    pub rev: Option<i64>,
    pub version: Option<String>,
}

/// Кадр стоящего фото. При отказе числа нулевые.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AvatarCropDto {
    pub reject_code: Option<String>,
    pub version: Option<String>,
    pub cx: f64,
    pub cy: f64,
    pub size: f64,
    pub rotation: u16,
}

/// Фото HEIC, переведённое в JPEG для окна кадрирования.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AvatarHeicDto {
    pub reject_code: Option<String>,
    pub jpeg_base64: Option<String>,
}

/// Непоказанное действие Администратора над фото вызывающего (D-20, D-21).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AvatarNoticeDto {
    /// `changed`, `deleted` или `None`.
    pub kind: Option<String>,
}

/// Настройка «Пользователи меняют своё фото» (D-05).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AvatarSettingsDto {
    pub user_change_allowed: bool,
}
