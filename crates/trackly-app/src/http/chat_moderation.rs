//! Маршруты модерации чата `chatmod_*` (Фаза 52). Хендлеры тонкие и появятся
//! в следующих планах; Link-прокси эти имена не пропускает.

use axum::Router;

use crate::context::AppCtx;

pub fn router() -> Router<AppCtx> {
    Router::new()
}
