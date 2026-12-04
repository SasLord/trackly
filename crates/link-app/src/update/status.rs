//! Состояние обновления, которое устройство сообщает серверу (D-09).
//! Только коды и номер сборки: тексты ошибок и пути наружу не уходят, время штампует сервер.

use link_proto::{
    UPDATE_REASON_DOWNLOAD, UPDATE_REASON_INSTALL, UPDATE_REASON_SIGNATURE,
    UPDATE_STATE_DOWNLOADED, UPDATE_STATE_DOWNLOADING, UPDATE_STATE_ERROR, UPDATE_STATE_INSTALLING,
};

use super::UpdateError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateStateKind {
    Downloading,
    Downloaded,
    Installing,
    Error,
}

impl UpdateStateKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Downloading => UPDATE_STATE_DOWNLOADING,
            Self::Downloaded => UPDATE_STATE_DOWNLOADED,
            Self::Installing => UPDATE_STATE_INSTALLING,
            Self::Error => UPDATE_STATE_ERROR,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateReasonKind {
    Download,
    Signature,
    Install,
}

impl UpdateReasonKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Download => UPDATE_REASON_DOWNLOAD,
            Self::Signature => UPDATE_REASON_SIGNATURE,
            Self::Install => UPDATE_REASON_INSTALL,
        }
    }
}

/// Последнее известное состояние; `state = None` означает «обновления в работе нет».
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct UpdateStatus {
    pub state: Option<UpdateStateKind>,
    pub reason: Option<UpdateReasonKind>,
    pub build: Option<String>,
}

impl UpdateStatus {
    pub fn with_state(state: UpdateStateKind, build: &str) -> Self {
        Self {
            state: Some(state),
            reason: None,
            build: Some(build.to_string()),
        }
    }

    pub fn error(reason: UpdateReasonKind, build: &str) -> Self {
        Self {
            state: Some(UpdateStateKind::Error),
            reason: Some(reason),
            build: Some(build.to_string()),
        }
    }
}

/// Причина ошибки для сервера. Match исчерпывающий: новый вариант `UpdateError` не соберётся.
pub fn reason_for_download_error(e: &UpdateError) -> UpdateReasonKind {
    match e {
        UpdateError::Http(_) => UpdateReasonKind::Download,
        UpdateError::Io(_) => UpdateReasonKind::Download,
        UpdateError::SizeExceeded => UpdateReasonKind::Download,
        UpdateError::Verify(_) => UpdateReasonKind::Signature,
        UpdateError::HashMismatch => UpdateReasonKind::Signature,
        UpdateError::Unsupported => UpdateReasonKind::Install,
        UpdateError::Busy => UpdateReasonKind::Install,
    }
}
