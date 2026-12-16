# Фаза 51: Link — чат и уведомления - Research

**Researched:** 2026-12-16
**Domain:** Tauri 2 (Windows) + общие пакеты Svelte 5 + серверная модель IM (rusqlite/axum) — прокси API, окно уведомления, трей/overlay, счётчики, настройки
**Confidence:** MEDIUM (код репозитория прочитан и сверен — HIGH; поведение WebView2/Windows (фокус, автозвук, троттлинг скрытой страницы, сон) требует живой проверки — LOW/MEDIUM)

<user_constraints>
## User Constraints (from CONTEXT.md)

### Locked Decisions

**Заглушение беседы (ALR-03, ALR-05)**
- **D-01:** Заглушение **только бессрочное**: переключатель «Заглушить / Включить уведомления», без сроков (1 ч / 8 ч и т. п.). Хранение — существующая колонка `im_members.muted` (V058); нужны маршрут записи и событие доставки (ADR 0003), чтобы другие места того же пользователя обновились.
- **D-02:** Где переключать: **контекстное меню беседы в списке** (рядом с «Закрепить») **и меню в шапке открытой беседы**. У имени заглушённой беседы — значок перечёркнутого колокольчика.
- **D-03:** Заглушение **общее для Link и браузерного чата Trackly**: тот же пункт меню, серый счётчик, заглушённая беседа не входит в счётчик пункта «Чат» сайдбара Trackly (общие компоненты `packages/chat`).
- **D-04:** Заглушённая беседа, в которой есть непрочитанное @упоминание / ответ на моё сообщение / @все: **счётчик остаётся серым + цветной значок «@»** до прочтения упоминания; такая беседа **зажигает точку в трее** и входит в счётчик вкладки (D-23).

**Поводы для уведомления (ALR-01, ALR-05, ALR-06)**
- **D-05:** Поводы уведомления: новое сообщение (не моё); **меня добавили в комнату** («Иванов И.И. добавил вас в комнату …»); **реакция на моё сообщение**; **правка сообщения, в которой появилось новое @упоминание меня**. Прочие правки уведомлений не дают никогда. Свои сообщения с другого места — не повод.
- **D-06:** Пробивают заглушение беседы: @упоминание меня, ответ на моё сообщение, @все (ALR-05), а также правка с новым упоминанием меня (D-05) и добавление в комнату. **Реакции заглушение не пробивают.** Отключённые уведомления приложения (ALR-04) не пробивает ничто.

**Реакции (расширение объёма)**
- **D-07:** Реакция на моё сообщение — **как в Telegram**: даёт уведомление («Иванов И.И. отреагировал 👍 на «…»») **и считается непрочитанной** — у беседы цветной значок реакции, она зажигает точку в трее. Требует серверного учёта непрочитанных реакций (миграция).
- **D-08:** Непрочитанная реакция считается просмотренной, **когда сообщение с ней попало в видимую область ленты** (то же правило, что прочтение, Ф.48 D-05); щелчок по значку реакции у беседы переносит к нужному сообщению.
- **D-09:** Реакции из заглушённой беседы не уведомляют и не зажигают трей (D-06).
- **D-10:** В «Настройках» — выключатель **«Уведомлять о реакциях»**, по умолчанию **включён**. Выключенный глушит уведомление о реакции (учёт непрочитанной реакции остаётся — на усмотрение планировщика, см. Claude's Discretion).

**Содержимое, жизнь и сводка уведомлений**
- **D-11:** В уведомлении и тосте **всегда начало текста** (автор, беседа, 1–2 строки, как в прототипе Ф.46); вложение — «Файл: имя». Настройки «скрывать текст» нет.
- **D-12:** Сообщение прочитано в другом месте (браузер, другой ПК, RDS-сеанс) — уведомление и тост **сами снимаются**, точка в трее гаснет (серверный курсор прочтения, Ф.48 D-07).
- **D-13:** Сообщение удалили — уведомление/тост **снимается**, счётчики и сводка пересчитываются без него; отредактировали — **текст в уведомлении обновляется**. Закрывает открытый вопрос Ф.50 «MOP-02: не виден в уведомлениях».
- **D-17:** После переподключения / сна: **одна сводка по обычным сообщениям** («N новых в M беседах»; при одной беседе щелчок открывает её, при нескольких — список бесед) **плюс отдельные уведомления для каждого упоминания / ответа мне** (в общей стопке до 3 + «ещё N», Ф.46 D-24). Заглушённые беседы в сводку не входят, кроме пробивших заглушение (D-06).
- **D-18:** Link запущен у человека в нескольких местах (рабочий ПК + RDS): уведомление показывается **везде**; прочитал в одном месте — снимается везде (D-12). Учёта «активного устройства» нет.

**Хранение настроек (ALR-07, LNK-12)**
- **D-19:** Настройки уведомлений (показывать, вид своё/системное, сколько показывать, звук, «Уведомлять о реакциях») — **на сервере, у пользователя**, рядом с направлением и значком (`link_prefs`, Ф.48 D-08/D-10). Переходят с человеком на другой ПК и в RDS; отключение уведомлений действует сразу везде (подписка на `im_state_changed{scope:'prefs'}`).
- **D-20:** **Тема Link** (как в системе / светлая / тёмная) — тоже **на сервере**, вместе с направлением. До входа (служебные экраны) действует «как в системе». На тему острова чата в браузере не влияет — она следует теме Trackly (Ф.48 D-10).
- **D-21:** Изменения в «Настройках» применяются сразу, без кнопки «Сохранить» (ALR-07, LNK-12), ко всем окнам Link, к значку в трее и на панели задач.
- **D-22:** Расширения объёма (реакции D-07…D-10, браузер D-14…D-16, звук упоминаний D-27) внести в REQUIREMENTS.md отдельными требованиями (или дополнением ALR-*) с привязкой к Phase 51 до/при планировании — с согласия пользователя оно получено на обсуждении 2026-12-16.

**Счётчики и значок (ALR-02)**
- **D-23:** На каждой беседе — **число непрочитанных сообщений**; на вкладке «Чат» и в подсказке трея — **число бесед с непрочитанным** (не сумма сообщений). Заглушённые не считаются, если не пробиты (D-04).
- **D-24:** Панель задач Windows: **цветная точка-наложение** (overlay icon) — та же, что в трее (Ф.46 D-28), **без мигания** кнопки.

**Браузерный чат Trackly (расширение объёма)**
- **D-14:** В острове чата браузерного Trackly — **внутренние тосты о новых сообщениях** по тем же правилам (поводы D-05/D-06, снятие D-12/D-13), с серверными настройками пользователя (D-19): «показывать уведомления», «сколько показывать», «звук», «реакции». Вид «своё окно Link» к браузеру не применяется.
- **D-15:** Вкладка браузера не видна: **счётчик в заголовке вкладки** «(3) Trackly» (число бесед, D-23) + **уведомление браузера** (Notification API) по запросу разрешения, только в безопасном контексте (HTTPS / localhost); без разрешения или по HTTP — молча только счётчик и тосты.
- **D-16:** Переиспользовать механику `ui/src/features/requests/chat/chatNotifications.svelte.ts` и `$lib/platform/systemNotify` (appHasFocus, armPermissionPrompt, showSystemNotification) — с учётом урока `employee_notification_visibility_nuance` (document.hidden ≠ потеря фокуса).

**Звук**
- **D-25:** Звук играет вместе с тостом/уведомлением, **не чаще раза в несколько секунд**; сводка звучит один раз.
- **D-26:** Звук по умолчанию включён, выключатель в «Настройках» (Ф.46 D-26).
- **D-27:** **Два звука**: обычный и отдельный «меня зовут» — для @упоминания, ответа мне, @все. На реакции — звук обычный или без звука (на усмотрение планировщика, предпочтительно без звука).

**Перенесено из прежних фаз (не пересматривалось)**
- Ф.46 D-22…D-28: внутренний тост-карточка в углу, объединение подряд из одной беседы со счётчиком; своё всплывающее окно по умолчанию, переключатель «своё / системное»; режим (а) ~6 с, пауза по наведению, стопка до 3 + «ещё N», упоминание/ответ висит до закрытия; режим (б) все до закрытия; действия: щелчок открывает беседу + «Прочитано», без быстрого ответа и mute из уведомления; трей — цветная точка без числа, число в подсказке, серый «нет связи».
- Ф.46 D-35 / ДС §11, §12: «Настройки» — модалка 560px (S-18), разделы «Уведомления» и «Оформление».
- Роль владельца комнаты — «Автор» (решение Ф.47).

### Claude's Discretion
- Техническая реализация входных условий ROADMAP: команда-прокси `/api/v1/*` поверх `LinkHttp` с закреплённым отпечатком; Tauri-ветка `packages/transport/src/client.ts` в режиме Link; внедряемый хост транспорта у `packages/attachments`; `link-ui` слушает `trackly-event` / `trackly-resync` и вызывает `im_sync` по курсорам после сна; `ChatHost.openPath = revealPath` с подписью «Открыть в Проводнике».
- Схема хранения непрочитанных реакций и расширения `link_prefs` (одна JSON-запись или колонки).
- Порог «шквала» для сводки (сколько событий / какое окно времени считать переподключением).
- Остаётся ли непрочитанная реакция в счётчике, если «Уведомлять о реакциях» выключено (D-10).
- Звук на реакции (D-27), интервал анти-дребезга звука (D-25), сами звуковые файлы (короткие, свои, лицензионно чистые).
- Механизм окна уведомления Link (отдельное Tauri-окно поверх всех, позиционирование над треем), реализация overlay-иконки панели задач.

### Deferred Ideas (OUT OF SCOPE)
- Заглушение на срок (1 ч / 8 ч / 1 день) — отклонено сейчас, можно вернуться.
- «Скрывать текст в уведомлении» (приватность экрана) — не берём.
- Уведомление только на «активном» устройстве — не берём (D-18).
- Мигание кнопки на панели задач при упоминании — не берём (D-24).
- Быстрый ответ и mute прямо из уведомления — не берём (Ф.46 D-25).
</user_constraints>

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|------------------|
| ALR-01 | Внутренний тост; вне фокуса — своё уведомление Link над треем; системное по выбору | §Окно уведомления Link; §Системное уведомление; §Модель уведомлений (JS-политика) |
| ALR-02 | Счётчики на беседах и вкладке; трей показывает непрочитанное | §Счётчики; §Трей и overlay; серверное `unread_mention_count` |
| ALR-03 | Заглушение беседы | §Сервер: маршрут `im_mute` + `muted` в DTO; общий пункт меню `packages/chat` |
| ALR-04 | Отключение уведомлений приложения | `link_user_prefs.notif_enabled`; политика `shouldNotify` |
| ALR-05 | @упоминание/ответ/@все пробивают заглушение | Таблица `im_mentions` (В58 её не создала — отложена на Ф.51), флаг `attention` в `ImMessageDto` |
| ALR-06 | Щелчок открывает беседу; сводка после переподключения | §Сводка после переподключения; команды `link_notify_*` |
| ALR-07 | «Настройки» Link: уведомления, применяются сразу | §Настройки `link_prefs`; модалка LkModal 560px |
| LNK-12 | «Оформление» (тема/направление/значок) применяется ко всем окнам, трею, панели задач | §Рендер значков трея; тема на сервере (D-20); подписка `scope:'prefs'` |
| LNK-01 (остаток) | Общие пакеты транспорта/чата/вложений работают в Link | §Прокси `/api/v1/*`; §Хост вложений; схема `trackly-att` в Link |
| LNK-09 (остаток) | Догрузка после сна доходит до `link-ui` | `trackly-resync` → `im_sync`; §Сон и сторож |
| ALR-08 (предл.) | Реакции: уведомление и непрочитанная реакция (D-07…D-10) | §Реакции: таблица `im_reaction_unread` |
| ALR-09 (предл.) | Браузерный чат Trackly: тосты, счётчик в заголовке вкладки, Notification API (D-14…D-16) | §Браузер |
| ALR-10 (предл.) | Два звука: обычный и «меня зовут» (D-27, D-25, D-26) | §Звук |
| ALR-11 (предл.) | Снятие/обновление уведомлений при прочтении в другом месте, удалении, правке (D-12, D-13) + добавление в комнату как повод (D-05) | §Модель уведомлений |
</phase_requirements>

## Summary

Фаза состоит из трёх разнородных блоков. **(1) Достроить чат в Link**: сегодня `link-ui` — заглушка («Здесь скоро будет чат»), в зависимостях нет `@trackly/chat`, `@trackly/transport`, `@trackly/attachments`. Связующее звено — Rust-команда-прокси `/api/v1/<name>` поверх `LinkHttp` (закреплённый отпечаток, cookie-сессия уже в jar), внедряемый «хост транспорта» в `packages/transport/src/client.ts` и `packages/attachments`, схема `trackly-att` в Link для файлов, `listen('trackly-event'|'trackly-resync')` (в `ws.ts` уже есть Tauri-ветка). **(2) Серверная часть**: три недостающих факта, которых в БД нет — признак «упоминает меня» (таблицу `im_mentions` V058 явно оставила Фазе 51), непрочитанные реакции, `muted` в DTO/маршрут записи; плюс расширение `link_user_prefs` (тема + уведомления). **(3) Поведение уведомлений**: чистая политика (кого, когда, сводка, снятие) в `packages/chat` + рендер: тост острова, отдельное окно уведомления (Rust создаёт/позиционирует/показывает без активации), трей-точка и overlay (рендер значков из масок в Rust), звук.

Три находки меняют план. Во-первых, **окно Link с живым треем сегодня создаётся с `skip_taskbar(true)` навсегда** (`window_policy::skip_taskbar`) — у такого окна нет кнопки панели задач, и overlay-иконка (D-24) некуда прикрепиться; нужно решение (показывать кнопку, пока окно открыто) — отметить для подтверждения пользователем. Во-вторых, **список бесед (`im_list`) и открытая беседа — единственные потребители данных**: сообщения закрытых бесед клиент не загружает, а `im_sync` без курсора отдаёт «последнюю страницу», поэтому для уведомлений нужны либо `lastRev` в DTO беседы, либо поле `attention` на сообщении плюс курсор уведомлятора. В-третьих, **скрытая (в трее) страница WebView2 троттлит таймеры**: логику, зависящую от таймеров (автоскрытие 6 с, паузы по наведению), нельзя держать в главном webview — таймеры живут в окне уведомления (оно видимо) и/или в Rust.

**Primary recommendation:** Разделить на слои: (а) серверные факты (миграции V068/V069, `im_mute`, `attention`/`unreadMentionCount`/`unreadReactionCount`, расширенные prefs) → (б) прокси и хосты (LNK-01/09 остаток) → (в) чистая политика уведомлений в `packages/chat/policies` с поведенческим гейтом на `_rune-harness` → (г) Rust-окно уведомления + трей/overlay из масок → (д) «Настройки», браузерная часть, звук. Живая проверка на Windows — отдельным последним планом (чек-лист заранее, без авто-одобрения).

## Architectural Responsibility Map

| Capability | Primary Tier | Secondary Tier | Rationale |
|------------|-------------|----------------|-----------|
| Доступ webview Link к `/api/v1/*` | Rust (link-app, `LinkHttp`) | Webview (тонкий `invoke`) | ADR 0002: сеть и пин только в Rust, CSP не пускает fetch к серверу |
| Файлы/миниатюры вложений в Link | Rust (URI-схема `trackly-att`) | Webview (`<img src>`) | Тот же путь, что в десктопе Trackly; байты идут через `LinkHttp` с пином |
| Признак «упоминает меня», счётчики упоминаний/реакций | API / Backend + SQLite | — | Единственный источник истины; нельзя зеркалить формулу в JS (урок «JS-зеркало Rust») |
| Решение «уведомлять ли, как, сводка, снять» | Webview Link (чистая TS-политика в `packages/chat`) | Браузерный остров (та же политика) | Данные чата (список, дельты) уже в сторах webview; политика общая для Link и браузера |
| Окно уведомления: создание, позиция, показ без активации | Rust (link-app) | Webview-окно уведомления (рендер, таймеры, hover) | Геометрия (work area, DPI, трей) и флаги окна — нативные |
| Трей: значок, точка, подсказка с числом | Rust (link-app `tray.rs`) | Webview шлёт состояние (`link_set_unread`) | `icon_kind_for/tooltip_for` уже чистые функции в Rust |
| Overlay-иконка панели задач | Rust (`Window::set_overlay_icon`, Windows) | — | Только нативный API |
| Системное уведомление ОС | Rust (winrt-toast, как `system_notify.rs`) | Webview (запрос показа) | Клик по тосту ловится только в Rust |
| Настройки (уведомления, тема, направление, значок) | API / Backend (`link_user_prefs`) | Webview (модалка, применение сразу) | D-19/D-20: на сервере, переходят между ПК/RDS |
| Звук | Webview (HTMLAudio) либо Rust (PlaySound) — решить по живой проверке | — | См. Pitfall «автозвук WebView2» |
| Браузерные тосты, заголовок вкладки, Notification API | Браузер (остров/`ui`) | — | Только клиентская часть; настройки с сервера |

## Standard Stack

Новых внешних пакетов фаза не вводит; всё — внутри уже подключённых зависимостей (проверено по `Cargo.toml`, `Cargo.lock`, `package.json`).

### Core
| Библиотека | Версия (факт из репозитория) | Назначение | Почему |
|---|---|---|---|
| `tauri` | 2.12.7 (Cargo.lock; в workspace `"2"`) | окна, трей, overlay, URI-схемы, события | [VERIFIED: Cargo.lock] API проверены по исходнику `tauri-2.12.7` |
| `tao` | 0.37.3 (транзитивно) | `focusable(false)` → `WS_EX_NOACTIVATE`, показ `SW_SHOWNOACTIVATE` | [VERIFIED: исходник tao-0.37.3 `window_state.rs:294`, `:462`] |
| `reqwest` | 0.13 (`rustls-no-provider`, `cookies`, `json`) | прокси `/api/v1/*`; для загрузки нужен feature `multipart` (добавить только в `link-app`) | [VERIFIED: Cargo.toml:100] |
| `tauri-winrt-notification` | 0.8.1 (workspace) | системное уведомление Windows с кликом | [VERIFIED: Cargo.toml:83; уже в `trackly-app`] |
| `rusqlite` | 0.41 (+`bundled`, `functions`) | серверные таблицы/запросы | [VERIFIED: Cargo.toml:35] — CLAUDE.md говорит 0.39, фактически 0.41 |
| `refinery` | 0.10 | миграции V068/V069 | [VERIFIED: Cargo.toml:36] — CLAUDE.md говорит 0.8 |
| `axum` | 0.8 | маршруты `im_mute`, `im_reactions_*` | [VERIFIED: Cargo.toml:46] |
| Svelte | ^5.55 | UI | [VERIFIED: link-ui/package.json] |
| `@tauri-apps/api` | ^2.11 | `invoke`, `listen`, `emit` | [VERIFIED: package.json] |

### Supporting
| Библиотека | Назначение | Когда |
|---|---|---|
| `tauri-plugin-notification` 2.8.1 | системное уведомление вне Windows (dev на macOS) | только как best-effort без клика; в Link сейчас не подключён |
| `winreg` (уже в link-app, Windows) | возможный выбор светлого/тёмного значка трея по теме панели задач | только если решено красить значок по теме ОС |

### Alternatives Considered
| Вместо | Можно | Компромисс |
|---|---|---|
| Рендер значков трея из масок в Rust | 3 значка × 3 направления × 3 состояния готовыми .ico/PNG (27+ файлов × размеры) | ассетов в разы больше, любая правка палитры = перегенерация; рендер из масок — чистая функция, тестируется на macOS |
| Таблица `im_mentions` | `json_each` по `body_json` при каждом запросе списка | JSON-разбор дерева TipTap в SQL хрупок и медленен; таблица заполняется той же транзакцией, где сервер уже разбирает упоминания |
| Логика уведомлений в webview | в Rust (там уже живёт WS) | Rust устойчив к троттлингу скрытой страницы, но дублирует сторы чата и логику im_sync; для фазы выбран webview + таймеры вне главного окна |
| HTMLAudio в webview | `PlaySoundW` из Rust | HTMLAudio — ноль новых зависимостей; PlaySound — запасной план, если автозвук не взлетит (live-check) |

**Установка:** новых пакетов нет. Одна правка features: в `crates/link-app/Cargo.toml` — `reqwest = { workspace = true, features = ["multipart"] }`. В `link-ui/package.json` — workspace-зависимости `@trackly/chat`, `@trackly/transport`, `@trackly/attachments` (как в `ui/package.json`).

## Package Legitimacy Audit

| Package | Registry | Age | Downloads | Source Repo | slopcheck | Disposition |
|---------|----------|-----|-----------|-------------|-----------|-------------|
| (новых внешних пакетов нет) | — | — | — | — | не применимо | Approved: только workspace-зависимости и feature `multipart` у уже подключённого `reqwest` |

**Packages removed due to slopcheck [SLOP] verdict:** none
**Packages flagged as suspicious [SUS]:** none
*slopcheck не запускался: устанавливать нечего. Feature `multipart` у `reqwest 0.13` — [ASSUMED] по памяти (в 0.12 он существует); планировщику проверить `cargo metadata`/docs.rs до правки Cargo.toml.*

## Architecture Patterns

### System Architecture Diagram

```
  Сервер (axum + SQLite)
   ├─ WS кадры: im_changed{conv,rev} / im_state_changed{conv?,scope:read|list|draft|prefs|mute|reaction}
   └─ /api/v1/im_*, link_prefs_*, attachments_*  (cookie-сессия)
           ▲                         │ кадры
           │ HTTPS + пин (LinkHttp)  ▼
  ┌───────────────────── link-app (Rust) ─────────────────────┐
  │ connection.rs: WS → sink.bridge_event → emit `trackly-event`; после обрыва → `trackly-resync`
  │ commands: link_api(name,args) [allowlist] ; link_upload(...) ; схема trackly-att (GET file/thumb)
  │ notify.rs: окно «notify» (скрытое, NOACTIVATE, always-on-top, skip-taskbar), позиция по work area
  │ tray.rs/badge_icons.rs: значок = маска × цвет направления × состояние(норма/точка/серый)
  │ commands: link_set_unread{convs,mentions,…} → трей, подсказка, overlay;  link_notify_* ; system toast (winrt)
  └───────────────┬───────────────────────────────┬────────────┘
        invoke / events                  emit_to("notify", …)
                  ▼                               ▼
  ┌── link-ui, главное окно ──┐        ┌── link-ui, окно «notify» (notify.html) ──┐
  │ @trackly/transport (host→link_api)│  │ рисует стопку карточек (LkToast-семейство)
  │ @trackly/chat: ChatShell, сторы   │  │ таймеры 6 с / пауза по hover / «ещё N»
  │ notifier (policy.ts): кадр/ресинк │  │ клик → link_notify_action{open|read|close}
  │  → решение: тост | окно | система │  └──────────────────────────────────────────┘
  │  | сводка | снять;  звук          │
  │ Настройки (LkModal 560) → link_prefs_set → сервер → scope:'prefs' всем местам
  └───────────────────────────┘
```

### Recommended Project Structure
```
crates/link-app/src/
├── api_proxy.rs        # link_api, link_upload, allowlist, ошибки → AppError-форма, таймауты
├── att_protocol.rs     # схема trackly-att: GET /attachments/{id}/file|thumb через LinkHttp (+Range)
├── notify.rs           # окно «notify»: геометрия (чистые функции), показ/скрытие/ресайз, события
├── badge_icons.rs      # чистый рендер RGBA: маска × цвет × (точка|серый), для трея/overlay/окна
└── tray.rs             # +IconKind::Dot, tooltip_for(.., unread_convs)
crates/link-app/icons/masks/     # 3 маски значков × размеры (PNG, 1 канал альфа)
crates/link-app/sounds/          # 2 коротких WAV/OGG (свои, синтезированы скриптом)
link-ui/
├── notify.html + src/notify/    # отдельная точка входа окна уведомления (multi-page vite)
├── src/lib/chatHost.ts          # ChatHost: call→link_api, openPath→revealPath, userId, onUnauthorized
├── src/lib/notifier.svelte.ts   # склейка: кадры → политика → Rust/UI
└── src/components/SettingsModal.svelte
packages/chat/src/policies/notify*.ts   # shouldNotify, summarize, dedupe, soundKind (чистые, без DOM)
packages/transport/src/client.ts        # setApiTransport({call, …}) — внедряемая Tauri-ветка
packages/attachments/src/host.ts        # + upload/url/bytes хост (по образцу ChatHost)
```

### Pattern 1: Прокси-команда `link_api` (LNK-01, CRIT-2)
**What:** одна команда `link_api(name: String, args: Value) -> Result<Value, AppErrorLike>`; Rust проверяет `name` по allowlist и шлёт `POST /api/v1/<name>` через существующий `LinkHttp`. Ошибки приводятся к форме, которую понимает `parseAppError` (`{code, message, details?}`), статус 401 → `code:'UNAUTHORIZED'`, 403 → `'FORBIDDEN'`.
**Нюансы из кода:**
- `LinkHttp::post_json` (`http_client.rs`) вернёт `HttpError::Api{status, code, message}` — **`details` из тела теряется** (`api_error` читает только `code`/`message`); клиентские обработчики чата читают `details` (например `details.message` для VALIDATION). Нужен вариант метода, возвращающий статус + сырое JSON-тело ошибки. [VERIFIED: http_client.rs `api_error`]
- `REQUEST_TIMEOUT = 10 s` на клиенте; для загрузки файлов (до 100 МБ, `MAX_BYTES_CEILING`) нужен per-request `timeout` (есть прецедент `get_stream(.., total_timeout)`). [VERIFIED]
- Allowlist: префиксы `im_`, `link_prefs_`, `attachments_` (кроме админских `attachments_set_limit`/`_report`/`_purge`, если роль сотрудника их не должна вызывать — сервер всё равно проверит, но allowlist сужает поверхность). Запретить `link_invites_*`, `link_devices_*`, `users_*` и прочее админское. Имя — regex `^[a-z0-9_]+$`, без `/` и `..`.
- Контракт набора команд фиксируют `COMMAND_NAMES` + `tests/fixtures/link_commands.json` + сверка с `generate_handler!` в `main.rs` (`commands_contract.rs`): новые команды вносятся во все три места. [VERIFIED]
- Гейт `commands_do_not_return_secrets` запрещает `tracing` в `commands.rs` — ни тел, ни путей в журнал.

**Tauri-ветка в `client.ts`:** сейчас `if (isTauri) invoke(name, args)` — прямая команда по имени (десктоп Trackly). Для Link нужна подмена: `setApiTransport({ invoke: (name,args)=>invoke('link_api',{name,args}) })`; по умолчанию поведение Trackly не меняется. Гейт `check-transport-tauri.mjs` сверяет звено «код Rust → строка» — обновить вместе. [VERIFIED: client.ts, ui/package.json lint]

### Pattern 2: Внедряемый хост вложений (CRIT-2)
`packages/attachments/src/host.ts` сейчас знает только `currentUser()`. Расширить по образцу `ChatHost`: `upload(parentKind, parentId, file)`, `url(id, kind)`, `fetchBytes(id)`; по умолчанию — текущая реализация (`attachments_upload` raw-invoke / multipart / `trackly-att`). Для Link:
- URL файлов — `convertFileSrc(id, 'trackly-att')` остаётся валидным **если** в Link зарегистрирована схема `trackly-att` (`register_asynchronous_uri_scheme_protocol`, как в `trackly-app/src/main.rs:215`) и её обработчик берёт байты у `LinkHttp` (`GET /api/v1/attachments/{id}/file|thumb`). Парсер пути `parse_uri` (`/<digits>/file|thumb`) переиспользовать/продублировать с теми же тестами.
- CSP Link (`tauri.conf.json`) сейчас: `img-src 'self' data:`, `connect-src 'self' ipc: http://ipc.localhost`. Добавить `trackly-att:` и `http://trackly-att.localhost` в `img-src` и `connect-src` (fetch байтов для просмотрщика), `frame-src` для PDF-просмотрщика, `media-src` для звуков (`'self'`/`blob:`/`data:` — по выбору способа подгрузки). [VERIFIED: tauri.conf.json]; нужные директивы для просмотрщика — по `AttachmentViewer.svelte` [ASSUMED — проверить при реализации].
- Загрузка: raw-invoke с бинарным телом (как `attachments_upload` в Trackly) → Rust собирает multipart и шлёт `POST /api/v1/attachments_upload?parent_kind=&parent_id=` (query snake_case). Нужны `reqwest` feature `multipart` и увеличенный таймаут. Ограничение сервера: `DEFAULT_MAX_BYTES 20 МБ`, потолок 100 МБ.
- Просмотр больших файлов: `Responder` схемы принимает целый `Vec<u8>` → до 100 МБ в памяти; допустимо, но Range-запросы стоит пробрасывать (сервер `ServeFile` их поддерживает).

### Pattern 3: События и ресинк в Link (CRIT-1, LNK-09)
`packages/transport/src/ws.ts` уже имеет Tauri-ветку: `listen('trackly-event')` → `dispatch`, `listen('trackly-resync')` → `resyncAll()` (дебаунс 500 мс), поэтому `@trackly/chat/stores/realtime.svelte.ts` (`startChatRealtime`) работает в Link без правок — **нужно лишь вызвать `connectWs()` из `link-ui` и подключить пакет**. Rust шлёт `trackly-resync` в двух случаях: после восстановления связи при `had_loss` и по кадру `resync_required` (`connection.rs:745-755`). Любой новый обработчик `onWsResync` обязан попасть в реестр `check-ws-resync-registry.mjs` (иначе гейт краснит). [VERIFIED]

### Pattern 4: Серверные факты для уведомлений
| Что | Решение (рекомендация) |
|---|---|
| Заглушение | Новый маршрут `im_mute {conversationId, muted}` → `UPDATE im_members SET muted`; сигнал `StateChanged{conversationId, scope:'mute'}` только себе; `ImConversationDto.muted: bool` (поле `#[serde(default)]`); функция в `im_service.rs` → запись в `VERDICTS` гейта `im_changed_gate` (вердикт «публикует StateChanged после `.await` писателя»). Существующее `chat_set_muted` — для заявок, не путать. |
| Упоминание меня | Таблица `im_mentions(message_id, conversation_id, seq, user_id NULL=@все, created_at_utc)`; заполняется в `send_request`/`edit` той же транзакцией, где `resolve_mentions_on` уже собирает упоминания (участники проверены, @все — только Автор/админ). Для edit: уникальность `(message_id, user_id)`; «новое упоминание в правке» = вставка ранее не существовавшей строки. Ответ-мне считается без таблицы: `reply_to_id` → автор того сообщения = я. В `ImMessageDto` — поле `attention: Option<'mention'\|'reply'\|'all'>` для читателя; в `ImConversationDto` — `unreadMentionCount` (упоминания/ответы/@все с `seq > last_read_seq`, в окне видимости). `unread_count_on` (im_sqlite.rs:545) считает только `kind='text'` чужих неудалённых — упоминания считать по тем же условиям. |
| Непрочитанные реакции | Таблица `im_reaction_unread(message_id, owner_user_id, conversation_id, seq, reactor_user_id, emoji, created_at_utc, PRIMARY KEY(message_id, reactor_user_id, emoji))`. Вставка в `react_on` при добавлении реакции не-автором; удаление при снятии реакции, при удалении сообщения (`delete`, уже стирает реакции) и при «просмотрено». Маршруты: `im_reactions_unread` (чтение: список для уведомления/значка) и `im_reactions_seen {conversationId, messageIds}` (запись → `StateChanged{scope:'reaction'}` автору). Сигнал о новой реакции автору — `StateChanged{conversationId, scope:'reaction'}` (кадр без тела, как остальные). `ImConversationDto.unreadReactionCount`. |
| Добавление в комнату как повод (D-05) | Есть системная строка в журнале (`members_add`/`room_create`). Нужен различимый признак: либо поле `attention:'added'` на системной строке для адресата, либо сравнение «моё `joined_at` свежее» на клиенте. Рекомендация: `attention:'added'` на системной строке `kind='system'` для добавленного — серверный факт. |
| Правка с новым упоминанием | Через `im_changed` приходит правка (rev↑); клиент не может отличить «новое» упоминание от старого → сервер отдаёт `attention` только на «свежем» упоминании: строка `im_mentions` с `created_at_utc` позже курсора уведомлятора невозможна без привязки; проще — при edit со вставкой новой строки публиковать `StateChanged{scope:'mention'}` автору упоминания и отдавать `attention:'mention'` на сообщении, пока `seq > last_read_seq` (то есть правка в непрочитанном сообщении уже учтена счётчиком). Для уже прочитанного сообщения новое упоминание в правке — единственный случай, где нужен сигнал; он и есть `scope:'mention'`. [ASSUMED — детали согласовать при планировании] |
| `lastRev` в `ImConversationDto` | Курсор `im_sync` — `rev`, а в DTO беседы есть только `last_seq`. Для первичного курсора уведомлятора нужна максимальная `rev` беседы (`lastRev`, аддитивное поле) — иначе первый `im_sync` по закрытой беседе вернёт «последнюю страницу» (`cursor == None`) вместо дельты. [VERIFIED: im_service.rs sync(), ветка `cursor None → messages_last_page_on`] |

**Миграции.** Следующий номер — **V068** (последний V067, `user_version = 67`). Правила проекта: только аддитивно (без DROP/перестроек — `PRAGMA foreign_keys=OFF` в refinery-транзакции не действует), **последняя строка файла `PRAGMA user_version = N;`** (иначе красные тесты в ci-full — урок V050), `build.rs` подхватывает новые `.sql` (с 2026-11-17). Тест-образец: `crates/trackly-infra/tests/link_migration.rs` (`user_version == 60`, «файл заканчивается user_version и аддитивен»). Предлагаю V068 = расширение `link_user_prefs` (`ALTER TABLE … ADD COLUMN` для `theme`, `notif_enabled`, `notif_kind`, `notif_mode`, `notif_sound`, `notif_reactions` с `DEFAULT` и `CHECK`) и V069 = `im_mentions` + `im_reaction_unread` (или всё в одной — на усмотрение планировщика). Колонки, а не JSON: белый список проверяется на записи (`prefs_set_on` уже так делает), `normalize` в Rust-прокси и `normalizePrefs` в JS остаются зеркальной парой — **обязательна общая golden-фикстура** (`ui/scripts/fixtures/…`) + `check-*.mjs`, подключённый в `pnpm lint` (урок «JS-зеркало Rust-формулы»).

### Pattern 5: Политика уведомлений — чистая, общая, с поведенческим гейтом
В `packages/chat/src/policies/` (без DOM и рун): `decideNotify(event, ctx) → {kind:'none'|'toast'|'popup'|'system', priority:'normal'|'attention'|'reaction', sound:'none'|'normal'|'call'}` по правилам D-05/D-06/D-11, `foldBurst`, `summarize`. Контекст: настройки (`notif_*`), `muted`, фокус окна, открыта ли беседа, `attention`. Потребители: link-ui (тост/окно/система) и `ui` (тост + браузерное уведомление). Тестировать поведенческим гейтом на `_rune-harness.mjs` (образец — `check-chat-notify-behavior.mjs`, кейсы N1…N9) с `--selftest` и обязательной мутацией «снять гейт → краснеет». Правила гейта-счётчика: проверять порядок и мутацию-перестановку, не только наличие (урок «счётный гейт слеп к порядку»). Каждый новый `check-*.mjs` — в строку `lint` `ui/package.json` (и `link-ui`, если гейт link-ui), с парой `--selftest`/боевой; `check-lint-selftest-wiring` и `check-gate-coverage` (`perGate` baseline) ловят неподключённое.

### Pattern 6: Окно уведомления Link
**Создание:** `WebviewWindowBuilder::new(app, "notify", WebviewUrl::App("notify.html".into()))` со свойствами: `decorations(false)`, `always_on_top(true)`, `skip_taskbar(true)`, `focusable(false)` (на Windows → `WS_EX_NOACTIVATE`), `focused(false)`, `resizable(false)`, `visible(false)`, `shadow(false)`/`transparent(true)` (по дизайну карточки), `inner_size(360, h)`. Показ: `show()` без `set_focus()`; tao при неактивируемом окне использует `SW_SHOWNOACTIVATE`. [VERIFIED: tauri `focusable()`/`focused()`/`skip_taskbar()` существуют в `webview_window.rs`; tao `window_state.rs:294/462`]. Клики по такому окну приходят (NOACTIVATE не блокирует мышь) — [ASSUMED], проверить вживую.
**Геометрия:** `Monitor::work_area()` (физические пиксели, учитывает панель задач) + `scale_factor()`; позиция — правый нижний угол рабочей области монитора, где трей/курсор (`TrayIcon::rect()` на Windows даёт прямоугольник значка → выбрать монитор по нему; запасной вариант — основной монитор). Вынести в **чистую функцию** `place(work_area, scale, size, margin) -> (x,y)` + тесты на macOS (таблица: панель снизу/сверху/слева, DPI 100/150/200%).
**Размер:** высота зависит от стопки (до 3 + «ещё N») → окно сообщает высоту (`link_notify_resize`), Rust пересчитывает позицию (низ закреплён).
**Жизненный цикл:** создавать лениво при первом показе и **не уничтожать** (WebView2-инициализация 100–500 мс и лишний процесс; прогрев после `Connected`). Прятать `hide()`, когда стопка пуста. [ASSUMED по опыту WebView2; цену по памяти измерить на Windows]
**Capabilities:** добавить `capabilities/notify.json` (`windows:["notify"]`, `core:default` для `listen`/`emit`). Пользовательские команды приложения по умолчанию доступны из любого окна: чтобы окно уведомления не могло вызвать `link_api`, ограничить команды через `tauri_build::Attributes::app_manifest(AppManifest::new().commands(&[…]))` + permission-файлы [ASSUMED — проверить схему Tauri 2 для app-команд]; минимум — allowlist внутри `link_api` и отсутствие внешнего контента в окне.
**Обмен:** главное окно владеет моделью стопки и шлёт `emit_to("notify", "link-notify-state", {items…})`; окно уведомления рисует, держит таймеры 6 с/пауза по наведению (оно видимо → без троттлинга) и сообщает действия командой `link_notify_action{kind, key}`; Rust пересылает `link-notify-action` главному окну и при `open` вызывает `show_and_focus`. «Прочитано» выполняет главное окно общим путём `im_mark_read` (один код прочтения).
**Безопасность текста:** тело сообщения рисуется только как текст (`textContent`/Svelte-интерполяция), не `{@html}` (в окне нет CSP-исключений).

### Pattern 7: Трей, overlay, значок окна (LNK-12, ALR-02)
- Сейчас `tray.rs`: `IconKind {Normal, Gray}`, три статических набора `include_bytes!` (один значок). Нужны: 3 значка × состояния {норма, точка, серый} × цвет направления. Рекомендация — **рендер в Rust** из встроенных масок: `badge_icons::render(shape, color, state, size) -> RGBA` + `Image::new_owned(rgba,w,h)`; точка — круг 6px@16 в правом верхнем углу с вырезом 1px (ДС §8, «Состояния трея»), серый `#8A8F99`, macOS — template (монохром, точка залитая, «нет связи» альфа 40%). Маски растрируются **авторским скриптом** из SVG ДС (`LinkMark.svelte`) и коммитятся; в рантайме растеризатор не нужен. Тесты: чистая функция, проверка пикселей (центр точки, вырез, серый).
- `tooltip_for` расширить: «Trackly Link — N бесед с непрочитанным» (число бесед, D-23; склонение — общая `plural.ts`-логика продублировать в Rust с тестом на 1/2/5/11/21).
- `update_tray` вызывать при смене (состояние связи, число непрочитанных, prefs). На macOS `set_icon` сбрасывает template — использовать уже применяемый `set_icon_with_as_template`.
- **Overlay:** `Window::set_overlay_icon(Some(image))` — **только Windows** (`#[cfg(windows)]`), `None` убирает. **Конфликт с Ф.44:** `skip_taskbar(tray_available)` держит главное окно вне панели задач всегда, пока есть трей (`window_policy.rs`, `main.rs`), поэтому у окна нет кнопки для overlay. Варианты: (A) показывать кнопку, пока окно открыто (`set_skip_taskbar(false)` на show, `true` на hide-в-трей); (B) overlay не делать. D-24 требует overlay → выбран A; **изменение поведения Ф.44/D-20 → подтвердить у пользователя** и покрыть живой проверкой (мигание кнопки при смене skip_taskbar на Windows). [VERIFIED: window_policy.rs; вывод — по коду]
- Значок окна/кнопки панели задач — `Window::set_icon` по выбранному значку (LNK-12 «панель задач»).

### Pattern 8: Сводка после переподключения (ALR-06, D-17)
- Режим «догонка» (`catchingUp`) включается по `trackly-resync` (Rust шлёт после `had_loss` и по `resync_required`) и по сигналу сна (ниже), выключается после обработки ответа `im_sync`/`im_list`. Сообщения, пришедшие в этом режиме, **не** порождают поштучных тостов: считаются в `summary{messages:N, conversations:M, targetConv?}`; элементы с `attention` (упоминание/ответ/@все/добавили) — отдельные карточки (до 3 + «ещё N»), заглушённые беседы вне сводки, кроме пробивших (D-06). Звук — один раз на сводку (D-25).
- Вне режима «догонки» шквал гасится существующим правилом стопки (3 + «ещё N») и объединением подряд идущих из одной беседы.
- Порог (Discretion): окно «догонки» = от ресинка до завершения запроса + 2 с; всплеск вне ресинка — >5 сообщений за 3 с сворачивается в сводку (числа подобрать на живой проверке).
- **Сон ПК:** отдельного события питания в Tauri нет. Цепочка: сокет умирает → сторож (`ws_client.rs`: простой `idle` + ping + `PROBE_TIMEOUT 5 s`) → `Offline` → переподключение → `resync` (LNK-09). Риск: на Windows `std/tokio Instant` может не продвигаться во сне, и сторож «узнает» о мёртвом сокете только через `idle (до 60 с) + 5 с` после пробуждения [ASSUMED]. Страховка недорогая: в Rust сравнить скачок `SystemTime` против `Instant` (разрыв > ~30 с) и принудительно перейти к переподключению; чистая функция `clock_gap(wall_delta, mono_delta)` тестируется на macOS. В webview дополнительно `visibilitychange`/`focus` → `scheduleRefresh`.

### Pattern 9: Снятие и обновление (D-12, D-13)
Элемент стопки = `(conversationId, seq, messageId, rev, kind)`. Снимается, когда: `conversation.lastReadSeq >= seq` (кадр `im_state_changed{scope:'read'}` → `im_list`), сообщение `deleted:true` (после `im_changed` → `im_sync`), открыта эта беседа и окно в фокусе. Правка (`rev` вырос, `editedAtUtc` изменился) — обновляет текст. Реакции — снимаются при `im_reactions_seen`/снятии реакции. Нужна **диффовая** модель «до/после», а не «показать при каждом кадре».

### Pattern 10: Настройки (ALR-07, LNK-12, D-19..D-21)
`link_prefs_get/set` расширяются полями (камелКейс в DTO): `theme: 'system'|'light'|'dark'`, `notifEnabled`, `notifKind: 'own'|'system'`, `notifMode: 'timed'|'sticky'`, `notifSound`, `notifReactions`. `link_prefs_set` уже частичный (`Option`), публикует `StateChanged{scope:'prefs'}` самому пользователю (`im_service.rs:2012`), `onPrefsSignal` в `conversations.svelte.ts` уже есть — Link подписывается так же, как `ChatScreen.svelte` в `ui`. Rust-команда `link_get_prefs`/`fetch_prefs` сейчас нормализует только direction/icon (`normalize_prefs`) — расширить или заменить на `link_api('link_prefs_get')` + нормализацию в JS по белому списку (одна нормализация, не две: убрать дубль и golden-тест).
**Тема.** Сегодня в шапке `link-ui/App.svelte` — переключатель темы через `@trackly/kit` (локальный `setTheme`); по D-20 тема — серверная настройка в «Настройках → Оформление»; до входа — «как в системе». Переключатель из шапки убрать или связать с серверным значением (решение планировщика; ДС §6 допускает дубль «как переключатель в шапке окна»). Применение «сразу» = оптимистичное обновление + запись + кадр `prefs` на остальные места.
**Тема окна уведомления:** окно отдельное — получает `dir`/`theme` в составе `link-notify-state` (CSS-переменные `--lk-*` через `LkRoot`).

### Pattern 11: Браузер (ALR-09, D-14..D-16)
- Остров чата в `ui` (`ChatScreen.svelte`) подключает ту же политику: `startChatBadge` уже запускает `startChatConversations` независимо от экрана; добавить уведомлятор, использующий `appHasFocus`/`showSystemNotification` из `$lib/platform/systemNotify` (проверено: `appHasFocus()` = `document.hasFocus()`, не `document.hidden`; Notification API только при `window.isSecureContext`; `armPermissionPrompt` ловит первый `pointerdown`). Системное уведомление браузера — только когда вкладка не в фокусе.
- Заголовок «(3) Trackly»: `document.title` с числом бесед (D-23); сохранять базовый заголовок, снимать при размонтировании.
- Счётчик «Чат» в `Sidebar.svelte`/`EmployeeLayout.svelte` использует `chatUnreadTotal()` = `unreadTotal()` — **сумму сообщений**; по D-23 нужно **число бесед**, без заглушённых (кроме пробитых). Потребители: `Sidebar.svelte:71`, `EmployeeLayout.svelte:195`, `chatBadge.svelte.ts`, поведенческие гейты на `unreadTotal` (искать `check-chat-*`).
- `unreadStore.svelte.ts` (чаты заявок, Ф.41.5) — **другая подсистема** (request-chat); не смешивать с IM.

### Pattern 12: Звук (ALR-10)
- Два коротких файла, синтезированных детерминированным скриптом (`scripts/gen-link-sounds.mjs`, чистый JS → WAV 16-бит моно, ~0,3–0,6 с, <50 КБ); лицензионно чисто, т.к. создаются в репозитории — [ASSUMED: приемлемо как «свои»]. Встраивать как ассет сборки (vite `?url`) → `media-src`.
- **WebView2/Chromium: `audio.play()` без жеста пользователя блокируется политикой автовоспроизведения** [ASSUMED по поведению Chromium]. Для скрытого окна жестов нет вообще. Варианты: (1) `additional_browser_args("--autoplay-policy=no-user-gesture-required")` у окон Link (сохранив штатные `--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection` — в `wry` они подставляются как умолчание и при своём значении, вероятно, заменяются: сверить [VERIFIED: wry-0.57.3 `webview2/mod.rs:337` `default_args`]); (2) запасной — `PlaySoundW(SND_MEMORY|SND_ASYNC)` из Rust через `windows`/`windows-sys` (уже в графе). Выбор — по живой проверке; план закладывает (1), (2) как запасной.
- Антидребезг: единый `lastSoundAt`, интервал по умолчанию 3 с (Discretion); сводка — один звук; «меня зовут» (mention/reply/@все) играет отдельным звуком и **не** подавляется звуком обычного, пришедшим раньше (приоритет выше).

### Anti-Patterns to Avoid
- **Таймеры-циклы в скрытом главном webview** (автоскрытие, опрос): страница `hidden` троттлится (1 с, а после ~5 мин скрытия — до раза в минуту для цепочек `setTimeout`/`setInterval`) [ASSUMED по Chromium; выше — митигация: таймеры в окне уведомления/Rust]. Одноразовые таймеры от событий (дебаунс) допустимы; добавить в `additional_browser_args` `--disable-features=IntensiveWakeUpThrottling` как страховку после проверки.
- **Дублировать формулу «упоминает меня» в JS**: считать только на сервере (иначе класс «JS-зеркало Rust-формулы»).
- **Новый `check-*.mjs`, не подключённый в `pnpm lint`** и без `--selftest`: `check-lint-selftest-wiring`/`check-gate-coverage` краснят; а «зелёный по своим файлам» при красном пакете — известная ловушка исполнителей.
- **`:focus-within` для hover-панелей** (WebView2) и **порталы без `mountInIsland`** — уроки Ф.50; применимо к меню беседы/«Настройкам» в Link.
- **fetch из webview Link к серверу** — CSP не пустит, `check-link-state.mjs [S4]` запрещает `fetch(` в `link-ui/src/lib`; fetch допустим только внутри общих `packages/*` к схеме `trackly-att`.
- **`spa_fallback` маскирует отсутствующий `/api/` маршрут** ответом `index.html` 200 (урок): новые маршруты регистрировать в `http_route_parity.rs`, `im_http.rs` (список имён) и в allowlist Link, иначе «молча не работает».

## Don't Hand-Roll

| Проблема | Не строить | Использовать | Почему |
|---|---|---|---|
| Закреплённый TLS в запросах из webview | свой fetch/WS в JS | `LinkHttp` (pin + cookie jar) через `link_api` | ADR 0002; JS не может проверить отпечаток |
| Показ окна без кражи фокуса | WinAPI-вызовы руками | `WebviewWindowBuilder::focusable(false)/focused(false)` + `show()` | tao уже ставит `WS_EX_NOACTIVATE` и `SW_SHOWNOACTIVATE` |
| Позиция над треем/панелью задач | эвристики по разрешению | `Monitor::work_area()` + `scale_factor()` + `TrayIcon::rect()` | work area исключает панель задач любой стороны |
| Системное уведомление Windows с кликом | `tauri-plugin-notification` (теряет клик) | `tauri-winrt-notification` по образцу `trackly-app/src/tauri_cmds/system_notify.rs` (выбор AUMID по виду запуска, `Setting()`-проба, `suppressed`) | прецедент Ф.41.5; политика «запрещено политикой → не показывать под любым AUMID» |
| Прочтение «по видимости» | свой IntersectionObserver | `attachReadObserver` + `ReadTracker` (Ф.48) | единое правило D-05/D-08; реакции подключаются к нему же |
| Счёт непрочитанного | подсчёт на клиенте | `unreadCount`/`unreadMentionCount` с сервера | D-07 Ф.48; сервер знает окно видимости |
| Нормализация prefs | вторая реализация | одна нормализация + golden-фикстура | урок JS/Rust зеркала |
| Склонения («3 беседы») | своя функция | `packages/chat/src/policies/plural.ts` (JS), для Rust-подсказки — минимальная функция с тестом 1/2/5/11/21 | типовая ловушка |
| Звуковые файлы | сторонние сэмплы | синтез скриптом в репозитории | лицензия |
| Сессия/401 в прокси | свой refresh | отдавать `UNAUTHORIZED` → `ChatHost.onUnauthorized`; автомат `connection.rs` уже умеет `link_resume`/повторный вход | единый путь |

**Key insight:** почти всё «трудное» уже есть в репозитории в двух местах — механика чатов заявок (`chatNotifications.svelte.ts`, `systemNotify.ts`) и десктопный `system_notify.rs`/`attachments_protocol.rs`. Фаза — это перенос и склейка плюс три серверных факта; самописное допустимо только там, где нативного слоя нет (рендер значков из масок, геометрия окна).

## Runtime State Inventory

Фаза не переименование; но затрагивает хранимое состояние, поэтому проверено явно:

| Category | Items Found | Action Required |
|---|---|---|
| Stored data | `im_members.muted` — колонка есть (V058), значения 0 у всех; `link_user_prefs` — существующие строки без новых колонок; сообщения до V069 не имеют записей в `im_mentions` | миграция с `DEFAULT`; решение по backfill упоминаний (см. Open Questions) |
| Live service config | нет (настройки в БД, не во внешних сервисах) | — |
| OS-registered state | Windows: AUMID/ярлык Start-menu NSIS-установки Link (`org.trackly.link`) для системных тостов; автозапуск Link (Ф.44) | проверить вживую, что тост показывается под AUMID установленного Link |
| Secrets/env vars | cookie сессии и секрет устройства в `LinkHttp`/keyring — прокси их не раскрывает вебвью | гейт `commands_do_not_return_secrets` держит; новые команды не логируют тела |
| Build artifacts | `link-ui/dist` (вшит в exe), `ui/dist` для LAN-браузера (память: stale dist) | после правок `pnpm --dir ui build` и `pnpm --dir link-ui build` перед живой проверкой |

## Common Pitfalls

### Pitfall 1: Миграция без `PRAGMA user_version`
**What goes wrong:** точечные тесты зелёные, `ci-full` — красные десятки тестов. **Why:** урок V050. **How to avoid:** последняя строка `.sql` — `PRAGMA user_version = 68;` (и 69); тест «файл заканчивается user_version» по образцу `link_migration.rs`. **Warning signs:** `user_version` на 1 меньше ожидаемого; до 2026-11-17 новый `.sql` не пересобирал крейт — теперь `build.rs` это закрывает.

### Pitfall 2: Новая мутация вне реестра гейтов
**What goes wrong:** `im_changed_gate` (VERDICTS, позиционная проверка «сигнал ПОСЛЕ `.await` писателя»), `im_http.rs` (перечень имён), `http_route_parity.rs`, `im_dto_golden.rs` (новые поля DTO + общая фикстура `ui/scripts/fixtures/chat-messages/dto-visibility.json`) краснеют или — хуже — пропускают. **How to avoid:** для каждой новой функции с `writer.execute(` — запись в `VERDICTS`; мутационная проверка реального исходника (удалить/переставить публикацию → гейт красный), якорь уникален (урок «якорь мутации обязан быть уникальным»).

### Pitfall 3: `im_sync` без курсора возвращает последнюю страницу
Уведомлятор, берущий дельту закрытой беседы, без стартового курсора получит 50 старых сообщений и устроит шквал. Лечится `lastRev` в DTO + хранение курсора по беседам в уведомляторе; первый запуск после входа — **без уведомлений** (инициализация курсоров из `im_list`).

### Pitfall 4: Главное окно скрыто в трее — страница троттлится
Таймеры/дебаунсы могут запаздывать; кадры IPC из Rust доходят. Правило: решения принимаются по событию; временны́е поведения (6 с, hover) — в окне уведомления; живая проверка «Link в трее 10+ минут → сообщение → уведомление вовремя».

### Pitfall 5: Автозвук блокируется
См. Pattern 12; не принимать «работает в `tauri dev`» (там был жест) — проверять на установленной сборке с окном, скрытым в трее.

### Pitfall 6: Overlay без кнопки панели задач
См. Pattern 7: `skip_taskbar(true)` убивает overlay. Не «чинить» overlay в обход — это решение о поведении окна.

### Pitfall 7: Фокус и клики окна уведомления на Windows
`NOACTIVATE`-окно может при клике всё же перехватить активацию (зависит от `WS_EX_*`/WebView2 дочернего окна) или не получать hover до активации. Закладывать UAT: «Link свёрнут, пользователь печатает в другой программе — уведомление не крадёт ввод; наведение ставит таймер на паузу; щелчок открывает беседу».

### Pitfall 8: Двойные уведомления в нескольких сеансах (RDS)
D-18: показывать везде — не дедуплицировать между сеансами; снятие по серверному курсору. Не вводить «активное устройство».

### Pitfall 9: Uppercase/регистр кода ошибки и 401
`ws`/`client.ts` сравнивает `UNAUTHORIZED` без регистра; прокси обязан отдавать код в согласованной форме. Ошибка 401 в прокси ≠ потеря WS: автомат Link сам перелогинится/`Revoked`; webview только сбрасывает UI-состояние через `onUnauthorized`.

### Pitfall 10: «Зелёное по своим файлам»
Исполнители сдают зелёным гейт, который не гоняли (`pnpm lint` не включает `svelte-check`; clippy/fmt отдельно); `auto_advance` авто-одобряет human-verify. Закладывать в план: явная таблица команд на границу волны (ниже) и отдельный план живой проверки без авто-одобрения.

### Pitfall 11: Приватность
Тексты уведомлений/тестов — только вымышленные («Иванов И.И.», «Петров П.П.»); отчёты UAT обезличивать; грепать перед коммитом (`scripts/check-privacy.mjs`).

## Code Examples

Фрагменты — по подтверждённым сигнатурам репозитория; логика новых функций — эскиз.

### Подключение хоста транспорта (эскиз)
```ts
// packages/transport/src/client.ts — внедряемая Tauri-ветка (по умолчанию = прежнее поведение)
let tauriInvoke: ((name: string, args: Record<string, unknown>) => Promise<unknown>) | null = null;
export function setApiTransport(t: typeof tauriInvoke): void { tauriInvoke = t; }
// в apiCall: if (isTauri) { const run = tauriInvoke ?? defaultInvoke; try { return await run(name, args) as R } … }
```

### Чистая геометрия окна уведомления (эскиз Rust)
```rust
// Source: tauri 2.12.7 Monitor::work_area() -> &PhysicalRect<i32,u32>, scale_factor()
pub fn place(work: Rect, scale: f64, w_logical: f64, h_logical: f64, margin_logical: f64) -> (i32, i32) {
    let (w, h, m) = ((w_logical*scale) as i32, (h_logical*scale) as i32, (margin_logical*scale) as i32);
    (work.x + work.width as i32 - w - m, work.y + work.height as i32 - h - m)
}
```

### Позиционная проверка ввода прокси (эскиз)
```rust
pub fn api_name_allowed(name: &str) -> bool {
    name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
        && (name.starts_with("im_") || name == "link_prefs_get" || name == "link_prefs_set"
            || name.starts_with("attachments_"))
}
```

## State of the Art

| Старый подход | Текущий | Когда | Влияние |
|---|---|---|---|
| Системное уведомление ОС | Своё окно Link + системное по выбору (D-23 Ф.46) | Ф.46 | домены с отключёнными уведомлениями Windows |
| Сумма сообщений в бейдже | Число бесед с непрочитанным (D-23 Ф.51) | эта фаза | меняет `unreadTotal` и потребителей |
| Заглушение только у заявок (`chat_set_muted`) | `im_members.muted` для IM | эта фаза | два независимых механизма |
| Чат-заявки: уведомления без текста (T-41.5-85) | IM: начало текста всегда (D-11) | эта фаза | политика приватности для IM — другая, не переносить T-41.5-85 |

**Deprecated/outdated:** `tauri-plugin-notification` как канал с кликом (теряет `NotificationHandle`, см. шапку `system_notify.rs`); версии в CLAUDE.md (rusqlite 0.39/refinery 0.8) — фактически 0.41/0.10.

## Assumptions Log

| # | Claim | Section | Risk if Wrong |
|---|-------|---------|---------------|
| A1 | `reqwest 0.13` имеет feature `multipart` | Standard Stack | Загрузка вложений из Link потребует ручной сборки multipart-тела |
| A2 | WebView2 блокирует `audio.play()` без жеста; помогает `--autoplay-policy=no-user-gesture-required` | Звук | Звука не будет; запасной путь — `PlaySoundW` |
| A3 | Скрытая страница WebView2 троттлит таймеры (вплоть до 1/мин у цепочек) | Anti-Patterns | Если нет троттлинга — ограничение избыточно, но безвредно |
| A4 | Окно с `WS_EX_NOACTIVATE` получает клики/hover мыши и не крадёт фокус | Окно уведомления | Нужна иная схема показа (например, `SetWindowPos` без активации) |
| A5 | Монитор и позицию трея можно получить через `TrayIcon::rect()` | Окно уведомления | Запасной вариант: основной монитор, правый нижний угол |
| A6 | Instant на Windows не идёт во сне → сторож заметит обрыв не сразу | Сон | Если идёт — страховка `clock_gap` не нужна |
| A7 | Сообщения до V069 не получат записей в `im_mentions` (без backfill) | Server | Старые непрочитанные упоминания не будут подсвечены — приемлемо? **подтвердить** |
| A8 | Правка с новым упоминанием в уже прочитанном сообщении = отдельный сигнал `scope:'mention'` + `attention` | Server | Иная схема: клиентское сравнение `body_json` до/после |
| A9 | Ограничение app-команд для окна «notify» через `AppManifest` | Окно уведомления | Достаточно allowlist в `link_api` и локального контента окна |
| A10 | Показ кнопки панели задач, пока окно открыто, приемлем (меняет Ф.44 D-20) | Overlay | Если нет — D-24 overlay отменяется, остаётся точка в трее |
| A11 | Синтезированные скриптом звуки приемлемы как «свои, лицензионно чистые» | Звук | Нужен другой источник звуков |
| A12 | Виды CSP для просмотрщика вложений (frame-src/media-src) определены по `AttachmentViewer` | Хост вложений | Просмотр PDF/видео в Link не заработает до правки CSP |

## Open Questions (RESOLVED)

1. **Backfill `im_mentions` для старых сообщений.**
   - RESOLVED: D-30 (без backfill)
   - Известно: `body_json` хранит узлы упоминаний; таблицы нет; SQL-разбор дерева хрупок.
   - Неясно: нужна ли подсветка «@» на уже накопленных непрочитанных до обновления.
   - Рекомендация: без backfill; на старых беседах `unreadMentionCount` = только ответы-мне (считаются без таблицы). Подтвердить с пользователем при планировании.
2. **Кнопка панели задач при открытом окне** (A10) — изменение поведения Ф.44; требует явного «да».
   - RESOLVED: D-29 (кнопка видна, пока окно открыто)
3. **Что считается «правка с новым упоминанием»** (A8) — выбрать серверную схему до плана сервера.
   - RESOLVED: план 08 (im_mentions.rev + attentionRev)
4. **Цвет значка трея по направлению:** одно значение на направление (как сегодняшний `tray-normal.ico`) или два (`--lk-brand-on-light/dark` по теме панели задач, нужен опрос `SystemUsesLightTheme` через `winreg`)? ДС перечисляет оба токена; на практике трей — на тёмном/светлом фоне панели. Рекомендация: старт с одного, проверить на Windows 10/11 с обеими темами.
   - RESOLVED: план 11
5. **Выбор способа звука (A2)** — решается живой проверкой; план должен иметь оба пути.
   - RESOLVED: план 09 (autoplay-флаг) + план 25 (запасной PlaySoundW, команда link_play_sound) + крючок setNativeFallback (план 07) и подключение (план 20); живая проверка обоих путей — H6 (план 22)
6. **Список «не пробиваются»:** непрочитанная реакция остаётся в счётчике при выключенном «Уведомлять о реакциях» (D-10)? Рекомендация: **остаётся** (учёт ≠ уведомление; значок реакции у беседы виден), точку в трее не зажигает только при заглушении (D-09); подтвердить.
   - RESOLVED: D-31 (реакция остаётся в счётчике)
7. **Добавление в комнату как отдельная карточка:** формат и признак (`attention:'added'`) — согласовать с прототипом Ф.46.
   - RESOLVED: план 09

## Environment Availability

| Dependency | Required By | Available | Version | Fallback |
|------------|------------|-----------|---------|----------|
| Rust/cargo | сборка, тесты | ✓ | 1.92.0 | — |
| Node | гейты `check-*.mjs`, vite | ✓ | v24.21.0 (локально); **CI на Node 20** | воспроизводить рун-гейты через nvm v20.11.0 (урок CI Node 20 ≠ 24) |
| pnpm | сборка UI | ✓ | 10.17.1 | — |
| `timeout` | прогоны | ✓ | /usr/bin/timeout | — |
| Windows (WebView2, трей, панель задач, AD) | живая проверка | ✗ на dev-macOS | — | отдельная Windows-машина пользователя; всё нативное помечено «UAT Windows» |
| Linux AppIndicator | трей Linux | ✗ | — | вне объёма проверки (best-effort) |

**Missing without fallback:** Windows для проверки окна уведомления, overlay, системного тоста, звука, поведения сна — только вживую у пользователя.

## Validation Architecture

### Test Framework
| Property | Value |
|----------|-------|
| Framework | Rust: `cargo test` (по целям), интеграционные тесты в `crates/*/tests/`; JS: поведенческие гейты `ui/scripts/check-*.mjs` на `_rune-harness.mjs` (Node), без vitest/jest |
| Config file | нет единого; гейты подключаются строкой `lint` в `ui/package.json` / `link-ui/package.json` |
| Quick run command | см. таблицу (по цели) |
| Full suite command | **НЕ запускать** `cargo test --workspace` (4,5–6 ч); сплошной прогон — один раз на границе волны, в фоне, по решению оркестратора. CI-эталон: `ci-full` |

Прочее: `cargo test` — один за раз (память: нет параллельных прогонов); на macOS при ошибке линковки (exit 69) — префикс `DEVELOPER_DIR=/Library/Developer/CommandLineTools`; для `trackly-app` нужны `TRACKLY_AD_MOCK`/`TRACKLY_SNMP_MOCK` и собранный `ui/dist` (память «CI test requirements»).

### Phase Requirements → Test Map
| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|-------------|
| ALR-03 | `im_mute` пишет `muted`, сигнал только себе, чужая беседа → 404/403, DTO `muted` | integration | `cargo test -p trackly-app --test im_mute` | ❌ Wave 0 |
| ALR-03/gate | новая функция в VERDICTS, публикация после `.await` | gate | `cargo test -p trackly-app --test im_changed_gate` | ✅ (дополнить) |
| ALR-05 | упоминание/@все/ответ → `attention`, `unreadMentionCount`; правка с новым упоминанием | integration | `cargo test -p trackly-app --test im_mentions` | ❌ Wave 0 |
| ALR-08 | реакция → строка `im_reaction_unread`, сигнал автору, seen стирает, удаление сообщения стирает | integration | `cargo test -p trackly-app --test im_reaction_unread` | ❌ Wave 0 |
| ALR-02 | `unreadCount`/`unreadMentionCount` в list/sync; заглушённые | integration | `cargo test -p trackly-app --test im_unread` | ✅ (дополнить) |
| LNK-12/ALR-07 | prefs: новые поля, белый список, частичная запись, сигнал `prefs` | integration | `cargo test -p trackly-app --test link_prefs` | ✅ (дополнить) |
| миграции | V068/V069 аддитивны, `user_version` 68/69 | integration | `cargo test -p trackly-infra --test im_notify_migration` | ❌ Wave 0 |
| DTO/маршруты | golden DTO, паритет маршрутов, список имён | gate | `cargo test -p trackly-app --test im_dto_golden` ; `--test http_route_parity` ; `--test im_http` | ✅ (дополнить) |
| доставка | кадры `mute`/`reaction`/`mention` доходят только адресату | integration | `cargo test -p trackly-app --test im_ws_fanout` | ✅ (дополнить) |
| LNK-01 | `link_api`: allowlist, ошибки с `details`, 401→UNAUTHORIZED, таймаут загрузки, пин | integration | `cargo test -p link-app --test api_proxy` (на `common::spawn`) | ❌ Wave 0 |
| LNK-01 | контракт команд (fixture + `generate_handler!`) | contract | `cargo test -p link-app --test commands_contract` | ✅ (обновить fixture) |
| LNK-01 | схема `trackly-att`: парсер пути, заголовки, Range | unit | `cargo test -p link-app --lib att_protocol` | ❌ Wave 0 |
| ALR-01 | геометрия окна `place()` по таблице work_area/DPI | unit | `cargo test -p link-app --lib notify` | ❌ Wave 0 |
| ALR-02/LNK-12 | рендер значка: маска×цвет×состояние; подсказка с числом/склонением | unit | `cargo test -p link-app --lib tray` ; `--lib badge_icons` | ✅ tray / ❌ badge_icons |
| LNK-09 | `clock_gap` (сон) | unit | `cargo test -p link-app --lib` (модуль в connection/ws) | ❌ Wave 0 |
| ALR-01/04/05/06, ALR-11, ALR-10 | политика: кому/как/сводка/снятие/звук (кейсы как N1…N9) | behavior gate | `node ui/scripts/check-chat-notify-policy.mjs --selftest && node ui/scripts/check-chat-notify-policy.mjs` | ❌ Wave 0 |
| ALR-09 | браузер: заголовок «(N) Trackly», фокус vs hidden, secure context | behavior gate | `node ui/scripts/check-chat-browser-notify.mjs [--selftest]` | ❌ Wave 0 |
| LNK-12 | зеркало нормализации prefs ↔ Rust (общая фикстура) | fixture gate | `node ui/scripts/check-link-prefs-mirror.mjs [--selftest]` | ❌ Wave 0 |
| LNK-01/09 | link-ui подключает пакеты, слушает кадры/ресинк, нет `fetch(` | static gate | `pnpm --dir link-ui lint` (дополнить `check-link-state.mjs`) | ✅ (дополнить) |
| ALR-03/D-03 | пункт меню «Заглушить» в `conversationMenu`, серый счётчик, счётчик «Чат» = число бесед | behavior gate | `node ui/scripts/check-chat-menu.mjs` ; `node ui/scripts/check-chat-section.mjs` | ✅ (дополнить) |
| ресинк | новые `onWsResync` в реестре | gate | `node ui/scripts/check-ws-resync-registry.mjs` | ✅ |
| гейтовость | новые гейты подключены/покрыты | gate | `node ui/scripts/check-lint-selftest-wiring.mjs` ; `node ui/scripts/check-gate-coverage.mjs` | ✅ |
| компиляция UI | рантайм-ошибки рун не ловятся — поведенческие гейты обязательны | build | `pnpm --dir link-ui build` ; `pnpm --dir link-ui svelte-check` ; `pnpm --dir ui svelte-check` | ✅ |
| Rust-стиль | fmt/clippy по пакетам | lint | `cargo fmt --all -- --check` ; `cargo clippy -p link-app --all-targets -- -D warnings` ; `cargo clippy -p trackly-app --all-targets -- -D warnings` | ✅ |

**Только живая проверка на Windows (нельзя закрыть автоматикой):** окно уведомления не крадёт фокус и принимает клик/hover; позиция над треем при панели снизу/сверху/сбоку и при DPI 125/150%; два монитора; уведомление при отключённых политикой уведомлениях Windows; системный тост и клик (AUMID установленной сборки); точка трея и подсказка; overlay на кнопке панели задач (и поведение `skip_taskbar`); звуки при окне, скрытом в трее >10 мин; сон/пробуждение → одна сводка; RDS (два сеанса: снятие при прочтении в другом); значок/цвет трея по направлению и значку в светлой/тёмной теме панели задач; вложения (просмотр/загрузка/PDF) через `trackly-att`; «Открыть в Проводнике»; Notification API браузера по HTTPS/localhost и по HTTP (молчание). Чек-лист пунктов должен называть существующий компонент UI и готовить условие воспроизведения дефекта; одобрение через пересказ не принимается.

### Sampling Rate
- **Per task commit:** целевая команда из таблицы (одна `cargo test --test …` или один `node …check-*.mjs`).
- **Per wave merge:** все затронутые `--test`/`--lib` цели пакета + `pnpm --dir link-ui lint && build && svelte-check` + `pnpm --dir ui svelte-check` + нужные `check-*.mjs`; `cargo fmt --check` и `cargo clippy` по затронутым крейтам (отдельными командами).
- **Phase gate:** сплошной `cargo test --workspace -- --test-threads=1` (в фоне, один раз, ~4,5–6 ч) + полный `pnpm --dir ui lint` + живая проверка Windows; только затем `/gsd-verify-work`.

### Wave 0 Gaps
- [ ] `crates/trackly-app/tests/im_mute.rs`, `im_mentions.rs`, `im_reaction_unread.rs`
- [ ] `crates/trackly-infra/tests/im_notify_migration.rs` (user_version 68/69, аддитивность, последняя строка)
- [ ] `crates/link-app/tests/api_proxy.rs` + модульные тесты `notify.rs`, `badge_icons.rs`, `att_protocol.rs`, `clock_gap`
- [ ] `ui/scripts/check-chat-notify-policy.mjs`, `check-chat-browser-notify.mjs`, `check-link-prefs-mirror.mjs` (+ фикстура `ui/scripts/fixtures/…`)
- [ ] фикстура `link_commands.json` обновляется вместе с `COMMAND_NAMES` и `generate_handler!`
- [ ] Framework install: не требуется

## Security Domain

### Applicable ASVS Categories

| ASVS Category | Applies | Standard Control |
|---------------|---------|-----------------|
| V2 Authentication | косвенно | сессия `LinkHttp` не уходит в webview; 401 → `UNAUTHORIZED` |
| V3 Session Management | да | cookie только в jar Rust; webview её не видит |
| V4 Access Control | да | `im_mute`/prefs/реакции — только строка вызвавшего (`user_id` из сессии, не из тела); `im_reactions_seen` проверяет принадлежность сообщений беседе и членство; allowlist команд прокси; окно «notify» без доступа к `link_api` |
| V5 Input Validation | да | белые списки prefs (CHECK в БД + `prefs_set_on`), regex имени прокси-команды, лимиты размера `messageIds`, потолок бесед |
| V6 Cryptography | да | пин сертификата (ADR 0002), ничего своего |
| V8 Data Protection | да | текст сообщений в уведомлении (D-11) — только на экране, без логов (`tracing` запрещён в `commands.rs`); временные файлы не создаются |
| V12/V13 Files & API | да | загрузка через прокси: сервер проверяет тип/размер; путь файла не берётся из URI схемы (только числовой id + `file|thumb`) |

### Known Threat Patterns

| Pattern | STRIDE | Standard Mitigation |
|---------|--------|---------------------|
| Webview (XSS в сообщении) вызывает произвольный `/api/v1/*` через прокси | Elevation | allowlist имён, исключить админские маршруты; CSP без `unsafe-eval`; рендер текста сообщений уже безопасен (`im_doc_xss`, `check-chat-render-safety`) |
| Инъекция HTML через текст в окне уведомления | Tampering | вывод только как текст (`textContent`), отдельный тест/гейт «нет `{@html}` в `notify`» |
| Захват фокуса/ввода окном уведомления | DoS/UX | `focusable(false)`, `show()` без `set_focus` (живая проверка) |
| Утечка текста сообщений в журнал | Info disclosure | нет `tracing` с телом; гейт по `commands.rs`/`notify.rs` |
| Чужой `conversationId` в `im_mute`/`im_reactions_seen` | Elevation/IDOR | членство проверяется в транзакции (по образцу `mark_read`) |
| Перегруз `im_sync`/списком в «догонке» | DoS | дебаунс ресинка (есть, 500 мс), потолок `MAX_CURSORS` |
| Подмена схемы `trackly-att` путём `..`/вложенных сегментов | Tampering | строгий `parse_uri` (`/<digits>/file|thumb`), тесты как в `attachments_protocol.rs` |
| Ссылки в сообщении открывают программы | Tampering | прежний `openExternal` только http(s) (Ф.49) — не менять |

## Sources

### Primary (HIGH confidence)
- Репозиторий (прочитано): `.planning/phases/51-link/51-CONTEXT.md`, `.planning/REQUIREMENTS.md` (ALR/LNK), `CLAUDE.md`, `Cargo.toml`, `Cargo.lock`, `crates/link-app/{Cargo.toml,tauri.conf.json,capabilities/main.json,src/{commands,http_client,runtime,tray,window_policy,connection(ч.),ws_client(ч.),main}.rs,tests/*}`, `crates/trackly-app/src/{services/im_service.rs,services/im_hub.rs,http/im.rs,http/attachments.rs,dto/im.rs,attachments_protocol.rs,tauri_cmds/system_notify.rs}`, `crates/trackly-infra/src/repos/{im_ops.rs,im_sqlite.rs}`, `migrations/V058, V065, V067`, `packages/{chat,attachments,transport,link-design}/src/*` (host, client.ts, ws.ts, realtime/conversations/messages сторы, prefs), `link-ui/src/*`, `ui/src/features/{chat,requests/chat}/*`, `ui/src/lib/platform/systemNotify.ts`, `ui/package.json` (строка lint), `ui/scripts/{_rune-harness,check-chat-notify-behavior,check-gate-coverage}.mjs`, `crates/trackly-app/tests/im_changed_gate.rs`, ДС Ф.46 (§6, §8 «Состояния трея», §10.6, §11, §15).
- Исходники зависимостей в `~/.cargo/registry`: `tauri-2.12.7` (`Window::set_overlay_icon` — Windows-only, `Monitor::work_area`, `TrayIcon::rect`, `WebviewWindowBuilder::{focusable,focused,skip_taskbar,always_on_top,shadow,transparent,additional_browser_args}`), `tao-0.37.3` (`WS_EX_NOACTIVATE` для `focusable(false)`, `SW_SHOWNOACTIVATE`), `wry-0.57.3` (`default_args` WebView2), `tauri-utils-2.9.2` (`additional_browser_args` в конфиге окна).

### Secondary (MEDIUM confidence)
- Память проекта (`MEMORY.md`): уроки по миграциям/user_version, гейтам, WebView2 `:focus-within`, `mountInIsland`, CI Node 20, AUMID портативного запуска, `spa_fallback`, «зелёное по своим файлам», auto-approve human-verify, длительность cargo.

### Tertiary (LOW confidence — требует проверки)
- Поведение Chromium/WebView2: политика автовоспроизведения, троттлинг скрытых страниц, `Instant` во сне на Windows, приём кликов `NOACTIVATE`-окном, фича `multipart` в `reqwest 0.13`, схема ограничения app-команд по окнам.

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH — версии и API сверены с `Cargo.lock` и исходниками.
- Architecture: MEDIUM — слои и серверные факты следуют из кода; окно уведомления, звук, overlay и троттлинг зависят от Windows-поведения.
- Pitfalls: MEDIUM/HIGH — репозиторные (миграции, гейты, `im_sync` без курсора, `skip_taskbar`) подтверждены чтением; платформенные — [ASSUMED].

**Research date:** 2026-12-16
**Valid until:** 2027-01-15 (стабильный стек; версии Tauri/wry могут сдвинуться — перепроверить `Cargo.lock` при планировании)
