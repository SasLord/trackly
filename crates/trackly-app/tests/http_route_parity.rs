//! Сквозной гейт «команда Tauri ↔ HTTP-маршрут» (пробел G1 аудита фазы 41).
//!
//! ЗАЧЕМ. Фронтенд (`ui/src/lib/api/client.ts`) — один вызов `apiCall(name, args)`
//! на два транспорта: в десктопе `invoke(name)`, в LAN-браузере
//! `POST /api/v1/<name>`. Имя команды И имя маршрута — одна и та же строка.
//! Поэтому команда без маршрута ломает ровно тот же экран, но только по LAN.
//! Так и случилось со счётчиками «Отчётов»: `reports_get_report_counts`
//! была зарегистрирована в Tauri без маршрута, а `spa_fallback`
//! (`src/http/mod.rs`) отдавал на незарегистрированный `/api/v1/*` сам
//! `index.html` с HTTP 200 и `text/html` — отказ выглядел как успех
//! (исправлено в Фазе 41.7, F17: теперь 404 JSON, см. тест
//! `unknown_api_path_answers_json_404_not_spa`). Дыра прожила с фазы 28 и вскрылась только живой приёмкой фазы 41
//! (маршрут `reports_get_report_counts` добавлен quick 261121-hei, INT-04). Имевшиеся
//! тесты полноты маршрутов (`role_endpoint_matrix.rs`:
//! `group_types_http_route_completeness`, `groups_http_route_completeness`)
//! скоупнуты на `src/http/group_types.rs` и `src/http/groups.rs` и пропуск в
//! любом другом модуле увидеть не могут — это и был источник ложной
//! уверенности.
//!
//! ИСТОЧНИКИ ИСТИНЫ — читаются ОТ ИСХОДНИКОВ при каждом прогоне (никакого
//! вкомпилированного списка ожидаемых имён; урок «инвентарь от репозитория»):
//!
//!   C. Команды Tauri — `collect_commands![...]` в `src/specta_export.rs`.
//!      Это единственная точка регистрации: тот же `Builder` отдаёт и
//!      `invoke_handler` для рантайма, и `ui/src/bindings.ts`. Значит именно
//!      этот список — API-поверхность, которую видит фронтенд.
//!      Сейчас: 186 записей. Почему НЕ `pub async fn build_*` по
//!      `src/tauri_cmds/*.rs` (их 181): это хелперы, а не команды, и
//!      соответствие не один-к-одному — 16 команд идут через
//!      `build_<name>_tauri` (обёртка, разрешающая desktop-identity), ещё
//!      3 (`app_restart`, `auth_logout`, `auth_me`) хелпера не имеют вовсе,
//!      а `build_reports_get_report_counts` был без HTTP-вызывающей
//!      стороны (маршрут добавлен quick 261121-hei). Число 184 из записи UAT (+1 notify_desktop, 41.5-28; +1 reveal_share_path, 49-31) — это и есть `collect_commands!`.
//!
//!   R. HTTP-маршруты — вызовы `.route("/api/v1/<name>", ...)` по
//!      `src/http/*.rs`. Сейчас: 185 вызовов, 183 уникальных пути
//!      (`auth_login` и `auth_status` регистрируются дважды: в
//!      `http/auth.rs::public_router` и отдельными роутерами в
//!      `http/mod.rs`, где к login прикручен rate-limit). Регистрация, а не
//!      любой строковый литерал: литералы ловят ещё и allowlist публичных
//!      путей в `http/mod.rs` и URI внутри `#[cfg(test)]`.
//!
//!   L. Живой роутер — `http::build_router()` на настоящем `AppCtx`. Нужен
//!      потому, что пункты C и R — разбор текста: маршрут, объявленный в
//!      функции-роутере, которую забыли смерджить в `build_router`, пройдёт
//!      проверку R и всё равно не ответит. Пример живого риска:
//!      `http::auth::public_router()` в `build_router` НЕ мерджится.
//!
//! НЕ ВАКУУМЕН. Разбор пустым не бывает незаметно: нижние границы на оба
//! инвентаря (≥150) падают при любой поломке регулярок. Множества
//! расхождений сверяются ТОЧНО с таблицами вердиктов ниже — и лишняя
//! позиция, и исчезнувшая красят гейт. Живой тест сравнивает ответ не с
//! ожидаемым кодом, а с контрольным ответом на заведомо несуществующий путь,
//! поэтому он остался рабочим и после починки `spa_fallback` (F17, Фаза 41.7).
//!
//! Данные в тесте отсутствуют: гейт читает исходники и бьёт по пустым телам.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use axum::body::Body;
use axum::http::Request;
use tower::ServiceExt;

use trackly_app::http::build_router;
use trackly_app::server::rusqlite_session_store::RusqliteSessionStore;

// ---------------------------------------------------------------------------
// Таблицы вердиктов
// ---------------------------------------------------------------------------

struct Verdict {
    name: &'static str,
    /// Почему позиция допустима (или почему она здесь временно).
    reason: &'static str,
}

/// Команды Tauri, у которых HTTP-маршрута НЕТ. Каждая — с вердиктом.
/// Множество сверяется точно: новая команда без маршрута красит гейт.
const CMD_WITHOUT_ROUTE: &[Verdict] = &[
    Verdict {
        name: "notify_desktop",
        // Phase 41.5 gap R2-1: данных не читает и не пишет, identity не нужна.
        reason: "десктопная по смыслу (уведомление ОС процесса десктопа с обработчиком клика); \
                 в UI вызывается только в ветке isTauri в ui/src/lib/platform/systemNotify.ts \
                 (план 41.5-29), по LAN до вызова не доходит",
    },
    Verdict {
        name: "reveal_share_path",
        // Phase 49 G-11: данных приложения не читает и не пишет.
        reason: "десктопная по смыслу (показать путь в Проводнике процесса десктопа); \
                 в UI вызывается только из хоста чата в ветке isTauri \
                 (ui/src/features/chat/chatHost.ts, план 49-34), по LAN до вызова не доходит; \
                 HTTP-маршрут намеренно отсутствует: иначе удалённый клиент заставил бы \
                 сервер открыть путь на машине сервера",
    },
    Verdict {
        name: "app_restart",
        // Проверено по исходнику UI: единственный вызов —
        // ui/src/features/settings/StorageSettings.svelte:76, внутри
        // proceedWithMove(), после раннего выхода по `isTauri`
        // (строки 50-54: в браузере тост «доступно только в
        // десктоп-приложении» и return). По LAN до вызова не доходит.
        reason: "десктопная по смыслу (перезапуск процесса); в UI закрыта проверкой isTauri \
                 в StorageSettings.svelte:50-54 перед единственным вызовом на строке 76",
    },
    Verdict {
        name: "settings_move_db",
        // Тот же блок: вызов на StorageSettings.svelte:75, за тем же
        // `isTauri`-гардом, плюс нативный диалог @tauri-apps/plugin-dialog,
        // которого в браузере нет в принципе.
        reason: "десктопная по смыслу (перенос файла БД через нативный диалог); в UI закрыта \
                 проверкой isTauri в StorageSettings.svelte:50-54 перед вызовом на строке 75",
    },
    Verdict {
        name: "settings_open_db_folder",
        // quick 261121-heg (INT-10): гард в UI добавлен. Признак `isTauri`
        // вынесен на уровень модуля (StorageSettings.svelte:13), кнопка
        // «Открыть папку с базой данных» обёрнута в `{#if isTauri}` (:105) —
        // в LAN-браузере её нет, — а openFolder() выходит рано по `!isTauri`
        // (:37) до вызова на :39. Открыть каталог можно только на машине
        // сервера, маршрут не нужен.
        reason: "десктопная по смыслу (открыть каталог на машине сервера); в UI закрыта \
                 isTauri: кнопка не рисуется вне Tauri (StorageSettings.svelte:105), \
                 openFolder() выходит рано (:37) до вызова на :39",
    },
    Verdict {
        name: "read_file_bytes",
        // gsd-fast 2026-11-21 (9a62908d): HTTP-маршрут удалён намеренно — без
        // authorize и без сессии он давал любому в LAN читать .csv на сервере.
        // Вызов в UI: DeviceImportCsvModal.svelte openFilePicker() — ранний
        // выход по !isTauri до нативного диалога и до apiCall. Тест
        // fs_helpers_not_exposed_over_http держит отсутствие маршрута.
        reason: "десктопная по смыслу (чтение локального файла, выбранного нативным диалогом); \
                 HTTP-маршрут удалён как дыра безопасности (9a62908d); в UI вызов только за \
                 гардом isTauri в DeviceImportCsvModal.svelte openFilePicker()",
    },
    Verdict {
        name: "write_file_bytes",
        // Тот же коммит. Вызов: DevicesPage.svelte экспорт CSV, внутри
        // `if (isTauri)` после нативного saveDialog; браузер скачивает Blob.
        reason: "десктопная по смыслу (запись в путь из нативного диалога сохранения); \
                 HTTP-маршрут удалён как дыра безопасности (9a62908d); в UI вызов только \
                 внутри ветки isTauri экспорта в DevicesPage.svelte",
    },
    // --- Мёртвая поверхность (INT-11/INT-24, quick 261121-hei) -------------
    // HTTP-маршрут удалён: потребителя нет ни в одном транспорте. Команда Tauri
    // оставлена, чтобы не трогать specta_export.rs / bindings.ts. Освобождение
    // не на веру: тест dead_commands_have_no_ui_consumer краснеет, если в
    // ui/src появится вызов любой из этих команд (CMD_NO_UI_CONSUMER).
    Verdict {
        name: "devices_create",
        reason: "мёртвая поверхность (INT-11/INT-24): в ui/src вызова нет — UI создаёт устройство \
                 через devices_create_single_with_number_check (lib/api/devices.ts); HTTP-маршрут \
                 удалён quick 261121-hei, команда Tauri оставлена ради specta/bindings; появление \
                 потребителя красит dead_commands_have_no_ui_consumer",
    },
    Verdict {
        name: "number_template_contexts_set",
        reason: "мёртвая поверхность (INT-11/INT-24): в ui/src вызова нет — UI только читает \
                 привязку через number_template_contexts_get; HTTP-маршрут удалён quick \
                 261121-hei, команда Tauri оставлена ради specta/bindings; появление потребителя \
                 красит dead_commands_have_no_ui_consumer",
    },
    Verdict {
        name: "users_change_password",
        reason: "мёртвая поверхность (INT-11/INT-24): в ui/src вызова нет — смены своего пароля \
                 в UI нет, админ меняет пароль через users_update с полем password; HTTP-маршрут \
                 удалён quick 261121-hei, команда Tauri оставлена ради specta/bindings; появление \
                 потребителя красит dead_commands_have_no_ui_consumer",
    },
    Verdict {
        name: "server_status",
        reason: "мёртвая поверхность (INT-11/INT-24): в ui/src вызова нет — NetworkSettings берёт \
                 статус из ответа server_toggle; HTTP-маршрут удалён quick 261121-hei, команда \
                 Tauri оставлена ради specta/bindings; появление потребителя красит \
                 dead_commands_have_no_ui_consumer",
    },
    Verdict {
        name: "auth_me",
        reason: "мёртвая поверхность (INT-11/INT-24): в ui/src вызова нет — сессию UI определяет \
                 через auth_status (App.svelte); HTTP-маршрут удалён quick 261121-hei, команда \
                 Tauri оставлена ради specta/bindings; появление потребителя красит \
                 dead_commands_have_no_ui_consumer",
    },
];

/// HTTP-маршруты `/api/v1/*`, которым не соответствует команда Tauri.
/// Обратное направление: ловит мёртвые и только-браузерные маршруты.
const ROUTE_WITHOUT_CMD: &[Verdict] = &[
    Verdict {
        name: "link_enroll",
        reason: "только HTTP: транспорт Link (клиент Tauri-приложения Link ходит по HTTP; у десктопа Trackly нет такой команды), http/link.rs::router",
    },
    Verdict {
        name: "link_auth_login",
        reason: "только HTTP: транспорт Link (клиент Tauri-приложения Link ходит по HTTP; у десктопа Trackly нет такой команды), http/link.rs::router",
    },
    Verdict {
        name: "link_auth_sso",
        reason: "только HTTP: транспорт Link (клиент Tauri-приложения Link ходит по HTTP; у десктопа Trackly нет такой команды), http/link.rs::router",
    },
    Verdict {
        name: "link_resume",
        reason: "только HTTP: транспорт Link (клиент Tauri-приложения Link ходит по HTTP; у десктопа Trackly нет такой команды), http/link.rs::router",
    },
    Verdict {
        name: "link_device_status",
        reason: "только HTTP: транспорт Link (клиент Tauri-приложения Link ходит по HTTP; у десктопа Trackly нет такой команды), http/link.rs::router",
    },
    Verdict {
        name: "link_update_check",
        reason: "только HTTP: транспорт Link (клиент Tauri-приложения Link ходит по HTTP; у десктопа Trackly нет такой команды), http/link.rs::router",
    },
    Verdict {
        name: "link_device_ws",
        reason: "только HTTP: транспорт Link (WS связи устройства; у десктопа Trackly нет такой команды), http/link.rs::router",
    },
    Verdict {
        name: "link_update_download",
        reason: "только HTTP: транспорт Link (клиент Tauri-приложения Link ходит по HTTP; у десктопа Trackly нет такой команды), http/link.rs::router",
    },
    Verdict {
        name: "link_logout",
        reason: "только HTTP: транспорт Link (клиент Tauri-приложения Link ходит по HTTP; у десктопа Trackly нет такой команды), http/link.rs::router",
    },
    Verdict {
        name: "auth_ad_sso",
        reason: "только браузерный транспорт: SPNEGO/Kerberos-негоциация делается самим \
                 браузером через GET (http/sso.rs::router), командой invoke не выражается — \
                 вызывается напрямую fetch'ем (ui/src/lib/api/adSso.ts:53, LoginPage.svelte:55)",
    },
    Verdict {
        name: "ws",
        reason: "WebSocket-upgrade для режима сервера (http/ws.rs), method any(); в десктопе \
                 инвалидация идёт внутрипроцессными событиями, команды Tauri здесь нет",
    },
    Verdict {
        name: "attachments/{id}/file",
        reason: "Tauri отдаёт файл вложения через URI-схему trackly-att (attachments_protocol.rs); \
                 команды invoke нет. Оба транспорта идут через AttachmentService::open_for_read",
    },
    Verdict {
        name: "attachments/{id}/thumb",
        reason: "Tauri отдаёт миниатюру вложения через URI-схему trackly-att (attachments_protocol.rs); \
                 команды invoke нет. Оба транспорта идут через AttachmentService::open_for_read",
    },
    Verdict {
        name: "im_send",
        reason: "только браузерный/Link-транспорт ядра IM (Фаза 43): в десктопе Trackly чат скрыт, \
                 у системного администратора нет личности мессенджера; команды Tauri нет, \
                 маршрут потребляют Link (Фаза 44) и SPA (Фаза 48); доступ по членству в беседе",
    },
    Verdict {
        name: "im_sync",
        reason: "только браузерный/Link-транспорт ядра IM (Фаза 43): в десктопе Trackly чат скрыт, \
                 у системного администратора нет личности мессенджера; команды Tauri нет, \
                 маршрут потребляют Link (Фаза 44) и SPA (Фаза 48); курсорная выдача по членству",
    },
    Verdict {
        name: "im_people_search",
        reason: "только браузерный/Link-транспорт серверной модели IM (Фаза 47): в десктопе Trackly \
                 чат скрыт, команды Tauri нет; поиск людей для беседы (только userId и ФИО); доступ по членству и роли в беседе",
    },
    Verdict {
        name: "im_open_dialog",
        reason: "только браузерный/Link-транспорт серверной модели IM (Фаза 47): в десктопе Trackly \
                 чат скрыт, команды Tauri нет; открытие диалога 1:1, идемпотентно по dialog_key; доступ по членству и роли в беседе",
    },
    Verdict {
        name: "im_room_create",
        reason: "только браузерный/Link-транспорт серверной модели IM (Фаза 47): в десктопе Trackly \
                 чат скрыт, команды Tauri нет; создание комнаты; доступ по членству и роли в беседе",
    },
    Verdict {
        name: "im_everyone_overview",
        reason: "только браузерный/Link-транспорт серверной модели IM (Фаза 55.1): в десктопе Trackly \
                 чат скрыт, команды Tauri нет; число «всех» и комнаты, из которых вышел сам вызывающий",
    },
    Verdict {
        name: "im_members_add",
        reason: "только браузерный/Link-транспорт серверной модели IM (Фаза 47): в десктопе Trackly \
                 чат скрыт, команды Tauri нет; добавление и возврат участников Автором; доступ по членству и роли в беседе",
    },
    Verdict {
        name: "im_member_remove",
        reason: "только браузерный/Link-транспорт серверной модели IM (Фаза 47): в десктопе Trackly \
                 чат скрыт, команды Tauri нет; исключение участника Автором; доступ по членству и роли в беседе",
    },
    Verdict {
        name: "im_leave",
        reason: "только браузерный/Link-транспорт серверной модели IM (Фаза 47): в десктопе Trackly \
                 чат скрыт, команды Tauri нет; выход участника из комнаты; доступ по членству и роли в беседе",
    },
    Verdict {
        name: "im_room_return",
        reason: "только браузерный/Link-транспорт серверной модели IM (Фаза 55.1): в десктопе Trackly \
                 чат скрыт, команды Tauri нет; возврат в комнату «для всех», из которой вышел сам вызывающий",
    },
    Verdict {
        name: "im_room_open_to_all",
        reason: "только браузерный/Link-транспорт серверной модели IM (Фаза 55.1): в десктопе Trackly \
                 чат скрыт, команды Tauri нет; открытие комнаты для всех Автором или участником-администратором",
    },
    Verdict {
        name: "im_transfer_author",
        reason: "только браузерный/Link-транспорт серверной модели IM (Фаза 47): в десктопе Trackly \
                 чат скрыт, команды Tauri нет; ручная передача роли Автора; доступ по членству и роли в беседе",
    },
    Verdict {
        name: "im_members_list",
        reason: "только браузерный/Link-транспорт серверной модели IM (Фаза 47): в десктопе Trackly \
                 чат скрыт, команды Tauri нет; состав комнаты; доступ по членству и роли в беседе",
    },
    Verdict {
        name: "im_pin",
        reason: "только браузерный/Link-транспорт серверной модели IM (Фаза 47): в десктопе Trackly \
                 чат скрыт, команды Tauri нет; личное закрепление беседы (до 10); доступ по членству и роли в беседе",
    },
    Verdict {
        name: "im_mark_read",
        reason: "только браузерный/Link-транспорт серверной модели IM (Фаза 48): в десктопе Trackly \
                 чат скрыт, команды Tauri нет; отметка прочтения (курсор монотонен); доступ по членству и роли в беседе",
    },
    Verdict {
        name: "im_reactions_unread",
        reason: "только браузерный/Link-транспорт серверной модели IM (Фаза 51): в десктопе Trackly \
                 чат скрыт, команды Tauri нет; непрочитанные реакции на сообщения самого вызывающего; доступ по сессии, чужих строк нет",
    },
    Verdict {
        name: "im_reactions_seen",
        reason: "только браузерный/Link-транспорт серверной модели IM (Фаза 51): в десктопе Trackly \
                 чат скрыт, команды Tauri нет; реакции просмотрены, стираются только строки вызывающего; доступ по членству в беседе",
    },
    Verdict {
        name: "im_mentions_seen",
        reason: "только браузерный/Link-транспорт серверной модели IM (Фаза 52): в десктопе Trackly \
                 чат скрыт, команды Tauri нет; упоминания от правок просмотрены, стираются только строки вызывающего; доступ по членству в беседе",
    },
    Verdict {
        name: "im_mention_notices",
        reason: "только браузерный/Link-транспорт серверной модели IM (Фаза 55.1): в десктопе Trackly \
                 чат скрыт, команды Tauri нет; пометки об отсутствующих только в сообщениях самого вызывающего; доступ по членству в беседе",
    },
    Verdict {
        name: "im_mention_notice_hide",
        reason: "только браузерный/Link-транспорт серверной модели IM (Фаза 55.1): в десктопе Trackly \
                 чат скрыт, команды Tauri нет; скрытие пометки своего сообщения; доступ по членству и авторству",
    },
    Verdict {
        name: "im_history",
        reason: "только браузерный/Link-транспорт серверной модели IM (Фаза 48): в десктопе Trackly \
                 чат скрыт, команды Tauri нет; страница истории беседы; доступ по членству и роли в беседе",
    },
    Verdict {
        name: "im_draft_put",
        reason: "только браузерный/Link-транспорт серверной модели IM (Фаза 48): в десктопе Trackly \
                 чат скрыт, команды Tauri нет; серверный черновик, доступен только владельцу",
    },
    Verdict {
        name: "im_draft_list",
        reason: "только браузерный/Link-транспорт серверной модели IM (Фаза 48): в десктопе Trackly \
                 чат скрыт, команды Tauri нет; список черновиков, доступен только владельцу",
    },
    Verdict {
        name: "im_hide",
        reason: "только браузерный/Link-транспорт серверной модели IM (Фаза 48): в десктопе Trackly \
                 чат скрыт, команды Tauri нет; «Убрать из списка» для вышедшего участника; доступ по членству",
    },
    Verdict {
        name: "im_mute",
        reason: "только браузерный/Link-транспорт серверной модели IM (Фаза 51, D-01): в десктопе Trackly \
                 чат скрыт, команды Tauri нет; заглушение беседы самим участником; пишется только строка вызывающего",
    },
    Verdict {
        name: "link_prefs_get",
        reason: "только браузерный/Link-транспорт серверной модели IM (Фаза 48): в десктопе Trackly \
                 чат скрыт, команды Tauri нет; оформление Link/чата текущего пользователя; только своя строка",
    },
    Verdict {
        name: "im_emoji_recent_list",
        reason: "только браузерный/Link-транспорт серверной модели IM (Фаза 49, D-18): в десктопе Trackly \
                 чат скрыт, команды Tauri нет; «часто используемые» эмодзи текущего пользователя; только своя строка",
    },
    Verdict {
        name: "im_presence_snapshot",
        reason: "только браузерный/Link-транспорт серверной модели IM (Фаза 55.2, ONL-01): в десктопе Trackly \
                 чат скрыт, команды Tauri нет; снимок присутствия (userId и состояние) только вошедшим",
    },
    Verdict {
        name: "im_typing",
        reason: "только браузерный/Link-транспорт серверной модели IM (Фаза 55.2, ONL-02): в десктопе Trackly \
                 чат скрыт, команды Tauri нет; сигнал набора без записи в БД, получатели - по доступу к беседе",
    },
    Verdict {
        name: "im_delete",
        reason: "только браузерный/Link-транспорт серверной модели IM (Фаза 50, MOP-02): в десктопе Trackly \
                 чат скрыт, команды Tauri нет; удаление своего сообщения; автор, членство и право записи проверяются в писателе",
    },
    Verdict {
        name: "im_message_pin",
        reason: "только браузерный/Link-транспорт серверной модели IM (Фаза 50, MOP-07): в десктопе Trackly \
                 чат скрыт, команды Tauri нет; закрепление сообщения беседы; Автор или администратор-участник, членство, окно видимости и право записи проверяются в писателе",
    },
    Verdict {
        name: "im_react",
        reason: "только браузерный/Link-транспорт серверной модели IM (Фаза 50, MOP-03): в десктопе Trackly \
                 чат скрыт, команды Tauri нет; реакция текущего пользователя; членство, окно видимости и право записи проверяются в писателе",
    },
    Verdict {
        name: "im_edit",
        reason: "только браузерный/Link-транспорт серверной модели IM (Фаза 50, MOP-01): в десктопе Trackly \
                 чат скрыт, команды Tauri нет; правка своего сообщения; автор, членство и право записи проверяются в писателе",
    },
    Verdict {
        name: "im_emoji_use",
        reason: "только браузерный/Link-транспорт серверной модели IM (Фаза 49, D-18): в десктопе Trackly \
                 чат скрыт, команды Tauri нет; учёт использования эмодзи; только своя строка, userId в теле нет",
    },
    Verdict {
        name: "im_message_info",
        reason: "только браузерный/Link-транспорт серверной модели IM (Фаза 50, MOP-05): в десктопе Trackly \
                 чат скрыт, команды Tauri нет; информация о сообщении (прочитавшие, непрочитавшие, реакции); чтение по окну видимости вызывающего, нечлен и удалённое - NotFound",
    },
    Verdict {
        name: "im_search",
        reason: "только браузерный/Link-транспорт серверной модели IM (Фаза 50, MOP-08): в десктопе Trackly \
                 чат скрыт, команды Tauri нет; поиск по сообщениям, членство и окно видимости вызывающего входят в SQL, удалённое не ищется",
    },
    Verdict {
        name: "im_forward",
        reason: "только браузерный/Link-транспорт серверной модели IM (Фаза 50, MOP-06): в десктопе Trackly \
                 чат скрыт, команды Tauri нет; пересылка сообщения в беседы; членство в источнике, право записи в каждой цели и окно видимости проверяются в писателе",
    },
    Verdict {
        name: "link_prefs_set",
        reason: "только браузерный/Link-транспорт серверной модели IM (Фаза 48): в десктопе Trackly \
                 чат скрыт, команды Tauri нет; запись оформления Link/чата; только своя строка, userId в теле нет",
    },
    Verdict {
        name: "im_list",
        reason: "только браузерный/Link-транспорт серверной модели IM (Фаза 47): в десктопе Trackly \
                 чат скрыт, команды Tauri нет; список бесед со сводкой, закреплённые первыми; доступ по членству и роли в беседе",
    },
    Verdict {
        name: "attachments_upload",
        reason: "команда attachments_upload есть в Tauri, но это обычная #[tauri::command] без specta \
                 (tauri::ipc::Request не реализует specta::Type), её диспетчеризует main.rs перед \
                 specta-обработчиком, поэтому в collect_commands! её нет; HTTP — multipart",
    },
    Verdict {
        name: "avatar_upload",
        reason: "команда avatar_upload есть в Tauri (Фаза 55.3), но это обычная #[tauri::command] без \
                 specta (tauri::ipc::Request), её диспетчеризует main.rs; HTTP — multipart. Оба \
                 транспорта идут через build_avatar_upload_begin и build_avatar_upload_finish",
    },
    Verdict {
        name: "avatar_heic_convert",
        reason: "команда avatar_heic_convert есть в Tauri (Фаза 55.3), но это обычная #[tauri::command] \
                 без specta (tauri::ipc::Request), её диспетчеризует main.rs; HTTP — multipart",
    },
    Verdict {
        name: "avatars/{user_id}/{key}/{kind}",
        reason: "Tauri отдаёт аватарку через URI-схему trackly-att (attachments_protocol.rs); \
                 команды invoke нет. Оба транспорта идут через read_avatar",
    },
    Verdict {
        name: "link_builds_upload",
        reason: "команда link_builds_upload есть в Tauri (Фаза 45-12), но это обычная \
                 #[tauri::command] без specta (tauri::ipc::Request), её диспетчеризует main.rs; \
                 HTTP — потоковое бинарное тело в кадре link_build_frame",
    },
    Verdict {
        name: "link_builds_download",
        reason: "команда link_builds_download есть в Tauri (Фаза 45-12), но возвращает \
                 tauri::ipc::Response без specta, её диспетчеризует main.rs; HTTP — ServeFile \
                 с заголовками вложения",
    },
];

/// Нижние границы: защита от «регулярка перестала совпадать → инвентарь пуст
/// → гейт зелёный». Намеренно сильно ниже фактических 184/183.
const MIN_COMMANDS: usize = 150;
const MIN_ROUTES: usize = 150;
/// Нижняя граница на число просканированных файлов в каждом каталоге.
const MIN_SOURCE_FILES: usize = 15;

fn names(list: &[Verdict]) -> BTreeSet<String> {
    list.iter().map(|v| v.name.to_string()).collect()
}

// ---------------------------------------------------------------------------
// Инвентари ОТ ИСХОДНИКОВ
// ---------------------------------------------------------------------------

fn crate_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// Все `.rs` в каталоге (без рекурсии — подкаталогов в `src/http` и
/// `src/tauri_cmds` нет; появятся — упадёт нижняя граница инвентаря).
fn read_rs_dir(rel: &str) -> Vec<(String, String)> {
    let dir: PathBuf = crate_root().join(rel);
    let mut out = Vec::new();
    let entries = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("не читается каталог {}: {e}", dir.display()));
    for entry in entries {
        let path = entry.expect("dir entry").path();
        if path.extension().and_then(|e| e.to_str()) == Some("rs") {
            let src = std::fs::read_to_string(&path)
                .unwrap_or_else(|e| panic!("не читается {}: {e}", path.display()));
            let label = format!(
                "{rel}/{}",
                path.file_name().and_then(|n| n.to_str()).unwrap_or("?")
            );
            out.push((label, src));
        }
    }
    assert!(
        out.len() >= MIN_SOURCE_FILES,
        "в {} найдено {} .rs-файлов, ожидалось минимум {} — разбор инвентаря сломан, \
         гейт нельзя считать пройденным",
        dir.display(),
        out.len(),
        MIN_SOURCE_FILES
    );
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

/// C: команды Tauri из `collect_commands![...]` в `src/specta_export.rs`.
fn tauri_commands() -> BTreeSet<String> {
    let path: PathBuf = crate_root().join("src/specta_export.rs");
    let src = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("не читается {}: {e}", path.display()));

    // Срез строго внутри макроса: иначе упоминание пути в doc-комментарии
    // где-то ещё в файле попало бы в инвентарь.
    let start = src
        .find("collect_commands![")
        .unwrap_or_else(|| panic!("в {} нет collect_commands![", path.display()));
    let rest = &src[start..];
    let end = rest.find("\n    ])").unwrap_or_else(|| {
        panic!(
            "в {} не найден конец блока collect_commands!",
            path.display()
        )
    });
    let block = &rest[..end];

    let re = regex::Regex::new(r"crate::tauri_cmds::(\w+)::(\w+)").expect("regex");
    let cmds: BTreeSet<String> = re.captures_iter(block).map(|c| c[2].to_string()).collect();

    // Разбор обязан быть исчерпывающим: каждая непустая не-комментарий
    // строка блока должна быть распознанной записью команды.
    for line in block.lines().skip(1) {
        let t = line.trim();
        if t.is_empty() || t.starts_with("//") {
            continue;
        }
        assert!(
            t.starts_with("crate::tauri_cmds::"),
            "строка внутри collect_commands! не разобрана как команда: {t:?} — инвентарь \
             команд неполон, гейт нельзя считать пройденным"
        );
    }

    assert!(
        cmds.len() >= MIN_COMMANDS,
        "из collect_commands! извлечено всего {} команд (минимум {}) — разбор сломан",
        cmds.len(),
        MIN_COMMANDS
    );
    cmds
}

/// Значение константы пути `link_proto::PATH_*`, на которую ссылается `.route(...)`.
fn link_path_const(name: &str) -> Option<&'static str> {
    use link_proto as p;
    Some(match name {
        "PATH_ENROLL" => p::PATH_ENROLL,
        "PATH_AUTH_LOGIN" => p::PATH_AUTH_LOGIN,
        "PATH_AUTH_SSO" => p::PATH_AUTH_SSO,
        "PATH_RESUME" => p::PATH_RESUME,
        "PATH_LOGOUT" => p::PATH_LOGOUT,
        "PATH_DEVICE_STATUS" => p::PATH_DEVICE_STATUS,
        "PATH_PREFS_GET" => p::PATH_PREFS_GET,
        "PATH_UPDATE_CHECK" => p::PATH_UPDATE_CHECK,
        "PATH_UPDATE_DOWNLOAD" => p::PATH_UPDATE_DOWNLOAD,
        "PATH_DEVICE_WS" => p::PATH_DEVICE_WS,
        _ => return None,
    })
}

/// R: зарегистрированные пути `/api/v1/<name>` по `src/http/*.rs`.
/// `\s*` в регулярке покрывает многострочный `.route(\n "…",\n …)`.
/// Класс `[\w/{}]` ловит и вложенные пути (`attachments/{id}/file`): иначе GET-маршруты
/// вложений были бы невидимы для гейта.
fn http_routes() -> BTreeSet<String> {
    let re = regex::Regex::new(r#"\.route\(\s*"/api/v1/([\w/{}]+)""#).expect("regex");
    // Пути Link (52-23, W-1) заданы константами `link_proto::PATH_*`: имя константы
    // раскрываем в значение, иначе маршруты исчезли бы из инвентаря гейта.
    let re_const = regex::Regex::new(r"\.route\(\s*link_proto::(PATH_\w+)").expect("regex");
    let mut routes = BTreeSet::new();
    let mut raw = 0usize;
    for (_label, src) in read_rs_dir("src/http") {
        for c in re.captures_iter(&src) {
            routes.insert(c[1].to_string());
            raw += 1;
        }
        for c in re_const.captures_iter(&src) {
            let value = link_path_const(&c[1]).unwrap_or_else(|| {
                panic!(
                    "константа link_proto::{} не внесена в link_path_const",
                    &c[1]
                )
            });
            routes.insert(value.trim_start_matches("/api/v1/").to_string());
            raw += 1;
        }
    }
    assert!(
        routes.len() >= MIN_ROUTES,
        "из src/http/*.rs извлечено всего {} маршрутов (минимум {}; сырых совпадений {}) — \
         разбор сломан",
        routes.len(),
        MIN_ROUTES,
        raw
    );
    routes
}

/// Хелперы `pub async fn build_*` в `src/tauri_cmds/*.rs` с указанием файла.
fn tauri_build_helpers() -> Vec<(String, String)> {
    let re = regex::Regex::new(r"pub async fn (build_\w+)").expect("regex");
    let mut out = Vec::new();
    for (label, src) in read_rs_dir("src/tauri_cmds") {
        for c in re.captures_iter(&src) {
            out.push((c[1].to_string(), label.clone()));
        }
    }
    assert!(
        out.len() >= MIN_COMMANDS,
        "в src/tauri_cmds/*.rs найдено всего {} хелперов build_* (минимум {}) — разбор сломан",
        out.len(),
        MIN_COMMANDS
    );
    out
}

fn http_sources_concat() -> String {
    read_rs_dir("src/http")
        .into_iter()
        .map(|(_, s)| s)
        .collect::<Vec<_>>()
        .join("\n")
}

fn fmt_set(set: &BTreeSet<String>) -> String {
    if set.is_empty() {
        "<пусто>".to_string()
    } else {
        set.iter().cloned().collect::<Vec<_>>().join(", ")
    }
}

// ---------------------------------------------------------------------------
// 1. Команда Tauri → HTTP-маршрут (то направление, которое ломает LAN)
// ---------------------------------------------------------------------------

#[test]
fn every_tauri_command_is_reachable_over_http() {
    let cmds = tauri_commands();
    let routes = http_routes();

    let missing: BTreeSet<String> = cmds.difference(&routes).cloned().collect();
    let exempt = names(CMD_WITHOUT_ROUTE);

    let unexpected: BTreeSet<String> = missing.difference(&exempt).cloned().collect();
    assert!(
        unexpected.is_empty(),
        "команды Tauri без HTTP-маршрута /api/v1/<name>, не внесённые в CMD_WITHOUT_ROUTE: {}.\n\
         Фронтенд (ui/src/lib/api/client.ts) по LAN делает POST /api/v1/<имя команды>: без \
         маршрута экран получает 404 вместо данных (до F17, Фаза 41.7, получал index.html с \
         кодом 200 — ровно дефект счётчиков «Отчётов»). Либо добавьте маршрут в src/http/<модуль>.rs, либо внесите позицию в \
         CMD_WITHOUT_ROUTE с вердиктом, почему она десктопная по смыслу.\n\
         Всего команд: {}, маршрутов: {}.",
        fmt_set(&unexpected),
        cmds.len(),
        routes.len()
    );

    let stale: BTreeSet<String> = exempt.difference(&missing).cloned().collect();
    assert!(
        stale.is_empty(),
        "в CMD_WITHOUT_ROUTE остались позиции, у которых маршрут уже есть (или команда \
         удалена): {}. Удалите их из таблицы — мёртвое освобождение прячет следующий пропуск.\n\
         Для reports_get_report_counts это ОЖИДАЕМОЕ падение: маршрут добавлен, долг \
         41/deferred-items.md «UAT R5» закрыт, строку из таблицы надо убрать.",
        fmt_set(&stale)
    );
}

// ---------------------------------------------------------------------------
// 2. HTTP-маршрут → команда Tauri (обратное направление)
// ---------------------------------------------------------------------------

#[test]
fn every_http_api_route_maps_to_a_tauri_command() {
    let cmds = tauri_commands();
    let routes = http_routes();

    let orphan: BTreeSet<String> = routes.difference(&cmds).cloned().collect();
    let exempt = names(ROUTE_WITHOUT_CMD);

    let unexpected: BTreeSet<String> = orphan.difference(&exempt).cloned().collect();
    assert!(
        unexpected.is_empty(),
        "маршруты /api/v1/* без одноимённой команды Tauri, не внесённые в ROUTE_WITHOUT_CMD: \
         {}. Либо зарегистрируйте команду в src/specta_export.rs (иначе в десктопе тот же \
         экран не работает), либо внесите позицию в ROUTE_WITHOUT_CMD с вердиктом.",
        fmt_set(&unexpected)
    );

    let stale: BTreeSet<String> = exempt.difference(&orphan).cloned().collect();
    assert!(
        stale.is_empty(),
        "в ROUTE_WITHOUT_CMD остались позиции, которые больше не осиротевшие (команда \
         появилась или маршрут удалён): {}. Удалите их из таблицы.",
        fmt_set(&stale)
    );
}

// ---------------------------------------------------------------------------
// 3. «Один DTO, два транспорта»: хелпер без HTTP-вызывающей стороны
// ---------------------------------------------------------------------------

/// Прямая проверка той аномалии, которую вскрыла приёмка: хелпер
/// `build_reports_get_report_counts` помечен «callable from both Tauri and
/// HTTP», а HTTP-вызывающей стороны не существует. Имя маршрута может
/// разойтись с именем хелпера, поэтому проверка идёт по ссылке на
/// идентификатор в `src/http/*.rs`, а не по соглашению об именах.
#[test]
fn every_dual_transport_build_helper_has_an_http_caller() {
    let helpers = tauri_build_helpers();
    let http_src = http_sources_concat();
    let exempt = names(CMD_WITHOUT_ROUTE);

    let mut unreferenced: Vec<(String, String)> = Vec::new();
    for (helper, file) in &helpers {
        // Обёртки `build_<name>_tauri` разрешают desktop-identity и по
        // смыслу живут только в Tauri-транспорте; HTTP-сторона имеет свой
        // хелпер в src/http/<модуль>.rs. Освобождение не на веру: ниже
        // отдельно проверяется, что парный HTTP-хелпер существует.
        if helper.ends_with("_tauri") {
            continue;
        }
        let core = helper.strip_prefix("build_").unwrap_or(helper);
        if exempt.contains(core) {
            continue;
        }
        let re = regex::Regex::new(&format!(r"\b{}\b", regex::escape(helper))).expect("regex");
        if !re.is_match(&http_src) {
            unreferenced.push((helper.clone(), file.clone()));
        }
    }

    assert!(
        unreferenced.is_empty(),
        "хелперы build_* без единой ссылки из src/http/*.rs (объявлены как общие для двух \
         транспортов, но HTTP-вызывающей стороны нет): {:?}.\n\
         Именно так выглядел build_reports_get_report_counts — помечен «callable from both \
         Tauri and HTTP» и ни разу не вызван из http/.",
        unreferenced
    );

    // Освобождение `_tauri` закодировано, а не принято на веру: у каждой
    // обёртки должен быть парный HTTP-хелпер (`build_X` или `build_X_http`).
    let http_helpers: BTreeSet<String> = regex::Regex::new(r"pub async fn (build_\w+)")
        .expect("regex")
        .captures_iter(&http_src)
        .map(|c| c[1].to_string())
        .collect();
    let wrappers: Vec<&String> = helpers
        .iter()
        .map(|(h, _)| h)
        .filter(|h| h.ends_with("_tauri"))
        .collect();
    assert!(
        !wrappers.is_empty(),
        "не найдено ни одной обёртки build_*_tauri — разбор сломан, освобождение по суффиксу \
         нельзя считать проверенным"
    );
    let mut orphan_wrappers: Vec<String> = Vec::new();
    for w in wrappers {
        let core = w.trim_end_matches("_tauri");
        // Команда без маршрута (вердикт в CMD_WITHOUT_ROUTE) парного
        // HTTP-хелпера иметь не должна: его удалили вместе с маршрутом.
        if exempt.contains(core.strip_prefix("build_").unwrap_or(core)) {
            continue;
        }
        if !http_helpers.contains(core) && !http_helpers.contains(&format!("{core}_http")) {
            orphan_wrappers.push(w.clone());
        }
    }
    assert!(
        orphan_wrappers.is_empty(),
        "обёртки build_*_tauri без парного HTTP-хелпера ({core} или {core}_http) в \
         src/http/*.rs: {:?} — освобождение по суффиксу _tauri для них недействительно",
        orphan_wrappers,
        core = "build_X"
    );
}

// ---------------------------------------------------------------------------
// 4. Живой роутер: разбор исходника ещё не значит, что маршрут отвечает
// ---------------------------------------------------------------------------

/// Поведенческая проверка на настоящем `build_router()`: по каждому имени
/// команды бьём `POST /api/v1/<name>` ровно так, как это делает
/// `apiCall` в браузере, и требуем, чтобы ответ отличался от ответа на
/// заведомо несуществующий путь.
///
/// Эталон берётся из самого прогона (две разные фиктивные ручки должны дать
/// идентичное тело), а не из ожидаемого кода, — поэтому тест остаётся
/// рабочим и после починки `spa_fallback` на 404 JSON (сделано в Фазе 41.7, F17).
///
/// Тест ловит то, чего разбор текста в тесте 1 увидеть не может: маршрут,
/// объявленный в функции-роутере, которую забыли смерджить в `build_router`
/// (живой пример такой функции — `http::auth::public_router()`).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn live_router_answers_every_tauri_command_path() {
    let cmds = tauri_commands();
    let exempt = names(CMD_WITHOUT_ROUTE);

    let dir = tempfile::TempDir::new().expect("tempdir");
    let paths =
        trackly_infra::Paths::resolve_for_exe_dir(dir.path().to_path_buf()).expect("resolve paths");
    let config = trackly_infra::AppConfig::default();
    let log_guard = trackly_app::logging::init(&paths, &config)
        .or_else(|_| {
            let (_nb, guard) = tracing_appender::non_blocking(std::io::sink());
            Ok::<_, anyhow::Error>(guard)
        })
        .expect("log guard");
    let ctx = trackly_app::context::AppCtx::build(paths, config, log_guard)
        .await
        .expect("build ctx");
    let app = build_router(
        &ctx,
        RusqliteSessionStore::new(ctx.writer.clone(), ctx.readers.clone()),
    );

    async fn probe(app: &axum::Router, name: &str) -> (u16, String, Vec<u8>) {
        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri(format!("/api/v1/{name}"))
                    .header("content-type", "application/json")
                    .body(Body::from("{}"))
                    .expect("request"),
            )
            .await
            .expect("router response");
        let status = res.status().as_u16();
        let ct = res
            .headers()
            .get(axum::http::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_string();
        let body = axum::body::to_bytes(res.into_body(), usize::MAX)
            .await
            .expect("body")
            .to_vec();
        (status, ct, body)
    }

    // Эталон «маршрута нет»: два разных заведомо незарегистрированных имени.
    let control_a = probe(&app, "zzz_route_parity_control_alpha").await;
    let control_b = probe(&app, "zzz_route_parity_control_beta").await;
    assert_eq!(
        (control_a.0, &control_a.1, &control_a.2),
        (control_b.0, &control_b.1, &control_b.2),
        "ответ на незарегистрированный /api/v1/* зависит от самого пути — эталон \
         «маршрута нет» построить нельзя, сравнение ниже недействительно"
    );
    assert!(
        !control_a.2.is_empty(),
        "эталонный ответ на незарегистрированный путь пуст — сравнение по телу выродилось"
    );

    let mut no_route: BTreeSet<String> = BTreeSet::new();
    for name in &cmds {
        let got = probe(&app, name).await;
        if (got.0, &got.1, &got.2) == (control_a.0, &control_a.1, &control_a.2) {
            no_route.insert(name.clone());
        }
    }

    ctx.shutdown.cancel();

    let unexpected: BTreeSet<String> = no_route.difference(&exempt).cloned().collect();
    assert!(
        unexpected.is_empty(),
        "живой build_router() отвечает на эти команды так же, как на несуществующий путь \
         (status {}, content-type {:?}) — маршрута фактически нет: {}.\n\
         Проверено {} команд.",
        control_a.0,
        control_a.1,
        fmt_set(&unexpected),
        cmds.len()
    );

    let stale: BTreeSet<String> = exempt.difference(&no_route).cloned().collect();
    assert!(
        stale.is_empty(),
        "позиции CMD_WITHOUT_ROUTE, на которые живой роутер уже отвечает: {}. Маршрут \
         добавлен — удалите строку из таблицы вердиктов.",
        fmt_set(&stale)
    );
}

// ---------------------------------------------------------------------------
// 4а. F17: неизвестный /api/-путь — 404 JSON, а не index.html с кодом 200
// ---------------------------------------------------------------------------

/// Раньше `spa_fallback` отвечал на любой незарегистрированный `/api/...`
/// файлом `index.html` с HTTP 200 и `text/html` — отказ выглядел как успех
/// (так счётчики «Отчётов» молча не работали по LAN с фазы 28). Исправлено в
/// Фазе 41.7 (F17, D-14): путь, равный `api` или начинающийся с `api/`,
/// получает `404` + `application/json` (тело `AppError`, `code: NOT_FOUND`).
///
/// Префикс сверяется по границе сегмента: `/apiary` — это SPA-путь и JSON-404
/// получать не должен (проверяется всегда; без вшитого `ui/dist` fallback
/// честно отвечает 404 text/plain). `GET /` проверяется только при собранном
/// `ui/dist`.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn unknown_api_path_answers_json_404_not_spa() {
    let dir = tempfile::TempDir::new().expect("tempdir");
    let paths =
        trackly_infra::Paths::resolve_for_exe_dir(dir.path().to_path_buf()).expect("resolve paths");
    let config = trackly_infra::AppConfig::default();
    let log_guard = trackly_app::logging::init(&paths, &config)
        .or_else(|_| {
            let (_nb, guard) = tracing_appender::non_blocking(std::io::sink());
            Ok::<_, anyhow::Error>(guard)
        })
        .expect("log guard");
    let ctx = trackly_app::context::AppCtx::build(paths, config, log_guard)
        .await
        .expect("build ctx");
    let app = build_router(
        &ctx,
        RusqliteSessionStore::new(ctx.writer.clone(), ctx.readers.clone()),
    );

    async fn probe(app: &axum::Router, method: &str, uri: &str) -> (u16, String, Vec<u8>) {
        let mut builder = Request::builder().method(method).uri(uri);
        let body = if method == "POST" {
            builder = builder.header("content-type", "application/json");
            Body::from("{}")
        } else {
            Body::empty()
        };
        let res = app
            .clone()
            .oneshot(builder.body(body).expect("request"))
            .await
            .expect("router response");
        let status = res.status().as_u16();
        let ct = res
            .headers()
            .get(axum::http::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_string();
        let body = axum::body::to_bytes(res.into_body(), usize::MAX)
            .await
            .expect("body")
            .to_vec();
        (status, ct, body)
    }

    for (method, uri) in [
        ("POST", "/api/v1/zzz_unknown"),
        ("GET", "/api/zzz"),
        ("GET", "/api"),
    ] {
        let (status, ct, body) = probe(&app, method, uri).await;
        assert_eq!(
            status, 404,
            "{method} {uri}: ожидался 404, получен {status} (content-type {ct:?}) — \
             неизвестный /api/ снова маскируется под успех"
        );
        assert!(
            ct.contains("application/json"),
            "{method} {uri}: ожидался application/json, получен {ct:?}"
        );
        let json: serde_json::Value = serde_json::from_slice(&body)
            .unwrap_or_else(|e| panic!("{method} {uri}: не JSON: {e}"));
        assert_eq!(
            json["code"], "NOT_FOUND",
            "{method} {uri}: тело ошибки должно нести code NOT_FOUND, получено {json}"
        );
    }

    // /apiary — SPA-путь: JSON-404 недопустим НЕЗАВИСИМО от сборки ui/dist
    // (без вшитого index.html fallback отвечает 404 text/plain — это не JSON).
    // WR-08 ревью 41.7: раньше проба жила внутри `if ui_bundled` и в CI без
    // ui/dist молча не исполнялась.
    let (status, ct, _) = probe(&app, "GET", "/apiary").await;
    assert!(
        !(status == 404 && ct.contains("application/json")),
        "GET /apiary получил JSON-404: префикс сверяется не по границе сегмента"
    );

    // GET / — только при вшитом ui/dist/index.html.
    let ui_bundled = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../ui/dist/index.html")
        .exists();
    if ui_bundled {
        let (status, _, _) = probe(&app, "GET", "/").await;
        assert_eq!(status, 200, "GET / должен по-прежнему отдавать SPA");
    } else {
        eprintln!(
            "unknown_api_path_answers_json_404_not_spa: ui/dist/index.html не собран — \
             охранный кейс GET / пропущен"
        );
    }

    ctx.shutdown.cancel();
}

// ---------------------------------------------------------------------------
// 4б. Мёртвая поверхность: у команд без маршрута нет потребителя в UI
// ---------------------------------------------------------------------------

/// Команды, HTTP-маршрут которых удалён как мёртвая поверхность (INT-11/INT-24,
/// quick 261121-hei). Их вердикты в `CMD_WITHOUT_ROUTE` держатся не на
/// «десктопной природе» и не на гарде `isTauri`, а на отсутствии вызова
/// вообще — значит, это отсутствие должно быть проверено, иначе освобождение
/// молча ослабляет гейт паритета: первый же `apiCall('auth_me')` в UI сломал
/// бы экран по LAN, а `every_tauri_command_is_reachable_over_http` промолчал бы.
const CMD_NO_UI_CONSUMER: &[&str] = &[
    "devices_create",
    "number_template_contexts_set",
    "users_change_password",
    "server_status",
    "auth_me",
];

/// Нижняя граница на число просканированных файлов ui/src.
const MIN_UI_FILES: usize = 50;

fn collect_ui_sources(dir: &Path, out: &mut Vec<PathBuf>) {
    let entries = std::fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("не читается каталог {}: {e}", dir.display()));
    for entry in entries {
        let path = entry.expect("dir entry").path();
        if path.is_dir() {
            collect_ui_sources(&path, out);
            continue;
        }
        let ext = path.extension().and_then(|e| e.to_str());
        let is_bindings = path.file_name().and_then(|n| n.to_str()) == Some("bindings.ts");
        if matches!(ext, Some("ts") | Some("svelte")) && !is_bindings {
            out.push(path);
        }
    }
}

#[test]
fn dead_commands_have_no_ui_consumer() {
    let exempt = names(CMD_WITHOUT_ROUTE);
    for name in CMD_NO_UI_CONSUMER {
        assert!(
            exempt.contains(*name),
            "{name} в CMD_NO_UI_CONSUMER, но не в CMD_WITHOUT_ROUTE — список мёртвой \
             поверхности разошёлся с таблицей вердиктов"
        );
    }

    let ui_src = crate_root().join("../../ui/src");
    let mut files = Vec::new();
    collect_ui_sources(&ui_src, &mut files);
    assert!(
        files.len() >= MIN_UI_FILES,
        "в {} найдено {} файлов .ts/.svelte, ожидалось минимум {} — обход сломан, гейт \
         нельзя считать пройденным",
        ui_src.display(),
        files.len(),
        MIN_UI_FILES
    );

    let mut hits: Vec<String> = Vec::new();
    for path in &files {
        let src = std::fs::read_to_string(path)
            .unwrap_or_else(|e| panic!("не читается {}: {e}", path.display()));
        for (lineno, line) in src.lines().enumerate() {
            for name in CMD_NO_UI_CONSUMER {
                for q in ['\'', '"', '`'] {
                    if line.contains(&format!("{q}{name}{q}")) {
                        hits.push(format!(
                            "{}:{}: {name} — {}",
                            path.display(),
                            lineno + 1,
                            line.trim()
                        ));
                    }
                }
            }
        }
    }
    assert!(
        hits.is_empty(),
        "в ui/src появился вызов команды, чей HTTP-маршрут удалён как мёртвый (INT-11/INT-24): \
         по LAN он получит 404. Верните маршрут (и уберите вердикт из CMD_WITHOUT_ROUTE \
         и CMD_NO_UI_CONSUMER) или вызывайте другую команду:\n{}",
        hits.join("\n")
    );
}

// ---------------------------------------------------------------------------
// 5. Самопроверка: каталоги на месте, вердикты осмысленны
// ---------------------------------------------------------------------------

#[test]
fn verdict_tables_are_well_formed() {
    for table in [CMD_WITHOUT_ROUTE, ROUTE_WITHOUT_CMD] {
        for v in table {
            assert!(!v.name.is_empty(), "пустое имя в таблице вердиктов");
            assert!(
                v.reason.len() >= 40,
                "вердикт для {:?} короче 40 символов ({}) — освобождение без объяснения \
                 запрещено",
                v.name,
                v.reason.len()
            );
        }
    }
    let cmd_names = names(CMD_WITHOUT_ROUTE);
    assert_eq!(
        cmd_names.len(),
        CMD_WITHOUT_ROUTE.len(),
        "дубли имён в CMD_WITHOUT_ROUTE"
    );
    let route_names = names(ROUTE_WITHOUT_CMD);
    assert_eq!(
        route_names.len(),
        ROUTE_WITHOUT_CMD.len(),
        "дубли имён в ROUTE_WITHOUT_CMD"
    );
    assert!(
        Path::new(&crate_root().join("src/specta_export.rs")).exists(),
        "src/specta_export.rs не найден — источник инвентаря команд переехал, гейт надо \
         перенастроить, а не считать пройденным"
    );
}
