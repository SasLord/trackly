//! DTO аватарок (Phase 55.3), общие для команд Tauri и axum.
//!
//! `version` — ключ текущего фото, он же часть адреса картинки. `None` — фото нет.
//! `reject_code` — отказ, который интерфейс показывает текстом; чужое фото без
//! права на него — это `AppError::Forbidden`, а не код.

use serde::{Deserialize, Serialize};
use specta::Type;
use trackly_core::error::AppError;

use crate::services::avatar_media::CropParams;

/// Параметры загрузки фото: строка запроса HTTP и она же в заголовке
/// `x-avatar-params` команды Tauri. Файл идёт телом.
#[derive(Debug, Clone, PartialEq)]
pub struct AvatarUploadParams {
    /// `None` — своё фото.
    pub user_id: Option<i64>,
    pub crop: CropParams,
    /// Размеры фото, которое видел пользователь.
    pub view: Option<(u32, u32)>,
}

impl AvatarUploadParams {
    /// `user_id=&cx=&cy=&size=&rotation=&view_w=&view_h=`. Пустой `user_id` равен
    /// отсутствию; `view_w` и `view_h` приходят только вместе. Неизвестный и
    /// повторный ключ — ошибка. Все значения числовые, процентных кодов в них нет.
    pub fn parse(query: &str) -> Result<Self, AppError> {
        const KEYS: [&str; 7] = [
            "user_id", "cx", "cy", "size", "rotation", "view_w", "view_h",
        ];
        let mut values: [Option<&str>; KEYS.len()] = [None; KEYS.len()];
        for pair in query.split('&').filter(|p| !p.is_empty()) {
            let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
            let slot = KEYS
                .iter()
                .position(|k| *k == key)
                .ok_or_else(|| invalid_param("params"))?;
            if values[slot].replace(value).is_some() {
                return Err(invalid_param(KEYS[slot]));
            }
        }
        let [user_id, cx, cy, size, rotation, view_w, view_h] =
            values.map(|v| v.filter(|v| !v.is_empty()));
        let fraction = |value: Option<&str>, key: &str| {
            required::<f64>(value, key)
                .and_then(|v| v.is_finite().then_some(v).ok_or_else(|| invalid_param(key)))
        };
        Ok(Self {
            user_id: optional(user_id, "user_id")?,
            crop: CropParams {
                cx: fraction(cx, "cx")?,
                cy: fraction(cy, "cy")?,
                size: fraction(size, "size")?,
                rotation: required(rotation, "rotation")?,
            },
            view: match (optional(view_w, "view_w")?, optional(view_h, "view_h")?) {
                (Some(w), Some(h)) => Some((w, h)),
                (None, None) => None,
                _ => return Err(invalid_param("view_w")),
            },
        })
    }
}

fn invalid_param(key: &str) -> AppError {
    AppError::Validation {
        field: key.to_string(),
        message: "Некорректный параметр загрузки фото".to_string(),
    }
}

fn optional<T: std::str::FromStr>(value: Option<&str>, key: &str) -> Result<Option<T>, AppError> {
    value
        .map(|v| v.parse().map_err(|_| invalid_param(key)))
        .transpose()
}

fn required<T: std::str::FromStr>(value: Option<&str>, key: &str) -> Result<T, AppError> {
    optional(value, key)?.ok_or_else(|| invalid_param(key))
}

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

#[cfg(test)]
mod tests {
    use super::*;

    const FULL: &str = "user_id=7&cx=0.5&cy=0.25&size=0.8&rotation=90&view_w=480&view_h=320";

    #[test]
    fn upload_params_are_parsed() {
        let crop = CropParams {
            cx: 0.5,
            cy: 0.25,
            size: 0.8,
            rotation: 90,
        };
        assert_eq!(
            AvatarUploadParams::parse(FULL).unwrap(),
            AvatarUploadParams {
                user_id: Some(7),
                crop,
                view: Some((480, 320)),
            }
        );
        for own in [
            "cx=0.5&cy=0.25&size=0.8&rotation=90",
            "user_id=&cx=0.5&cy=0.25&size=0.8&rotation=90&view_w=&view_h=",
        ] {
            assert_eq!(
                AvatarUploadParams::parse(own).unwrap(),
                AvatarUploadParams {
                    user_id: None,
                    crop,
                    view: None,
                }
            );
        }
    }

    #[test]
    fn broken_upload_params_are_rejected() {
        for bad in [
            String::new(),
            FULL.replace("cx=0.5&", ""),
            FULL.replace("cx=0.5", "cx=NaN"),
            FULL.replace("cy=0.25", "cy=inf"),
            FULL.replace("size=0.8", "size=много"),
            FULL.replace("rotation=90", "rotation=-90"),
            FULL.replace("user_id=7", "user_id=7x"),
            FULL.replace("&view_h=320", ""),
            FULL.replace("view_w=480", "view_w=-1"),
            format!("{FULL}&cx=0.1"),
            format!("{FULL}&extra=1"),
        ] {
            assert!(
                matches!(
                    AvatarUploadParams::parse(&bad),
                    Err(AppError::Validation { .. })
                ),
                "{bad:?}"
            );
        }
    }
}
