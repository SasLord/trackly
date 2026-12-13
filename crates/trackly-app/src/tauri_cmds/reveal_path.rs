//! Phase 49 G-11 (десктоп): показать сетевую папку/файл в Проводнике (Windows)
//! или Finder (macOS, подключённая шара). Файл НЕ запускается.
//!
//! Команда десктопная по смыслу: HTTP-маршрута нет (иначе удалённый клиент
//! заставил бы сервер открыть путь на машине сервера). Данных приложения не
//! читает и не пишет, идентичность не нужна (как `notify_desktop`).
//! Весь разбор и форма запуска — в `trackly-reveal`; здесь тонкий адаптер.
//! В журнал попадает только вид ошибки, но не адрес (имя сервера, NTLM).

use trackly_core::error::AppError;
use trackly_reveal::RevealError;

/// Отображение ошибки крейта в `AppError`; тексты не содержат адрес.
pub fn map_reveal_error(e: RevealError) -> AppError {
    match e {
        RevealError::Invalid => AppError::Validation {
            field: "path".into(),
            message: "Недопустимый сетевой путь".into(),
        },
        RevealError::Unsupported => AppError::Validation {
            field: "path".into(),
            message: "Открытие сетевых путей поддерживается только в Windows и macOS".into(),
        },
        RevealError::NotMounted => AppError::Validation {
            field: "path".into(),
            message: "Общая папка не подключена. Подключите её в Finder и повторите".into(),
        },
        RevealError::NotFound => AppError::Validation {
            field: "path".into(),
            message: "Файл или папка не найдены в подключённой общей папке".into(),
        },
        RevealError::Failed => AppError::Internal {
            source_chain: "reveal_share_path: не удалось запустить файловый менеджер".into(),
        },
    }
}

/// Показать сетевой путь в файловом менеджере ОС.
#[tauri::command]
#[specta::specta]
pub async fn reveal_share_path(path: String) -> Result<(), AppError> {
    let res = tokio::task::spawn_blocking(move || trackly_reveal::reveal_share_path(&path))
        .await
        .map_err(|e| AppError::Internal {
            source_chain: format!("spawn_blocking reveal_share_path: {e}"),
        })?;
    res.map_err(|e| {
        tracing::warn!(kind = ?e, "reveal_share_path: failed");
        map_reveal_error(e)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mapping_table() {
        for e in [
            RevealError::Invalid,
            RevealError::Unsupported,
            RevealError::NotMounted,
            RevealError::NotFound,
        ] {
            match map_reveal_error(e) {
                AppError::Validation { field, message } => {
                    assert_eq!(field, "path");
                    assert!(!message.contains('\\'));
                }
                other => panic!("ожидалась Validation, получено {other:?}"),
            }
        }
        match map_reveal_error(RevealError::Failed) {
            AppError::Internal { source_chain } => assert!(!source_chain.contains('\\')),
            other => panic!("ожидалась Internal, получено {other:?}"),
        }
    }
}
