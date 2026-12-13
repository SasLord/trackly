---
phase: 49-rich-editor
reviewed: 2026-12-14T00:00:00Z
depth: standard
scope: "раунд закрытия пробелов 4 (планы 49-29…49-34: G-11, G-12), diff 8f512622..HEAD"
files_reviewed: 28
files_reviewed_list:
  - Cargo.toml
  - crates/trackly-reveal/Cargo.toml
  - crates/trackly-reveal/src/lib.rs
  - crates/trackly-app/Cargo.toml
  - crates/trackly-app/src/tauri_cmds/reveal_path.rs
  - crates/trackly-app/src/tauri_cmds/mod.rs
  - crates/trackly-app/src/specta_export.rs
  - crates/trackly-app/tests/http_route_parity.rs
  - crates/trackly-app/tests/im_attachments.rs
  - crates/trackly-core/src/domain/im_doc.rs
  - crates/link-app/Cargo.toml
  - crates/link-app/src/commands.rs
  - crates/link-app/src/main.rs
  - crates/link-app/tests/commands_contract.rs
  - crates/link-app/tests/fixtures/link_commands.json
  - link-ui/src/lib/linkApi.ts
  - packages/chat/src/doc/docSchema.ts
  - packages/chat/src/doc/wireDoc.ts
  - packages/chat/src/editor/Editor.svelte
  - packages/chat/src/host.ts
  - packages/chat/src/render/LinkConfirm.svelte
  - ui/src/features/chat/chatHost.ts
  - ui/package.json
  - ui/scripts/check-chat-reveal.mjs
  - ui/scripts/check-chat-editor-schema.mjs
  - ui/scripts/check-chat-send.mjs
  - ui/scripts/check-chat-doc-parity.mjs
  - scripts/fixtures/chat-doc/cases.json
findings:
  critical: 0
  warning: 6
  info: 6
  total: 12
status: issues_found
---

# Фаза 49: отчёт code review — раунд закрытия пробелов 4 (49-29…49-34)

**Проверено:** 2026-12-14
**Глубина:** standard
**Файлов:** 28
**Статус:** issues_found

> Этот отчёт заменяет REVIEW предыдущего раунда (тот уже исправлен и лежит в истории git).
> Здесь только раунд 4: G-11 (показ сетевого пути в Проводнике/Finder: крейт `trackly-reveal`,
> Tauri-команда `reveal_share_path`, Link-команда `link_reveal_path`, `ChatHost.openPath` +
> `LinkConfirm`) и G-12 (повтор узла image с тем же attachmentId: `im_doc.rs`, JS-зеркало,
> `wireDoc`, `Editor`).

## Итог

**G-12.** Rust (`im_doc.rs:558-581`) и JS-зеркало (`docSchema.ts:591-605`) совпадают по порядку
проверок (сначала dup, потом потолок узлов, потом лимит уникальных) и по кодам ошибок
(`dup_attachment`, `too_many_media`). `MAX_MEDIA = 10` и `MAX_MEDIA_NODES = 50` одинаковые.
`attachment_ids` уникальны, порядок задаёт первое появление id. Привязка в `im_service.rs:662`
работает с уникальным списком, двойной claim невозможен. Чужой файл в повторе по-прежнему
отклоняется (тест `repeated_foreign_file_is_still_rejected`). Якоря мутантов паритетного гейта
уникальны и проверяются на `count !== 1`. В G-12 дефектов не найдено.

**G-11.** Строгий разбор хороший: запрещённые кодовые точки отсекаются и до, и после
процентного декодирования. Запрещены `"`, `..`, хвостовые точки и пробелы, `:`/ADS, `\\?\`,
`\\.\`, однобуквенные «хосты-диски». `"` в сегменте пройти не может, поэтому выйти из
кавычек в `raw_arg` нельзя. Путь не попадает ни в ошибки, ни в журнал. Уязвимостей уровня
BLOCKER (инъекция аргументов, прямой запуск файла по голому пути) я не нашёл. Остаются слабые
места:

- В режиме `Dir` `explorer.exe` получает путь в «открывающей» форме, и безопасность держится
  на снимке `is_dir`.
- `explorer.exe` ищется по порядку поиска, в который входит каталог приложения.
- На macOS хост игнорируется.
- Фильтр loopback неполный.
- В тост уходит технический префикс `validation [path]:`.
- В гейте `check-chat-reveal` часть проверок R1 вакуумна.

Порядок аргументов `explorer.exe` на живой Windows этим ревью не проверен (UNVERIFIED): тесты
проверяют только форму строки. Подтверждение — шаги R-26/R-27 UAT.

## Warnings

### WR-01: тост показывает технический префикс «validation [path]: …»

**Файл:** `ui/src/features/chat/chatHost.ts:42-45`
**Проблема:** `AppError` сериализуется так, что `message = self.to_string()`, а Display у
`Validation` — `"validation [{field}]: {message}"` (`trackly-core/src/error.rs:117`). Хост берёт
`err.message`, поэтому пользователь видит, например, «validation [path]: Общая папка не
подключена. Подключите её в Finder и повторите». На macOS это основной путь ошибки
(`NotMounted`). В проекте человекочитаемый текст берут из `details.message`
(`DeviceFormBody.svelte:1310-1312`, с комментарием именно об этом префиксе). Гейт
`check-chat-reveal` этого не замечает.
**Исправление:**
```ts
const err = e as { code?: string; details?: { message?: unknown } } | null;
const text =
  err?.code === 'VALIDATION' && typeof err.details?.message === 'string' && err.details.message
    ? err.details.message
    : 'Не удалось открыть путь';
```
Добавить в гейт проверку (R3/R6), что текст берётся из `details.message`, и мутант
`details.message` → `message`.

### WR-02: режим `Dir` передаёт explorer.exe путь в «открывающей» форме; защита держится на снимке `is_dir`

**Файл:** `crates/trackly-reveal/src/lib.rs:237`, `:270-283`, `:300-311`
**Проблема:** Для `PathKind::Dir` аргумент имеет вид `"\\host\share\x\"`, то есть это голый
путь (режим «открыть объект»). Хвостовой `\` здесь просто маркер. Слова в шапке крейта
«голого пути в аргументах нет никогда» для этой ветки неверны. Вид определяется через
`std::fs::metadata` по SMB, затем отдельно запускается `explorer.exe`. Сервер под контролем
автора ссылки может:
(а) между `metadata` и запуском подменить каталог файлом с тем же именем (TOCTOU). Что
explorer сделает с `"…\file.ext\"`, на живой Windows не проверено;
(б) отдать каталог с именем вида `name.{CLSID}`. Explorer открывает такую папку как
shell-junction, а не как обычный каталог.
В режиме `/select,` ни одной из этих проблем нет: explorer только выделяет объект в
родителе.
**Исправление:** всегда строить `/select,"<unc>"`, в том числе для каталогов: папка выделится
в родителе, для UX этого достаточно. Тогда `detect_kind` (и SMB-запрос до explorer, и
3-секундное ожидание) не нужен вовсе. Если открытие папки обязательно, отклонять сегменты с
`.{`/`}` и ограничить `Dir` корнем шары (`rest.is_empty()`).

### WR-03: `Command::new("explorer.exe")` / `"open"` без абсолютного пути

**Файл:** `crates/trackly-reveal/src/lib.rs:241`, `:251`, `:317`
**Проблема:** На Windows Rust ищет программу без разделителей пути так: каталог приложения,
затем System32, затем каталог Windows, затем PATH. `explorer.exe` лежит в `%SystemRoot%`, а не
в System32, поэтому подложенный `explorer.exe` рядом с `trackly.exe`/`link.exe` найдётся
раньше. Приложение portable, его каталог по определению доступен на запись (там же БД),
иногда это общая папка. Клик «Открыть в Проводнике» в чате запустит подложенный бинарник.
На macOS `open` ищется через PATH.
**Исправление:**
```rust
#[cfg(windows)]
fn explorer_path() -> std::path::PathBuf {
    let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
    std::path::Path::new(&root).join("explorer.exe")
}
// macOS: program = "/usr/bin/open"
```
(Надёжнее брать `GetWindowsDirectoryW`, а не переменную окружения.) Добавить тест, что
`plan.program` — абсолютный путь.

### WR-04: macOS игнорирует хост; `\\любой\Macintosh HD\…` показывает локальный файл

**Файл:** `crates/trackly-reveal/src/lib.rs:260-267`, `:304-305`
**Проблема:** `volumes_path` строит `/Volumes/<share>/…` и отбрасывает `host`. Отсюда два
следствия:
(1) Ссылка `\\srv-a\docs\report.xlsx` откроет в Finder файл с совершенно другого сервера или с
локального тома `docs` (флешка). Подтверждение в `LinkConfirm` показывает один адрес, а Finder
открывает другой.
(2) `/Volumes/Macintosh HD` — симлинк на `/`. Ссылка `\\srv\Macintosh HD\Users\<u>\…` проходит
`parse_share_path` и показывает в Finder произвольный локальный путь. Это нарушает контракт
крейта «только сетевые пути, локальные отклоняются». Файл не запускается (`open -R`), но
спуфинг и раскрытие локального пути реальны.
Кроме того, `mounted` проверяет существование всего пути, а не тома. Если файла на
смонтированной шаре нет, пользователь получит «Общая папка не подключена», что неверно.
**Исправление:** найти точку монтирования по `statfs`/`getmntinfo`: `f_mntfromname` должно
совпадать с `//<user@>host/share` (без учёта регистра), `f_fstypename == "smbfs"`. Путь
строить от найденной `f_mntonname`. Нет такого монтирования — `NotMounted`. Симлинки внутри
`/Volumes` не следовать (проверять, что `f_mntonname` — именно smbfs).

### WR-05: фильтр loopback обходится числовыми формами IPv4 и локальными псевдохостами

**Файл:** `crates/trackly-reveal/src/lib.rs:83-96` (та же грамматика в
`packages/chat/src/doc/docSchema.ts:121-134`)
**Проблема:** Отсекаются только `127.*`, `0.0.0.0`, `localhost` и IPv6-литералы. Windows
(`inet_addr`/SMB-резолвер) принимает и другие записи loopback: `\\2130706433\c$`,
`\\0x7f000001\c$`, `\\0177.0.0.1\c$`, `\\0\c$` (= 0.0.0.0). Есть и локальные псевдохосты:
`\\wsl$\…`, `\\wsl.localhost\…` (ФС WSL на этой машине), `\\tsclient\c\…` (диск RDP-клиента:
актуально для RDS, на котором работает Link). Теперь крейт — последний рубеж перед запуском
процесса, а его документированный контракт («loopback отклоняется ДО запуска процесса») не
выполняется. Тесты `rejects_bad_inputs` / `reveal_precheck_rejects_local_and_loopback_paths`
этих форм не содержат.
**Исправление:** отклонять хост, если он целиком состоит из `[0-9a-fx.]` и не является
каноническим dotted-quad из четырёх десятичных октетов без ведущих нулей, а также если
каноническая форма даёт `127/8` или `0/8`. Добавить в чёрный список `wsl$`, `wsl.localhost`,
`tsclient`. Те же правила внести в JS-зеркало и `cases.json`, чтобы не появилось расхождение
с D-19.

### WR-06: гейт `check-chat-reveal` [R1] частично вакуумен

**Файл:** `ui/scripts/check-chat-reveal.mjs:33-45`
**Проблема:**
(1) Проверка «openPath задан безусловно в литерале хоста» ищет `setChatHost({`. После
рефакторинга в `chatHost.ts` литерал — `const host: ChatHost = {`, а вызов — `setChatHost(host)`.
Ветка мертва навсегда: `openPath: (p) => …` в литерале `host` гейт пропустит.
(2) «Внутри условия» проверяется только как `assign > guard.index`. Если перенести
`host.openPath = …` ПОСЛЕ закрывающей `}` блока `if`, гейт остаётся зелёным.
Ни для (1), ни для (2) нет мутанта, поэтому вакуумность selftest не видит (тот же класс,
что в памяти проекта «счётный гейт слеп к порядку»).
**Исправление:** вырезать тело if-блока подсчётом скобок от `guard.index` и требовать, чтобы
`host.openPath =` и `host.openPathLabel =` встречались только в нём. Литерал искать по
`const host: ChatHost = {`. Добавить мутанты: «openPath в литерале host» и «присваивание
вынесено за `}`».

## Info

### IN-01: текст `RevealError::Unsupported` противоречит отображению в приложении

**Файл:** `crates/trackly-reveal/src/lib.rs:40` и `crates/trackly-app/src/tauri_cmds/reveal_path.rs:20-23`
**Проблема:** Display крейта: «…только в Windows». Адаптер: «…в Windows и macOS». Если кто-то
возьмёт Display (например, Link в Фазе 51), пользователь получит неверный текст.
**Исправление:** привести Display к «Windows и macOS» или убрать тексты из крейта.

### IN-02: Link сводит все отказы к `Internal`

**Файл:** `crates/link-app/src/commands.rs:206`, `:217`
**Проблема:** `Invalid`, `NotMounted`, `Unsupported`, `Failed` и ошибка `JoinError` приходят как
один код. Хост Link в Фазе 51 не сможет сказать «подключите папку в Finder». Сейчас это не
ошибка (хост не подключён), но отметить стоит до Фазы 51.
**Исправление:** отдельные коды без адреса (`InvalidPath`, `NotMounted`, …).

### IN-03: на macOS `Path::exists()` по зависшему SMB-монтированию без таймаута

**Файл:** `crates/trackly-reveal/src/lib.rs:304-305`
**Проблема:** На Windows для SMB есть ожидание 3 с, на macOS `stat` по «мёртвому» smbfs может
висеть минутами. Каждый клик держит поток `spawn_blocking`, а промис `invoke` не
разрешается. Если принять WR-04, эта проверка уйдёт на `statfs` точки монтирования, но
таймаут нужен и там.

### IN-04: поток `detect_kind` после таймаута остаётся висеть

**Файл:** `crates/trackly-reveal/src/lib.rs:274-283`
**Проблема:** После `recv_timeout` поток с `metadata` блокируется дальше (по SMB это до
десятков секунд). Каждый клик по недоступной шаре оставляет висящий поток. Последствия
ограничены, и проблема исчезает, если принять WR-02 (`detect_kind` не нужен).

### IN-05: числа лимитов прошиты в текстах ошибок

**Файл:** `crates/trackly-core/src/domain/im_doc.rs:569-575`
**Проблема:** «не больше 50 картинок…» и «не больше 10 медиа…» записаны литералами рядом с
`MAX_MEDIA_NODES`/`MAX_MEDIA`. Если поменять константу, текст разойдётся с ней.
**Исправление:** `format!("не больше {MAX_MEDIA_NODES} …")` (сигнатура `err` принимает `&str`,
понадобится `String`).

### IN-06: подпись кнопки по устаревшему `navigator.platform`

**Файл:** `ui/src/features/chat/chatHost.ts:36`
**Проблема:** `navigator.platform` устарел и в будущих WebView может стать пустым; тогда на
macOS подпись станет «Открыть в Проводнике». Надёжнее спросить платформу у Tauri
(`@tauri-apps/plugin-os` уже в стеке) или отдавать подпись с бэкенда.

---

_Проверено: 2026-12-14_
_Ревьюер: Claude (gsd-code-reviewer)_
_Глубина: standard_
