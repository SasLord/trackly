//! Клиентское ядро обновления Link (D-04, D-06, D-07, D-10): проверка подписи, загрузка по пину,
//! тихая установка, определение простоя. Оркестрация (когда проверять и ставить) живёт в `checker`. В текстах ошибок и логов только версии (UPD-05).

pub mod checker;
pub mod download;
pub mod idle;
pub mod install;
pub mod status;
pub mod verify;

pub use checker::{
    spawn_if_supported, HttpUpdateSource, Jitter, RandomJitter, UpdateChecker, UpdateSource,
    UpdateTimings,
};
pub use download::{
    clean_updates_dir, download_installer, DOWNLOAD_TOTAL_TIMEOUT, IDLE_READ_TIMEOUT,
};
pub use idle::{
    is_idle, login_window_untouched, state_blocks_install, BusyGuard, BusyToken, FormActivity,
    IdleProbe, TauriIdleProbe, FORM_ACTIVITY_TTL,
};
pub use install::{install_when_ready, Installer, INSTALLER_ARGS};
pub use status::{reason_for_download_error, UpdateReasonKind, UpdateStateKind, UpdateStatus};
pub use verify::{verify_file, verify_target};

use crate::http_client::HttpError;
use link_proto::VerifyError;

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum UpdateError {
    #[error("сеть: {0}")]
    Http(#[from] HttpError),
    #[error("подпись или описание сборки не прошли проверку: {0}")]
    Verify(#[from] VerifyError),
    #[error("контрольная сумма скачанного файла не совпала")]
    HashMismatch,
    #[error("размер файла превысил заявленный")]
    SizeExceeded,
    #[error("ошибка файловой операции: {0}")]
    Io(String),
    #[error("автоматическая установка на этой системе не поддерживается")]
    Unsupported,
    #[error("приложение занято")]
    Busy,
}

impl From<std::io::Error> for UpdateError {
    fn from(e: std::io::Error) -> Self {
        UpdateError::Io(e.kind().to_string())
    }
}
