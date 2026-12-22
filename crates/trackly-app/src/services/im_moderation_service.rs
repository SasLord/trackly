//! Модерация чата (Фаза 52): единственный путь чтения чужих бесед; членство
//! обходится только здесь. Каркас: логика добавляется планами 03 и далее.

use std::sync::Arc;

use trackly_infra::db::{pools::ReaderPool, writer_worker::WriterHandle};

pub struct ImModerationService {
    pub writer: Arc<WriterHandle>,
    pub readers: Arc<ReaderPool>,
}

impl ImModerationService {
    pub fn new(writer: Arc<WriterHandle>, readers: Arc<ReaderPool>) -> Self {
        Self { writer, readers }
    }
}
