# Phase 45: Дистрибуция и автообновление Link - Research

**Researched:** 2026-12-02
**Domain:** Tauri 2 NSIS (currentUser) + самообновление клиента с сервера, minisign/ed25519, Authenticode в CI, каналы сборок на axum/rusqlite, GPO-раскатка
**Confidence:** MEDIUM-HIGH (механика updater/NSIS подтверждена по исходникам и докам; живое поведение «тихая установка + даунгрейд + релонч скрытым» обязано быть подтверждено спайком на Windows)

<user_constraints>
## User Constraints (from CONTEXT.md)

### Locked Decisions

**Подписи и ключи**
- **D-01:** Authenticode — **проектный самоподписанный сертификат «Trackly Link»**, закрытая часть только в секретах CI. CI подписывает им и установленный `trackly-link.exe`, и установщик NSIS во время сборки (подпись встраивается в сборку, а не накладывается после — иначе ломается подпись обновления и exe внутри установщика остаётся неподписанным). Организация раздаёт доверие к публичному `.cer` через GPO («Доверенные корневые ЦС» + «Доверенные издатели»), если ей нужны правила AppLocker по издателю. Сертификат организации в CI не используется: имя организации не должно попасть в публичные артефакты.
- **D-02:** Формулировка DST-03 («внутренним сертификатом организации») **правится** под D-01: подпись проектным сертификатом, доверие к которому организация раздаёт через GPO. Правку REQUIREMENTS.md сделать в этой фазе.
- **D-03:** Пилот показал: AppLocker на целевых ПК нет, окно «Неизвестный издатель» Authenticode не убирает (его снимает `Unblock-File`/зона интрасети). Значит, Authenticode нужна для правил по издателю и доверия, а не для тихой установки; тихая установка не должна от неё зависеть.
- **D-04:** Ключ подписи обновлений ed25519: **закрытый — только в секретах CI**; **открытый вшит и в Link, и в сервер Trackly**. Администратор свой ключ добавить не может: взлом админки не должен давать рассылку произвольного кода. Сервер отклоняет загрузку сборки без действительной подписи (UPD-02), клиент проверяет подпись сам независимо от сервера.
- **D-05:** Ротация ключа обновлений: сборка, подписанная **старым** ключом, несёт **новый** открытый ключ (клиент и сервер принимают список ключей: текущий + следующий). Процедура ротации, хранение ключей и действия при утере/компрометации (переустановка через GPO) описываются в документации (UPD-07). Конкретная схема — по исследованию.

**Обновление у сотрудника**
- **D-06:** Обновление **скачивается тихо** и **ставится само, когда Link в простое**: окно скрыто и нет незавершённого действия сотрудника (черновика, отправки, открытой формы). Иначе — при следующем запуске Link. Вопросов сотруднику нет. После установки Link перезапускается и возвращается в трей в том же состоянии (свёрнутым, если был свёрнут).
- **D-07:** Установка **полностью тихая**: без окон NSIS и без тостов. Новая версия видна только в служебной строке/«О программе».
- **D-08:** О новой версии Link узнаёт тремя путями: **сигнал по WS** при смене назначенной сборки (со случайной задержкой, чтобы сотни ПК не качали одновременно), **проверка при старте** и **редкий опрос** (раз в несколько часов) как страховка.
- **D-09:** Автообновление — **только Windows** (решение вехи). На macOS/Linux проверки обновлений нет.
- **D-10:** Обновление при самоподписанном TLS идёт **только через закреплённый SPKI-пин** (ADR 0002, вся сеть в Rust-части). Выбор между `tauri-plugin-updater` и собственным загрузчиком с проверкой подписи — за исследованием/спайком (стоит в ROADMAP).

**Сборки, каналы, откат**
- **D-11:** CI публикует **релиз GitHub `link-vX.Y.Z`** (установщик + подпись обновления + артефакты mac/Linux). Администратор скачивает установщик и **загружает файлом в разделе «Link»**; серверу доступ в интернет не нужен.
- **D-12:** **Сервер решает, какую сборку ставить; даунгрейд разрешён.** Клиент ставит ту сборку, что назначена его каналу, если её версия отличается от установленной, — даже если она старше. Откат канала = администратор выбирает прежнюю сборку из списка (UPD-06). Выведенный из тестового канала клиент сам возвращается на стабильную сборку. **ADR 0004 правится** («откат = выпуск с большим номером» заменяется на это решение).
- **D-13:** Номера сборок **без суффиксов** каналов (никаких `-test`/`-beta`). Канал — только назначение на сервере. Проверенную в тестовом канале сборку администратор просто назначает стабильному каналу — та же сборка, тестировщики ничего не перекачивают (UPD-05).
- **D-14:** Канал вычисляется на сервере: назначение **компьютеру** приоритетнее назначения **пользователю** (UPD-04, ADR 0004); на RDS канал компьютера относится ко всему RDS-хосту. Клиент стабильного канала нигде — в интерфейсе, номерах версий, ответах сервера, логах — не получает упоминаний о других каналах (UPD-05): ответ сервера содержит только «твоя сборка».
- **D-15:** Если тестовому каналу сборка не назначена, его участники получают стабильную.

**Раздел «Link» (Trackly)**
- **D-16:** Новая вкладка **«Сборки»** в разделе «Link»: список загруженных сборок; у каждого канала — текущая сборка и действие «Назначить…»; у тестового канала — **состав**: пользователи и компьютеры, добавление через поиск, удаление.
- **D-17:** Список клиентов (ADM-02) — **доращивание вкладки «Компьютеры»**, новых вкладок не плодить: добавить столбцы «Канал» (и откуда: компьютер/пользователь) и «Версия → целевая», чтобы видеть отстающих. Пользователь, последний вход и отзыв/запрет уже есть (Фаза 44).
- **D-18:** В разделе «Link» администратор может **скачать установщик текущей стабильной сборки** для ручной установки вне домена (DST-02).

**Установка и GPO**
- **D-19:** Адрес сервера, отпечаток и SPN на доменных ПК задаются **политикой HKLM через GPO** (ключ политики, для пользователя только чтение) — второй источник `ConfigSource`, заложенный в Фазе 44 (D-26 Фазы 44). Машинный `link.toml` остаётся; вне домена — код-приглашение (Фаза 44). Установщик **одинаковый для всех**, без вшитых адресов (DST-05). Приоритет источников (HKLM vs машинный `link.toml`) — решает планировщик, машинные источники побеждают пользовательский целиком.
- **D-20:** Первая установка на доменных ПК — **скрипт входа GPO берёт установщик с шары** (как в пилоте: имя сервера без точек, `Unblock-File`); любая установленная версия дальше сама обновляется до сборки своего канала. Сервер Trackly установщики раздаёт только администратору (D-18) и обновления клиентам.
- **D-21:** CI в том же процессе `release-link.yml` выпускает также **неподписанный DMG (Apple Silicon) и AppImage** (DST-04); в документации — обход Gatekeeper и ручное обновление.
- **D-22:** Инструкция раскатки (документация) покрывает: шару и скрипт входа, ключ политики HKLM (административный шаблон или Preferences — на усмотрение), доверие к `.cer` проекта через GPO, правило AppLocker по издателю (на случай появления), хранение и ротацию ключей. Без реальных данных организации — только placeholder'ы.

**Проверка**
- **D-23:** Сквозной сценарий 0.0.1→0.0.2 (и откат обратно) проверяется **живьём на Windows** без прав администратора; раскатка GPO на доменных ПК — тоже живая проверка (UAT). Мок не считается проверкой.

### Claude's Discretion
- Хранилище сборок на сервере (каталог рядом с БД по образцу вложений, лимиты размера), схема таблиц сборок/назначений, формат ответа эндпоинта обновлений.
- Величина случайной задержки и период опроса (D-08).
- Определение «простоя» для D-06 (в пределах: окно скрыто, нет черновика/отправки).
- Механика подписи в CI (`signCommand` Tauri или эквивалент), формат хранения секретов CI.
- Порядок волн; спайк updater+пин+даунгрейд идёт первым.

### Deferred Ideas (OUT OF SCOPE)
- Минимальная версия клиента (сервер не пускает слишком старый Link) — отложено.
- Сервер сам тянет сборки из GitHub Releases — отвергнуто в пользу загрузки файлом (D-11).
- Автообновление macOS/Linux — вне вехи.
- Чат и всё, что касается сообщений (Фазы 47–52).
</user_constraints>

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|------------------|
| DST-01 | Установка GPO (скрипт входа), без прав администратора ПК | NSIS `currentUser`, `/S` без `/D=`; `docs/pilot/install-silent.ps1` как основа; HKLM-политика читается обычным пользователем (раздел HKLM) |
| DST-02 | Ручная установка вне домена тем же установщиком | Тот же NSIS; админ скачивает текущий stable из раздела «Link» (D-18); код-приглашение Фазы 44 |
| DST-03 | Authenticode (формулировка правится по D-02) | Tauri `bundle.windows.signCommand` подписывает exe, uninstaller и установщик в бандлере; секреты PFX в CI; правка REQUIREMENTS.md |
| DST-04 | macOS/Linux вручную + автозапуск | Автозапуск уже есть (`autostart.rs`); CI-матрица DMG/AppImage в `release-link.yml` |
| DST-05 | Адрес/отпечаток не вшиты | Источник HKLM (`SOFTWARE\Policies\...`) + `link.toml` + приглашение; установщик одинаков |
| UPD-01 | Самообновление без прав администратора | Собственный загрузчик через `LinkHttp` с пином + тихий NSIS `/S /UPDATE /R` (currentUser) |
| UPD-02 | Клиент и сервер проверяют подпись | minisign (ed25519) через `minisign-verify`; подписанный дескриптор релиза + sha256 установщика |
| UPD-03 | Загрузка сборки и назначение каналу | multipart-загрузка, таблицы V061, блоб-хранилище по образцу вложений |
| UPD-04 | Тест-канал: пользователи и компьютеры, компьютер приоритетнее | таблица назначений (kind, subject, channel); SQL/Rust-резолвер |
| UPD-05 | Клиент stable не видит других каналов | ответ только «твоя сборка», загрузка авторизована по resolved-сборке, канал-нейтральные имена/логи |
| UPD-06 | Откат канала | назначение любой прежней сборки; клиенты ставят «отличную от установленной» (даунгрейд) |
| UPD-07 | Отдельный CI, ключи и ротация задокументированы | `release-link.yml` расширяется; гейт `check-release-isolation` придётся править; схема ротации и документ |
| ADM-01 | Раздел «Link»: сборки и каналы | вкладка «Сборки» в `LinkPage.svelte` |
| ADM-02 | Список клиентов + отзыв | доращивание `ComputersTab` (столбцы канал/версия→целевая) |
</phase_requirements>

## Summary

Основная техническая развилка фазы — «`tauri-plugin-updater` или свой загрузчик». Проверено по исходникам плагина 2.14.1: он использует `reqwest 0.13` (та же версия, что у `link-app`) и даёт `configure_client`, т.е. закреплённый SPKI-пин технически подключаем; даунгрейд решается `version_comparator`; подпись — minisign через `minisign-verify 0.3`. Но плагин: (1) принимает один `pubkey` — список «текущий + следующий» (D-05) не поддерживает; (2) запускает установщик через `ShellExecuteW` и вызывает `std::process::exit(0)` сам — это обходит наш выход через `AppControl` и контроль «простоя»; (3) не умеет авторизовать загрузку устройством по нашей схеме (только статические заголовки), и сборку надо привязать к устройству. Рекомендация: **собственный загрузчик на `LinkHttp` + `minisign-verify` + запуск NSIS `/S /UPDATE /R /ARGS --minimized`**. Это ~200 строк Rust, всё под тестами; плагин остаётся запасным вариантом, если спайк найдёт неожиданность. Спайк идёт первой волной и подтверждает три факта живьём на Windows: тихая установка из работающего Link, даунгрейд (`allowDowngrades`), релонч скрытым.

Подпись обновления: `tauri signer sign` выдаёт minisign-подпись (ключ-пара — `tauri signer generate`). Чтобы привязать версию к подписи (у `tauri signer sign` нет `--trusted-comment`), подписывается **дескриптор релиза** (`link-release.json`: version, sha256, size, имя файла), а не только сам exe; клиент и сервер проверяют подпись дескриптора и затем sha256 скачанного установщика. Authenticode — независимый слой (D-03): ставится `signCommand`'ом Tauri (бандлер сам подписывает main exe, uninstaller и установщик), sha256 для дескриптора считается уже по подписанному установщику.

Каналы живут на сервере: таблицы сборок, назначений и состояния каналов (миграция V061), блоб-хранилище сборок (экземпляр существующего `AttachmentStore` в каталоге рядом с БД), эндпоинт проверки, авторизованный заголовками устройства (как `link_device_status`), и адресный WS-сигнал через `LinkHub`. Главные ловушки: гейт `check-release-isolation` запрещает всё, что нужно для публикации релиза (правится вместе с workflow); WS у Link существует только после входа пользователя (проверка при старте и опрос обязаны работать на одних заголовках устройства); обновление `client_version` сейчас пишется только при enroll.

**Primary recommendation:** Собственный загрузчик (пин через `LinkHttp`, подпись `minisign-verify`, подписанный дескриптор + sha256), Tauri NSIS `currentUser` с `signCommand`, каналы как назначения на сервере; спайк на Windows — волна 0.

## Architectural Responsibility Map

| Capability | Primary Tier | Secondary Tier | Rationale |
|------------|-------------|----------------|-----------|
| Подпись обновлений (ed25519/minisign), Authenticode | CI (release-link.yml) | — | Закрытые ключи только в секретах CI (D-01, D-04) |
| Проверка подписи при загрузке сборки (UPD-02) | API / Backend (trackly-app) | — | Сервер отклоняет сборку без действительной подписи; ключи вшиты |
| Хранение сборок и блобов | Database / Storage (SQLite + каталог рядом с БД) | API | Переносимо с portable-БД; по образцу вложений |
| Вычисление канала (компьютер > пользователь, fallback на stable) | API / Backend | — | Клиент не знает о каналах (UPD-05) |
| Проверка/скачивание обновления, проверка подписи, установка | Клиент Link (Rust-часть) | — | Вся сеть в Rust (ADR 0002); webview сети не видит |
| Определение «простоя» | Клиент Link (Rust + webview-флаг «занят») | — | Окно скрыто (Rust) + черновик/отправка (webview сообщает счётчик) |
| Сигнал о новой сборке | API (WS, адресно по устройству) | Клиент | Без широковещания: UPD-05 и нагрузка |
| Источник конфига HKLM | Клиент Link (Rust, `cfg(windows)`) | GPO (домен) | Второй `ConfigSource` (D-19) |
| Список сборок, каналы, состав, список клиентов | Browser/Client (Svelte, `ui/`) | API | Админ-UI в Trackly |
| Раскатка (шара, скрипт входа, GPO) | Документация + `docs/pilot` скрипты | — | Нет кода сервера; ручная живая проверка |

## Standard Stack

### Core
| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| `minisign-verify` | 0.3.0 (crates.io, автор jedisct1) | Проверка minisign-подписей на клиенте и на сервере | Без зависимостей; та же либа, что внутри `tauri-plugin-updater` [CITED: plugin Cargo.toml `minisign-verify = "0.3"`] |
| `tauri` + `tauri-build` | 2.x (локфайл 2.11.2/2.12.7) | Оболочка, NSIS-бандлер, `signCommand` | Уже в стеке |
| `@tauri-apps/cli` | в lockfile 2.11.2 (npm latest 2.13.0) | `tauri build`, `tauri signer generate/sign` | Уже закреплён; CLI закреплён версией из lockfile в CI |
| `winreg` | 0.56.0 (уже в Cargo.lock транзитивно) | Чтение HKLM-политики на Windows | Уже в графе; только `cfg(windows)` |
| `reqwest` 0.13 (rustls-no-provider) | уже в workspace | Скачивание по `LinkHttp` с пином | ADR 0002; `bytes_stream` для потоковой записи в файл |
| `axum` 0.8 (`Multipart`, `Body::from_stream`) | уже | Загрузка/выдача сборок | Паттерн вложений (`http/attachments.rs`) |
| `rusqlite` + refinery | уже (миграция V061) | Таблицы сборок/назначений | Единый writer, `PRAGMA user_version = 61` последней строкой |
| `semver` | уже транзитивно (Cargo.lock) | Разбор/нормализация версий сборок | Версия — только `X.Y.Z` без суффиксов (D-13); сравнение — на равенство |

### Supporting
| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| `tauri-plugin-updater` | 2.14.1 (стабильная 2.x; `cargo search` первой строкой показывает 3.0.0-alpha — не брать) | Запасной путь | Только если спайк опровергнет собственный загрузчик |
| `sha2` | уже | sha256 установщика и дескриптора | Всегда |
| `tempfile` | уже | Запись загрузки во временный файл + атомарный rename | Сервер и клиент |
| `tokio-util` `CancellationToken` / `mpsc` | уже | Адресный WS-сигнал в `LinkHub` | Для update_hint |

### Alternatives Considered
| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| Свой загрузчик | `tauri-plugin-updater` + `configure_client` (пин) + `version_comparator` (даунгрейд) | Меньше кода, но один `pubkey` (ротация D-05 — через пересборку updater'а на каждый ключ), `process::exit(0)` в обход нашего завершения, заголовки устройства статичны. Остаётся fallback |
| Подпись дескриптора | Подпись только установщика (`createUpdaterArtifacts`) | Нет привязки версии к подписи: старый подписанный exe можно выдать за «новую» версию; trusted comment у `tauri signer sign` не задаётся |
| `winreg` | `windows-registry` 0.6.1 (тоже в локфайле) | Любой подойдёт; `winreg` проще для чтения строк |

**Installation:**
```bash
# crates/link-app/Cargo.toml и crates/trackly-app/Cargo.toml
cargo add minisign-verify@0.3 -p link-app
cargo add minisign-verify@0.3 -p trackly-app
# winreg только под cfg(windows) в link-app (уже в Cargo.lock)
```

**Version verification:** `cargo info minisign-verify` → 0.3.0, MIT, репозиторий github.com/jedisct1/rust-minisign-verify [VERIFIED: cargo info, 2026-12-02]. `cargo search winreg` → 0.56.0. `tauri-plugin-updater` stable = 2.14.1 [CITED: github.com/tauri-apps/plugins-workspace plugins/updater/Cargo.toml].

## Package Legitimacy Audit

| Package | Registry | Age | Downloads | Source Repo | slopcheck | Disposition |
|---------|----------|-----|-----------|-------------|-----------|-------------|
| minisign-verify | crates.io | годы (автор jedisct1, зависимость официального tauri-plugin-updater) | высокие | github.com/jedisct1/rust-minisign-verify | недоступен для crates (slopcheck поддерживает PyPI/npm; `--json` не принят) | Approved по [CITED], но помечен [ASSUMED] по правилам провенанса → планировщик ставит `checkpoint:human-verify` на добавление зависимости |
| winreg | crates.io | годы | высокие | github.com/gentoo90/winreg-rs | как выше | Уже в Cargo.lock (транзитивно) — [VERIFIED: Cargo.lock] |
| tauri-plugin-updater | crates.io | официальный `plugins-workspace` | — | github.com/tauri-apps/plugins-workspace | как выше | Не добавляется (fallback) |

**Packages removed due to slopcheck [SLOP] verdict:** none
**Packages flagged as suspicious [SUS]:** none (slopcheck для crates не применим; `cargo info` подтвердил существование, а происхождение подтверждено как зависимость официального плагина Tauri).

## Architecture Patterns

### System Architecture Diagram

```
 CI (release-link.yml, тег link-vX.Y.Z)
   build NSIS (signCommand -> Authenticode: exe, uninstaller, installer)
   -> link-release.json {version, sha256(installer), size, file}
   -> tauri signer sign (minisign, ключ только в секретах CI) -> link-release.json.sig
   -> GitHub Release link-vX.Y.Z (+ DMG, AppImage неподписанные)
                |  админ скачивает вручную
                v
 Админ (Trackly UI, «Link» > «Сборки») --multipart: installer + json + sig--> axum link_builds_upload
                                                            |
        проверка: minisign(json) по списку вшитых ключей; sha256(installer)==json.sha256; version X.Y.Z; уникальность
                                                            v
                         SQLite (link_builds, link_channel_state, link_channel_assignments)
                         + блоб-хранилище <db_dir>/link-builds/<sha256>
                                                            |
  назначение канала (admin) -> commit -> LinkHub.hint(device ids) -> WS {"type":"update_hint"} (только затронутым)
                                                            |
 Link (Windows)                                             v
  триггеры: старт | WS-hint (+jitter) | опрос раз в N ч
   -> POST link_update_check (заголовки устройства, currentVersion)  [пин SPKI]
        сервер: пишет client_version/last_seen; резолвит канал (устройство > пользователь > stable)
        <- 204 | {version, sha256, size, descriptor, signature}   (без слова «канал»)
   -> если version != текущая: GET link_update_download?sha256=... (только своя resolved-сборка)
   -> потоковая запись во временный файл, sha256, minisign(descriptor) по списку ключей, descriptor.sha256 == sha256
   -> ждать «простоя» (окно скрыто, busy==0) или следующего старта
   -> spawn installer `/S /UPDATE /R /ARGS --minimized` (detached) -> app.exit(0)
   -> NSIS: убивает остатки процесса, перезаписывает файлы, RunAsUser relaunch
```

### Recommended Project Structure
```
crates/link-proto/src/
├── update.rs            # DTO ответа check (без поля канала), имена заголовков/кодов
crates/link-app/src/
├── update/              # mod: checker.rs (триггеры, jitter), download.rs, verify.rs (minisign список ключей), install.rs (spawn NSIS), idle.rs (BusyGuard)
├── config.rs            # + PolicyConfigSource (HKLM, cfg(windows), читатель за трейтом для тестов)
crates/trackly-app/src/
├── services/link_build_service.rs   # загрузка, проверка, хранение, назначения, резолвер канала
├── http/link.rs                     # + admin_router (builds_*) и device-маршруты update_check/update_download
├── server/link_hub.rs               # + адресный update_hint
migrations/V061__link_builds.sql
ui/src/features/link/BuildsTab.svelte (+ linkApi.ts, ComputersTab.svelte столбцы)
.github/workflows/release-link.yml   # расширяется; scripts/link-sign.ps1, scripts/link-release-descriptor.mjs
docs/LINK-DEPLOY.md                  # раскатка, ключи, ротация, GPO
```

### Pattern 1: Подписанный дескриптор релиза + sha256
**What:** Подписывается небольшой JSON `{"version":"0.0.2","file":"...-setup.exe","sha256":"<hex>","size":N}`; клиент проверяет подпись JSON, затем сверяет sha256 скачанного файла.
**When to use:** Всегда — привязывает версию к подписи, подпись небольшая, проверка потоковая.
**Example:**
```rust
// Source: механика minisign-verify, повторяет verify_signature в tauri-plugin-updater
// (base64 от всего текста .pub/.sig, как их печатает `tauri signer`)
use minisign_verify::{PublicKey, Signature};
use base64::{engine::general_purpose::STANDARD, Engine};

fn decode_tauri_text(b64: &str) -> Result<String, VerifyError> {
    let raw = STANDARD.decode(b64.trim()).map_err(|_| VerifyError::Format)?;
    String::from_utf8(raw).map_err(|_| VerifyError::Format)
}

/// Принимает ЛЮБОЙ ключ из вшитого списка; key id подписи выбирает ключ.
pub fn verify_descriptor(keys: &[&str], descriptor: &[u8], sig_b64: &str) -> Result<(), VerifyError> {
    let sig = Signature::decode(&decode_tauri_text(sig_b64)?).map_err(|_| VerifyError::Format)?;
    for k in keys {
        let pk = PublicKey::decode(&decode_tauri_text(k)?).map_err(|_| VerifyError::Format)?;
        if pk.verify(descriptor, &sig, true).is_ok() { return Ok(()); }
    }
    Err(VerifyError::BadSignature)
}
```

### Pattern 2: Запуск установщика и выход
**What:** Установщик скачан в каталог данных приложения (не %TEMP%-имя по предсказуемой схеме — `app_local_data_dir()/updates`), проверен, затем:
```rust
// Windows: отдельный процесс без окна; приложение выходит через AppControl (не process::exit)
use std::os::windows::process::CommandExt;
const CREATE_NO_WINDOW: u32 = 0x0800_0000; const DETACHED_PROCESS: u32 = 0x0000_0008;
std::process::Command::new(&installer)
    .args(["/S", "/UPDATE", "/R", "/ARGS", "--minimized"]) // /ARGS и /R: см. «Pitfall 3»
    .creation_flags(CREATE_NO_WINDOW | DETACHED_PROCESS)
    .spawn()?;
control.exit(0); // AppControl: TauriControl -> app.exit
```
Аргументы NSIS-шаблона Tauri: `/UPDATE` (режим обновления: деинсталляция при обновлении не трогает ярлыки/автозапуск/данные), `/R` и `/ARGS` (релонч `RunAsUser` — только в тихом/passive режиме), `/S` (встроенная тишина NSIS) [CITED: tauri-bundler installer.nsi].

### Pattern 3: Резолв канала на сервере
**What:** Назначения `(kind ∈ {device,user}, subject_id, channel ∈ {stable,test})`. Правило: назначение устройства, иначе назначение `last_user_id`, иначе stable. Сборка = `channel_state[channel].build_id`; если у `test` пусто — сборка stable (D-15). Ответ — всегда «твоя сборка».
**Example:**
```rust
fn resolve_target(dev: &DeviceRow, a: &Assignments, st: &ChannelState) -> Option<BuildId> {
    let ch = a.device(&dev.id).or_else(|| dev.last_user_id.and_then(|u| a.user(u))).unwrap_or(Channel::Stable);
    st.get(ch).or_else(|| st.get(Channel::Stable)) // D-15
}
```

### Pattern 4: HKLM как ConfigSource
`PolicyConfigSource` за трейтом `ConfigSource` (`kind()` = `SourceKind::Machine` либо новый `Policy`); читает `HKLM\SOFTWARE\Policies\Trackly\Link` значения `Server`, `PinSha256`, `Spn` (REG_SZ). В `resolve(&[policy, machine_file, user_file])` порядок «политика > машинный файл > пользовательский»; политика с невалидным значением — `Invalid` (не подменять молча, как для битого машинного файла). Читатель реестра инъектируется (трейт), чтобы тесты шли на macOS.

### Anti-Patterns to Avoid
- **Подпись установщика «после» сборки поверх Authenticode:** Authenticode меняет байты; sha256 дескриптора считать только по финальному подписанному файлу.
- **Канал в именах/логах/ответах клиента:** имя блоба = sha256; в клиентском логе писать только версии.
- **Скачивание «по версии» любым устройством:** `update_download` отдаёт только resolved-сборку этого устройства.
- **Вызов `process::exit` из загрузчика:** обходит `AppControl` и сохранение состояния окна.
- **Прямая запись `client_version` из хендлера:** только через writer сервиса.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Проверка ed25519/minisign | Своя криптография | `minisign-verify` | Формат minisign (key id, prehash, trusted comment) |
| Подписание в CI | Свой ed25519-signer | `tauri signer generate/sign` (из закреплённого CLI) | Формат совместим с `minisign-verify`; секрет через `TAURI_SIGNING_PRIVATE_KEY` |
| NSIS-установщик/обновление на месте | Свой инсталлятор | Tauri NSIS `currentUser` + `/UPDATE` | Ярлыки, uninstall-запись, автозапуск сохраняются |
| Authenticode | Свой подписчик | `signtool` через `signCommand` | Бандлер подписывает exe, uninstaller, installer |
| Блоб-хранилище | Новое | `AttachmentStore` (content-addressed, `.tmp`, hash-gate) | Готово: путь строится только из валидного хэша |
| HTTP/TLS-пин | Второй клиент | `LinkHttp` (+ стриминг) | Один пин-конфиг, ADR 0002 |
| Сравнение версий | Парсер | `semver` / равенство строк `X.Y.Z` | D-12: достаточно «отличается» |

**Key insight:** Фаза — сборка уже существующих кирпичей (пин-клиент, блоб-хранилище, LinkHub, `ConfigSource`, NSIS currentUser). Новый код — проверка подписи, резолвер каналов и оркестрация «простоя».

## Runtime State Inventory

Фаза не rename/refactor/миграция строк; но правит ADR/REQUIREMENTS и добавляет схему. Категории:

| Category | Items Found | Action Required |
|----------|-------------|------------------|
| Stored data | `link_devices.client_version` пишется только при enroll | Обновлять при каждом `update_check` (иначе «версия → целевая» врёт); миграция V061 новая, существующие таблицы не перестраивать (урок V042) |
| Live service config | Нет | — |
| OS-registered state | Установленные пилотные Link (0.1.0, `NotSigned`) на 2 ПК; Run-ключ автозапуска | Первое обновление пилотных — переустановка/обновление; подпись у них неподписана — на проверку подписи обновления это не влияет |
| Secrets/env vars | Новые секреты CI: ключ minisign (+ пароль), PFX сертификата (base64 + пароль) | Создать вручную, описать в `docs/LINK-DEPLOY.md` без значений |
| Build artifacts | `release-link.yml` dry-run + гейт `check-release-isolation.mjs` (запрещает `tagName`, `contents: write`, `gh release`) | Обновить workflow и гейт (+ его selftest-мутанты) вместе |

## Common Pitfalls

### Pitfall 1: Гейт изоляции блокирует публикацию релиза
**What goes wrong:** `scripts/check-release-isolation.mjs` правило [I4] запрещает `contents: write`, `tagName`, `gh release`, `softprops`, `createRelease` в `release-link.yml` — выпуск D-11 красным уронит ci-fast.
**Why:** Гейт писался под dry-run Фазы 42.
**How to avoid:** Переписать [I4]: разрешить публикацию, но ТОЛЬКО с тегом `link-v*` (`gh release create "$GITHUB_REF_NAME"` либо `tagName: link-v${{ env.VERSION }}`), оставить [I1]–[I3], [I5], [I6]; обновить selftest-мутантов (мутатор требует ровно одно вхождение якоря). Публиковать под `permissions: contents: write` только в job публикации.
**Warning signs:** ci-fast красный на шаге изоляции сразу после правки workflow.

### Pitfall 2: WS у Link существует только после входа
**What goes wrong:** `ws_auth_middleware` требует сессию с identity; не вошедший Link сигнала не получит.
**How to avoid:** Проверка при старте и редкий опрос работают на заголовках устройства (`x-link-device`/`x-link-secret`, как `link_device_status`), без сессии. WS-hint — ускоритель, не единственный канал. Не вешать обновление на WS.

### Pitfall 3: Релонч и скрытое состояние
**What goes wrong:** `/R` релонч NSIS работает только в тихом/passive режиме; без `/ARGS --minimized` Link после обновления откроет окно (нарушение D-06/D-07).
**How to avoid:** Спайк: `/S /UPDATE /R /ARGS --minimized`; если окно было открыто — передавать без `--minimized`. Автозапуск уже использует `MINIMIZED_ARG = "--minimized"` (`autostart.rs`). Проверить, что `single-instance` не отбивает релонч (старый процесс уже вышел).

### Pitfall 4: Даунгрейд внутри NSIS
**What goes wrong:** В шаблоне NSIS Tauri при `ALLOWDOWNGRADES=false` и режимах silent/passive/`/UPDATE` установщик **прерывается** на более старой версии.
**How to avoid:** Явно `bundle.windows.allowDowngrades: true` в `tauri.conf.json` (в документации конфига значение по умолчанию `true`, но фиксируем явно) и тест «0.0.2 → 0.0.1» в спайке/UAT [CITED: installer.nsi, v2.tauri.app/reference/config].

### Pitfall 5: Подпись Authenticode меняет sha256
Дескриптор считается по финальному подписанному `-setup.exe`; шаг генерации дескриптора после сборки и подписи, до загрузки артефактов.

### Pitfall 6: Секреты в `signCommand`
`signCommand` в виде строки делится по пробелам и видна в логах; пароль PFX в аргументах опасен. Использовать объектную форму `{cmd,args}` и скрипт `scripts/link-sign.ps1`, читающий PFX/пароль из env (секреты GitHub маскируются). `%1` подставляется путём подписываемого файла [CITED: v2.tauri.app/reference/config].

### Pitfall 7: Самоподписанный Authenticode и timestamp
Без RFC3161-метки подпись «умрёт» с истечением сертификата. Брать сертификат с долгим сроком (≥ 5–10 лет) и `/tr`+`/td sha256`; описать перевыпуск сертификата и раздачу нового `.cer` через GPO в документации. [ASSUMED: URL службы времени и срок].

### Pitfall 8: Загрузка отдаёт сборку не того канала
Эндпоинт скачивания, принимающий версию/sha, позволяет stable-клиенту (или злоумышленнику с секретом устройства) скачать тестовую сборку и узнать о её существовании. Скачивание — только `resolve_target(device).sha256`, иначе 404.

### Pitfall 9: Стадо (сотни ПК качают одновременно)
Сервер: семафор на одновременные загрузки (503 + `Retry-After`), клиент: jitter при hint (0–N мин), повтор с backoff (есть `backoff.rs`), опрос с случайным сдвигом. Rate-limit `own_governor` (1/с, burst 5 по IP) — делать отдельную корзину для update_check, чтобы не ломать enroll/login.

### Pitfall 10: Новые мутации и гейты проекта
Новые write-site'ы `link_service` обязаны вызывать `broadcast_link_changed`; реестровые гейты (`entities_changed_gate`, write-site/INV) и `export_bindings` (specta `bindings.ts` для `LinkDeviceRowDto`) ловят забытое только в CI. Прогнать `app_gates` и `export_bindings` до коммита. Миграция: **последняя строка `PRAGMA user_version = 61;`** (иначе 10 красных в ci-full); новый `.sql` — не править V060.

### Pitfall 11: Ротация ключа и порядок выкатки
Сервер проверяет подпись при загрузке, значит сервер Trackly должен знать новый ключ **раньше**, чем админ загрузит сборку, подписанную им. См. схему ротации ниже.

### Pitfall 12: Linux/macOS CI
AppImage-бандлер качает инструменты из GitHub releases без повторов (504): повторить «Pre-fetch AppImage tools with retries» из `release.yml`; DMG — `retryAttempts: 1`. apt-зависимости (webkit2gtk-4.1, ayatana-appindicator для `tray-icon`) скопировать из `release.yml`.

## Схема ротации ключа обновлений (D-05)

Клиент и сервер хранят вшитый **список** публичных ключей `[current, next]` (константа в `link-proto`, общая для обоих; минимальное расхождение клиент/сервер исключено). Проверка принимает любой ключ списка.
1. Сгенерировать K2 (`tauri signer generate`), положить в секреты CI как «следующий» (хранится офлайн-копия).
2. Выпустить Trackly (сервер) со списком `[K1, K2]` и Link R1, подписанный **K1**, со списком `[K1, K2]`. Раздать R1 всем (проверять по ADM-02, что все клиенты ≥ R1).
3. Переключить подпись CI на K2; выпускать Link R2 (подписан K2) со списком `[K2, K3]`. Клиенты R1 примут (K2 в списке).
4. Клиенты, пропустившие R1 (только K1 в списке), K2-сборку не примут — для них вернуться через промежуточный релиз K1 либо переустановка через GPO.
5. Утеря/компрометация K1: подпись K1 больше не принимается после шага 3 для обновлённых; для остальных — переустановка установщиком через GPO (установщик вшивает актуальный список).
Хранение: закрытый ключ — секрет репозитория (`TAURI_SIGNING_PRIVATE_KEY`, + пароль) и офлайн-копия в хранилище организации; PFX Authenticode — отдельный секрет, не тот же. Эти процедуры уходят в `docs/LINK-DEPLOY.md` (UPD-07), без значений.

## Code Examples

### Конфиг подписи Tauri (Windows)
```jsonc
// crates/link-app/tauri.conf.json (фрагмент; значения-плейсхолдеры)
"bundle": {
  "targets": ["nsis"],
  "windows": {
    "allowDowngrades": true,
    "signCommand": { "cmd": "pwsh", "args": ["-NoProfile","-File","scripts/link-sign.ps1","-File","%1"] },
    "nsis": { "installMode": "currentUser", "languages": ["Russian"], "displayLanguageSelector": false }
  }
}
// Source: https://v2.tauri.app/reference/config/ (CustomSignCommandConfig)
```
`signCommand` должен срабатывать только в CI (переменная окружения-гейт в самом скрипте: если нет секрета — выйти успешно без подписи), чтобы локальные сборки не ломались. Путь к скрипту — относительно рабочего каталога бандлера [ASSUMED: проверить в спайке].

### Дескриптор и подпись в CI
```bash
# после сборки и подписи Authenticode
SHA=$(sha256sum target/release/bundle/nsis/*-setup.exe | cut -d' ' -f1)
node scripts/link-release-descriptor.mjs "$VERSION" "$FILE" "$SHA" > link-release.json
node link-ui/node_modules/@tauri-apps/cli/tauri.js signer sign link-release.json   # ключ из env TAURI_SIGNING_PRIVATE_KEY
# артефакты: installer, link-release.json, link-release.json.sig -> GitHub Release link-v$VERSION
```

### Приём загрузки на сервере (схема)
```rust
// multipart: поля installer, descriptor, signature. Лимит тела — DefaultBodyLimit только на этот маршрут (напр. 150 МиБ).
// 1) verify_descriptor(KEYS, descriptor, sig)  -> 422 «подпись недействительна» (UPD-02)
// 2) sha256(installer потоково во временный файл) == descriptor.sha256 && size == descriptor.size
// 3) version: ^\d+\.\d+\.\d+$ (D-13), UNIQUE; повторная загрузка той же версии с тем же sha256 идемпотентна
// 4) commit в blob-store -> INSERT link_builds -> broadcast_link_changed("build_upload")
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| ADR 0004: откат = выпуск с большим номером | Сервер назначает любую сборку, клиент ставит «отличную» (D-12) | Эта фаза | Править ADR 0004 |
| DST-03: сертификат организации | Проектный самоподписанный + GPO-доверие (D-01/D-02) | Эта фаза | Править REQUIREMENTS.md |
| `createUpdaterArtifacts: "v1Compatible"` (zip) | `true` (exe + `.sig`); в 3.0 v1Compatible уйдёт | Tauri 2 | Нам не нужен: подписываем дескриптор |
| EV-сертификат даёт мгновенную репутацию SmartScreen | Не даёт с 2024 | 2024 | Authenticode ≠ тишина (подтверждено пилотом, D-03) |

**Deprecated/outdated:** `tauri-plugin-updater` 3.0.0-alpha.* — не брать; `@tauri-apps/cli` `signer` без trusted comment — не годится для привязки версии (поэтому дескриптор).

## Assumptions Log

| # | Claim | Section | Risk if Wrong |
|---|-------|---------|---------------|
| A1 | Бандлер Tauri подписывает `signCommand` main exe, uninstaller и NSIS-установщик (в доке показан только exe; шаблон подписывает uninstaller через `UNINSTALLERSIGNCOMMAND`) | Standard Stack / Code Examples | Установщик/exe окажутся неподписанными — проверить `signtool verify`/`Get-AuthenticodeSignature` в спайке |
| A2 | Путь скрипта в `signCommand` разрешается от рабочего каталога бандлера | Code Examples | Подпись молча не запустится; использовать абсолютный путь через env |
| A3 | `/S /UPDATE /R /ARGS --minimized` из запущенного Link ставит поверх и релончит скрытым без окон/тостов | Pattern 2, Pitfall 3 | Придётся менять флаги или перейти на плагин (его `restart_after_install`); решает спайк |
| A4 | NSIS-проверка `CheckIfAppIsRunning` в тихом режиме завершает процесс без диалога | Pattern 2 | Окно «закройте приложение» повесит установку; закрываем сами `app.exit` до запуска |
| A5 | Тосты и AUMID: NSIS-ярлык несёт AUMID `org.trackly.link`; при `/UPDATE` ярлыки сохраняются; Link до Фаз 47+ тосты не показывает | Pitfall (AUMID) | Тосты без AUMID не придут; проверять в Фазе 47, здесь — что ярлык цел после обновления |
| A6 | Срок/URL службы времени RFC3161 (`/tr`) доступен с раннеров GitHub | Pitfall 7 | Подпись без метки; запасной URL |
| A7 | Пользователь-назначение определяется по `link_devices.last_user_id` (на RDS неточно, но канал компьютера приоритетнее) | Pattern 3 | Пользовательский тест-канал на RDS ведёт себя «по последнему вошедшему» |
| A8 | Размер сборки Link ≈ 5–15 МиБ (лимит загрузки 150 МиБ достаточен) | Code Examples | Подобрать лимит по факту |

## Open Questions (RESOLVED)

1. **Закреплять ли устройство на stable явно?**
   - Знаем: «компьютер приоритетнее пользователя» (UPD-04) имеет смысл, только если у компьютера может быть явное назначение, в том числе stable поверх тест-пользователя (например, RDS-хост).
   - Неясно: показывает ли D-16 такой механизм (состав описан только для теста).
   - Рекомендация: схема назначений хранит `channel`; UI тест-состава — по D-16; явное «закрепить за стабильным» для компьютера — одна кнопка в `ComputersTab` (минимум). Подтвердить у пользователя при планировании.
   - **RESOLVED:** пользователь подтвердил (2026-12-02) → CONTEXT D-24. Схема уже хранит `channel` на (kind, subject_id): план 07 (сервис `device_pin_stable`/`device_unpin_stable`, тест приоритета «компьютер=stable бьёт пользователь=test»), план 12 (команда/маршрут `link_builds_device_pin`), план 14 (источник «device» в списке), планы 15/16 (действие в `ComputersTab`), план 17 (шаг UAT).
2. **Где живёт папка сборок при пустом `attachments_path`?**
   - Рекомендация: `<каталог БД>/link-builds`, не зависеть от `attachments_path` (известна проблема «attachments_path валит запуск»).
   - **RESOLVED:** план 07 (`link-builds` рядом с БД, отдельный `AttachmentStore`).
3. **Поведение спайка `/R` при скрытом окне и single-instance** — только живая проверка (волна 0).
   - **RESOLVED:** спайковый план 06 (живая проверка на Windows, итог в 45-SPIKE.md).
4. **Определение «занят»:** до Фазы 47 черновиков нет; ввести `BusyGuard` (счётчик в Rust + команда webview), чтобы чат подключил его позже.
   - **RESOLVED:** планы 10 и 13 (`BusyGuard` только на стороне Rust, без команды webview; чат подключит его позже).

## Environment Availability

| Dependency | Required By | Available | Version | Fallback |
|------------|------------|-----------|---------|----------|
| Rust/cargo (macOS dev) | сервер, клиент, тесты | ✓ | 1.92 (workspace) | — |
| pnpm/node (`link-ui/node_modules/.bin/tauri`) | `tauri signer` локально | ✓ | CLI 2.11.2 | — |
| `slopcheck` | аудит пакетов | ✓ (только PyPI/npm) | — | `cargo info` |
| Windows-машина (сборка NSIS, UAT) | спайк, 0.0.1→0.0.2, GPO | ✗ на dev macOS (отдельная машина/CI) | — | Сборка в `release-link.yml` workflow_dispatch + живая проверка пользователем |
| `signtool` / PFX | Authenticode | ✓ только на windows-latest раннере | — | Без подписи собирается (тихая установка от неё не зависит, D-03) |
| GitHub Actions (windows/macos/ubuntu) | release-link | ✓ | — | — |
| Доменные ПК/GPO/RDS | UAT раскатки | ✓ пилот; GPO/RDS не проверены | — | Живая проверка по D-23 |

**Missing dependencies with no fallback:** Windows для живого UAT (D-23) — только пользователь.
**Missing with fallback:** подпись Authenticode локально — не требуется.

## Validation Architecture

### Test Framework
| Property | Value |
|----------|-------|
| Framework | cargo test (Rust, suite-бинарники) + `node` гейты + svelte-check/eslint (UI) |
| Config file | `docs/TESTING.md`; тесты link-app в `crates/link-app/tests/`, сервера — `crates/trackly-app/tests/suites/*.rs` |
| Quick run command | `DEVELOPER_DIR=/Library/Developer/CommandLineTools TRACKLY_AD_MOCK=1 TRACKLY_SNMP_MOCK=1 cargo test -p link-app -- --test-threads=1` |
| Full suite command | команда из `docs/TESTING.md` (один `cargo test` одновременно; полный прогон — раз на границе волны, в фоне) |

### Phase Requirements → Test Map
| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|-------------|
| UPD-02 | Подпись дескриптора: ключ из списка принимается; чужой/битый/искажённый отвергается; sha256 несовпадение отвергается | unit (link-app + trackly-app) | `cargo test -p link-app update::verify` ; `cargo test -p trackly-app --test app_server link_builds::` | ❌ Wave 0 |
| UPD-02 | Совместимость: подпись `tauri signer sign` проверяется `minisign-verify` (фикстура с тестовым ключом, обезличенным) | unit | `cargo test -p link-app update::verify::fixture_from_tauri_cli` | ❌ Wave 0 |
| UPD-03 | Загрузка → список → назначение канала; повторная загрузка идемпотентна; не X.Y.Z отклонена | integration (HTTP) | `cargo test -p trackly-app --test app_server link_builds::` | ❌ Wave 0 |
| UPD-04 | Резолвер: устройство > пользователь > stable; пустой тест → stable (D-15) | unit | `cargo test -p trackly-app link_build_service::resolve` | ❌ Wave 0 |
| UPD-05 | Ответ check/скачивания не содержит «channel/канал/test»; чужой sha скачать нельзя (404) | integration | `cargo test -p trackly-app --test app_server link_update_isolation::` | ❌ Wave 0 |
| UPD-06 | Откат: назначение прежней сборки → check отдаёт её (даунгрейд) | integration | `cargo test -p trackly-app --test app_server link_builds::rollback` | ❌ Wave 0 |
| UPD-01 | Клиент: триггеры (старт/hint/опрос), jitter, отказ при неверном пине/подписи, ожидание «простоя» | unit (`tokio test-util`) | `cargo test -p link-app --test update_flow` | ❌ Wave 0 |
| UPD-01/D-23 | 0.0.1→0.0.2→0.0.1 живьём на Windows без админа | manual UAT | — (workflow_dispatch + пользователь) | manual-only: нужен Windows |
| DST-05/D-19 | `PolicyConfigSource`: значения, приоритет, невалидное = Invalid (читатель-подделка) | unit | `cargo test -p link-app config::policy` | ❌ Wave 0 |
| DST-01/02 | GPO-раскатка и ручная установка | manual UAT | — | manual-only |
| DST-03 | `Get-AuthenticodeSignature` на exe/установщике из артефакта | CI-шаг + manual | шаг workflow `Verify Authenticode` | ❌ Wave 0 |
| DST-04 | DMG/AppImage собираются в workflow | CI | `gh workflow run release-link.yml` (dry-run) | ❌ |
| UPD-07 | Изоляция релизов (публикация только `link-v*`, release.yml нетронут) | node gate | `node scripts/check-release-isolation.mjs --selftest && node scripts/check-release-isolation.mjs` | ✅ (править) |
| ADM-01/02 | UI: вкладка «Сборки», столбцы «Канал», «Версия → целевая»; тип DTO | svelte-check / lint / specta | `pnpm --dir ui check` ; `pnpm --dir ui lint` ; `cargo test -p trackly-app --test export_bindings` | частично ✅ |
| Инварианты | Реестровые гейты (entities_changed, write-site), версия миграции | gate | `cargo test -p trackly-app --test app_gates` ; `cargo test -p trackly-infra --test infra_tests` | ✅ |
| Приватность | Нет реальных данных/ФИО/реквизитов в диффе и RESEARCH/PLAN | gate | `node scripts/check-privacy.mjs` | ✅ |

### Sampling Rate
- **Per task commit:** целевой тест затронутого модуля (`cargo test -p <crate> <имя>`), `node scripts/check-release-isolation.mjs` при правке workflow.
- **Per wave merge:** `cargo test -p link-app`, `--test app_server`, `--test app_gates`, `pnpm --dir ui lint && pnpm --dir ui check`, `pnpm --dir link-ui lint`.
- **Phase gate:** полный прогон по `docs/TESTING.md` (один раз, в фоне) + живой UAT Windows (D-23) до `/gsd-verify-work`; UI-гейты — отдельные команды (`pnpm lint` не включает svelte-check, clippy и fmt отдельно).

### Wave 0 Gaps
- [ ] Спайк Windows: `workflow_dispatch` собирает 0.0.1 и 0.0.2 с тестовыми ключом/сертификатом (не боевыми) — подтвердить A1–A4, даунгрейд, релонч скрытым.
- [ ] `crates/link-app/tests/update_flow.rs`, юнит-тесты `update::verify`, фикстура подписи (тестовая пара minisign, никаких реальных ключей/данных).
- [ ] `crates/trackly-app/tests/link_builds.rs`, `link_update_isolation.rs` + строки в `tests/suites/app_server.rs` (гейт `suite_wiring`).
- [ ] Мутационная проверка гейтов (анкер уникальный; «зелено при снятой проверке» ≠ вакуум): снять проверку подписи в сервисе → тест обязан покраснеть.
- [ ] Обновление `check-release-isolation.mjs` и его selftest.
- [ ] Проверка вакуумности: фикстуры должны расходиться до/после фикса (канал vs stable).

## Security Domain

### Applicable ASVS Categories

| ASVS Category | Applies | Standard Control |
|---------------|---------|-----------------|
| V2 Authentication | yes | Заголовки устройства (`x-link-device`/`x-link-secret`, SHA-256 хэш секрета) для device-эндпоинтов; сессия + роль Admin для админ-маршрутов |
| V3 Session Management | yes (админ) | `tower-sessions`; device-эндпоинты без сессии |
| V4 Access Control | yes | Админ-маршруты: 401 без сессии, 403 не-Admin (`build_link_*`); скачивание только resolved-сборки устройства; запрещённое устройство не получает обновлений |
| V5 Input Validation | yes | Версия `^\d+\.\d+\.\d+$`; sha256 hex 64; лимит тела; имя файла не доходит до диска (блоб по хэшу) |
| V6 Cryptography | yes | minisign/ed25519 (`minisign-verify`), SHA-256 (`sha2`); не писать свою криптографию |
| V10 Malicious code / V14 Config | yes | Закрытые ключи только в секретах CI; публичный список вшит; цепочка доставки подписана |

### Known Threat Patterns for этого стека

| Pattern | STRIDE | Standard Mitigation |
|---------|--------|---------------------|
| Взлом админки → рассылка кода | Tampering/EoP | Ключ подписи недоступен админу; клиент проверяет подпись независимо (D-04) |
| Подмена версии старой подписанной сборкой (replay/даунгрейд) | Tampering | Подпись дескриптора с версией+sha256; даунгрейд разрешён политикой (D-12), решает только админ Trackly; зафиксировать как принятый риск |
| MITM на самоподписанном TLS | Spoofing | SPKI-пин (ADR 0002) + подпись независимо от TLS |
| Zip/путь-обход при загрузке | Tampering | Имя файла не используется для пути; блоб по sha256 |
| Выдача чужого канала/перечисление сборок | Information Disclosure | Скачивание только resolved-сборки; ответы без упоминаний канала (UPD-05) |
| DoS стадом | DoS | jitter, семафор загрузок, отдельная корзина rate-limit |
| Утечка секретов CI в логи | Information Disclosure | `signCommand` объектом + скрипт с env; маскирование секретов; `check-privacy` |
| Загрузка не-PE файла/подложного exe админом | Tampering | Подпись дескриптора обязательна; sha256 совпадение; проверка `MZ` заголовка |
| Выполнение установщика из предсказуемого `%TEMP%` (подмена до запуска) | Tampering/EoP | Каталог `app_local_data_dir()/updates`, проверка sha256 непосредственно перед запуском (после записи, файл закрыт) |

## Sources

### Primary (HIGH confidence)
- github.com/tauri-apps/plugins-workspace `plugins/updater/src/updater.rs` и `Cargo.toml` (v2.14.1: `configure_client`, `version_comparator`, `ShellExecuteW`, `process::exit(0)`, minisign verify, reqwest 0.13) — механика плагина
- v2.tauri.app/plugin/updater/ — installMode (`passive` по умолчанию, `quiet` только per-user), формат manifest, `createUpdaterArtifacts`, потеря ключа
- github.com/tauri-apps/tauri `crates/tauri-bundler/.../nsis/installer.nsi` — `/S /UPDATE /P /R /ARGS`, проверка даунгрейда, хуки
- v2.tauri.app/reference/config/ — `allowDowngrades`, `signCommand` (строка и объект), `installMode`
- v2.tauri.app/distribute/sign/windows/ — PFX в GitHub Actions, SmartScreen
- Репозиторий: `crates/link-app/{config,http_client,ws_client,autostart}.rs`, `crates/trackly-app/src/{http/link.rs,http/ws.rs,server/link_hub.rs,services/link_service.rs,services/attachment_store.rs}`, `migrations/V060__link_devices.sql`, `.github/workflows/release-link.yml`, `scripts/check-release-isolation.mjs`, `docs/adr/0002,0004,0005`, `docs/pilot/*`
- `cargo info minisign-verify` (0.3.0), `cargo search winreg`, `link-ui/node_modules/.bin/tauri signer sign --help` (нет `--trusted-comment`)

### Secondary (MEDIUM confidence)
- Выжимки WebFetch из шаблона NSIS (часть файла `pages/reinstall.nsh` и `process.nsh` не прочитана)

### Tertiary (LOW confidence)
- Поведение `/R` в скрытом режиме и AUMID после `/UPDATE` — не проверено живьём (A3, A5)

## Metadata

**Confidence breakdown:**
- Standard stack: MEDIUM-HIGH — плагин/NSIS подтверждены источниками; `minisign-verify` без slopcheck для crates
- Architecture: HIGH — опирается на существующий код (LinkHub, ConfigSource, AttachmentStore, `link_device_status`)
- Pitfalls: MEDIUM — гейт изоляции и WS-ограничение проверены по коду; поведение NSIS в тихом режиме — спайк

**Research date:** 2026-12-02
**Valid until:** 2026-12-30 (Tauri-релизы частые; проверить версии CLI/плагина при старте)
