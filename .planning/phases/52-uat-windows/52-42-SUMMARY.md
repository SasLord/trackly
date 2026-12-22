---
phase: 52-uat-windows
plan: 42
subsystem: chat-moderation
tags: [trackly-link, moderation, session, http, d-25]
requires:
  - phase: 52-uat-windows (план 52-41)
    provides: "ModKey::Link, close_link_modes, ModeOffReason::LinkClosed, подпись «ФИО (Link)»"
provides:
  - "link-proto: HEADER_INSTANCE = x-trackly-link-instance; LinkUser.can_moderate (JSON canModerate, serde default)"
  - "http::auth::mod_key(session) - единственное место построения ключа режима по сеансу"
  - "establish_session(.., keep_mode): переподключение того же запуска Link режим не выключает"
  - "вход Link (пароль, SSO, возобновление) закрывает прежние режимы устройства"
affects: ["52-43..52-51", "52-35", "52-36"]
key-files:
  created:
    - crates/trackly-app/tests/chatmod_link.rs
  modified:
    - crates/link-proto/src/dto.rs
    - crates/trackly-app/src/http/auth.rs
    - crates/trackly-app/src/http/link.rs
    - crates/trackly-app/src/http/chat_moderation.rs
    - crates/trackly-app/src/http/attachments.rs
    - crates/trackly-app/src/http/sso.rs
    - crates/trackly-app/src/http/mod.rs
    - crates/trackly-app/tests/suites/server.rs
    - crates/trackly-app/tests/link_auth.rs
    - crates/trackly-app/tests/chatmod_mode_pairing.rs
key-decisions:
  - "user_id, устройство и запуск в ModKey::Link берутся только из серверного сеанса; заголовки и тело запросов chatmod_* на ключ не влияют"
  - "Отметка запуска читается только при входе и кладётся в сеанс (link_instance); версия протокола не поднималась"
  - "complete_sso_login получает заголовки запроса, чтобы прочитать отметку запуска"
requirements-completed: []
metrics:
  tasks: 2
  completed: 2026-12-23
---

# Phase 52 Plan 42: канал Link в HTTP-слое (D-25) Summary

Настоящий сеанс Trackly Link стал отдельным каналом модерации: те же 18 маршрутов `chatmod_*` и те же
серверные права, ключ режима строится из сеанса, файлы чужих бесед открываются тем же ключом.

Статусы ADM-03..06 этот план не меняет: их ставит только план 52-36 по живой проверке.
Живая проверка не выполнялась; клиент Link ещё не шлёт отметку запуска и не показывает модерацию.

## Коммиты

| Шаг | Коммит | Содержимое |
|-----|--------|------------|
| RED (задача 2) | 914f0b6e | сквозные тесты `chatmod_link.rs` через `build_router`: 6 из 7 красные |
| GREEN (задача 1) | f80cb3a4 | link-proto и http-слой; все 7 зелёные |

Порядок задач изменён ради TDD: тесты задачи 2 служат падающими тестами задачи 1. Тест изоляции
браузер/Link проходил уже на RED (до правки Link-сеанс был обычным сеансом).

## Что сделано

- `mod_key(session)`: есть отметка устройства - `ModKey::Link`, иначе `ModKey::Session`. На него переведены
  `chat_moderation.rs`, `attachments.rs` и `close_session_mode`.
- Замечание из 52-41 закрыто: тест `chatmod_link_key_comes_only_from_the_server_session` проверяет, что
  поле `userId` в теле отклоняется, а подменённые заголовки устройства и запуска ключ не меняют.
- Отметка запуска: непустая, до 64 ASCII-символов, иначе пустая строка.
- `canModerate` вычисляется через `authorize(.., Action::ModerateChat)`.
- `close_link_modes` вызывается после успешного входа; сбой журнала вход не срывает, пишется в лог без имён.
- Выход Link уже вызывал `close_session_mode` с причиной Logout; теперь он закрывает режим Link.

## Проверки

| Команда | Результат |
|---------|-----------|
| `cargo test -p link-proto` | зелёный |
| `cargo test -p trackly-app --test app_server -- chatmod_` | 72 passed |
| `cargo test -p trackly-app --test app_server -- link_` | 167 passed |
| `cargo test -p trackly-app --test app_server` (целиком) | 619 passed |
| `cargo test -p trackly-app --test app_gates` | 367 passed, 1 ignored |
| `cargo clippy -p trackly-app --all-targets -- -D warnings` | без предупреждений |
| `cargo fmt --all -- --check` | чисто |
| гейт приватности (pre-commit) | PASS |

Сплошной прогон рабочего пространства и UI-гейты не запускались: план их не требует, код UI не менялся.

### Мутационные проверки (обе возвращены, дерево чистое)

- Безусловное закрытие в `establish_session` (`if !keeps || true`): краснеет ровно
  `chatmod_link_relogin_with_the_same_cookie_keeps_the_mode`.
- `mod_key` всегда даёт `ModKey::Session`: краснеют 5 тестов, в том числе тест подписи
  (`via` = `browser` вместо `link`).

## Deviations from Plan

**1. [Rule 3 - блокирующее] Изменение сигнатур затронуло файлы вне `files_modified`.**
Параметр `keep_mode` у `establish_session` - правка `http/sso.rs` и `tests/chatmod_mode_pairing.rs`
(передают `None`). Заголовки в `complete_sso_login` - правка `tests/link_auth.rs`. В `http/mod.rs`
исправлен устаревший комментарий («Сеанс Link режима не несёт»). Коммит f80cb3a4.

## Замечания для следующих планов

- **52-43 (клиент Link):** слать `link_proto::HEADER_INSTANCE` при каждом входе (пароль, SSO,
  возобновление) с одним значением на запуск процесса. Без заголовка отметка пустая, и два запуска
  одного пользователя неразличимы: режим прежнего запуска закроется только по сроку.
- `LinkUser.can_moderate` клиент пока не использует: в `LinkUserView` (`link-app/src/state.rs`) поля нет.
- Link-прокси по-прежнему отклоняет всё с префиксом `chatmod_` (см. `dto/chat_moderation.rs`).
- Если другой запуск придёт со старым cookie, режим закроется причиной «выход из учётной записи», а не
  «Link был закрыт» (так задано планом). Сейчас это недостижимо: cookie-jar клиента живёт только в памяти.
  Сохранять cookie между запусками без пересмотра этого правила нельзя.

## Self-Check: PASSED

- `crates/trackly-app/tests/chatmod_link.rs` существует.
- Коммиты 914f0b6e и f80cb3a4 есть в истории.
