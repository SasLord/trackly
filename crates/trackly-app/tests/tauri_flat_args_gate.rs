//! Гейт формы аргументов Tauri-команд (Фаза 56, план 01).
//!
//! Клиент (`packages/transport/src/client.ts::apiCall`) шлёт одни и те же плоские
//! ключи обоим транспортам: HTTP получает их телом JSON, десктоп - через
//! `invoke(name, args)` без преобразований. Tauri ищет аргументы по имени параметра в
//! camelCase, поэтому команда `fn x(state, req: Dto)` ждёт ключ `req`, которого клиент
//! не шлёт, и на десктопе всегда отвечает ошибкой. Тесты `build_*` этого не видят.
//!
//! Правило: имена параметров команды (кроме подставляемых Tauri `State`, `AppHandle`,
//! `Window`) совпадают с полями DTO, которое принимает через `Json(..)` обработчик маршрута
//! `/api/v1/<имя команды>`. Поле, которое клиент вправе не прислать (`Option` или
//! `#[serde(default)]`), в команде обязано быть `Option`: иначе Tauri откажет при
//! отсутствии ключа. Каждая команда регистрируется в `specta_export.rs` ровно раз.
//!
//! Новый файл с командами добавлять в [`FILES`]. Маршрут и DTO находятся сами: по всем
//! `src/http/**` и `src/dto/**`.
//!
//! Слепые зоны: типы аргументов (кроме необязательности) не сверяются; ключи, которые
//! реально шлёт TypeScript, гейт не читает.

use std::path::Path;

use regex::Regex;

mod entities_support;

use entities_support::scan::{prepare, Prepared};

/// Файлы команд под гейтом, путь относительно `src/`.
const FILES: &[&str] = &[
    "tauri_cmds/chat_moderation.rs",
    "tauri_cmds/im.rs",
    "tauri_cmds/request_chat.rs",
];

/// Имена параметра-обёртки: клиент такого ключа не шлёт.
const WRAPPERS: &[&str] = &["req", "payload", "input", "dto"];

struct Param {
    name: String,
    ty: String,
}

struct Field {
    /// Ключ JSON.
    key: String,
    /// Клиент вправе не прислать ключ.
    optional: bool,
}

fn re(pattern: &str) -> Regex {
    Regex::new(pattern).expect("regex")
}

/// Индекс скобки, парной к `open`.
fn close_of(sk: &str, open: usize) -> Option<usize> {
    let b = sk.as_bytes();
    let (o, c) = match b[open] {
        b'(' => (b'(', b')'),
        b'{' => (b'{', b'}'),
        b'[' => (b'[', b']'),
        _ => return None,
    };
    let mut depth = 0usize;
    for (k, &x) in b.iter().enumerate().skip(open) {
        if x == o {
            depth += 1;
        } else if x == c {
            depth -= 1;
            if depth == 0 {
                return Some(k);
            }
        }
    }
    None
}

/// Куски `from..to`, разделённые запятыми верхнего уровня (пустые отброшены).
fn split_commas(p: &Prepared, from: usize, to: usize) -> Vec<String> {
    let mut depth = 0i64;
    let mut start = from;
    let mut out = Vec::new();
    for (k, x) in p.skeleton.bytes().enumerate().take(to).skip(from) {
        match x {
            b'(' | b'[' | b'{' | b'<' => depth += 1,
            b')' | b']' | b'}' | b'>' => depth -= 1,
            b',' if depth == 0 => {
                out.push(p.plain[start..k].trim().to_string());
                start = k + 1;
            }
            _ => {}
        }
    }
    out.push(p.plain[start..to].trim().to_string());
    out.retain(|s| !s.is_empty());
    out
}

/// Отделяет ведущие атрибуты `#[..]` от самого элемента.
fn split_attrs(item: &str) -> (String, String) {
    let mut rest = item.trim();
    let mut attrs = String::new();
    while rest.starts_with("#[") {
        let end = close_of(&prepare(rest).skeleton, 1).expect("незакрытый атрибут");
        attrs.push_str(&rest[..=end]);
        rest = rest[end + 1..].trim_start();
    }
    (attrs, rest.to_string())
}

fn params(p: &Prepared, open: usize) -> Vec<Param> {
    let close = close_of(&p.skeleton, open).expect("незакрытый список параметров");
    split_commas(p, open + 1, close)
        .iter()
        .map(|item| {
            let (_, item) = split_attrs(item);
            let (name, ty) = item.split_once(':').expect("параметр без типа");
            Param {
                name: name.trim().trim_start_matches("mut ").trim().to_string(),
                ty: ty.trim().to_string(),
            }
        })
        .collect()
}

/// Команды файла: (имя, атрибут `#[tauri::command..]`, параметры).
fn commands(p: &Prepared) -> Vec<(String, String, Vec<Param>)> {
    let attr = re(r"#\[tauri::command[^\]]*\]");
    let func = re(r"\bfn\s+([A-Za-z_]\w*)\s*(?:<[^(]*>)?\s*\(");
    attr.find_iter(&p.plain)
        .map(|a| {
            let f = func
                .captures_at(&p.skeleton, a.end())
                .expect("после #[tauri::command] нет функции");
            let open = f.get(0).unwrap().end() - 1;
            (f[1].to_string(), a.as_str().to_string(), params(p, open))
        })
        .collect()
}

fn to_camel(name: &str) -> String {
    let mut out = String::new();
    for part in name
        .trim_start_matches("r#")
        .split('_')
        .filter(|s| !s.is_empty())
    {
        if out.is_empty() {
            out.push_str(part);
        } else {
            out.push_str(&part[..1].to_uppercase());
            out.push_str(&part[1..]);
        }
    }
    out
}

/// Параметр подставляет Tauri, а не клиент (`state`, `app`, `window`). Решает тип, а не
/// имя: у `chatmod_rooms_list` есть ключ клиента `state`.
fn is_injected(ty: &str) -> bool {
    re(r"^(?:tauri::)?(?:State\s*<|AppHandle\b|(?:Webview)?Window\b)").is_match(ty)
}

fn is_option(ty: &str) -> bool {
    re(r"^(?:(?:std|core)::option::)?Option\s*<").is_match(ty)
}

/// Тип тела `Json<..>` обработчика маршрута `/api/v1/<command>`.
/// `Ok(None)` - маршрут тела не принимает.
fn route_body(http: &[Prepared], command: &str) -> Result<(usize, Option<String>), String> {
    let route = re(&format!(
        r#""/api/v1/{command}"\s*,\s*post\(\s*(?:\w+::)*(\w+)"#
    ));
    let body = re(r"^(?:axum::)?Json\s*<\s*(?:\w+::)*(\w+)\s*>$");
    for (i, p) in http.iter().enumerate() {
        let Some(r) = route.captures(&p.plain) else {
            continue;
        };
        let handler = &r[1];
        let Some(f) = re(&format!(r"\bfn\s+{handler}\s*\(")).find(&p.skeleton) else {
            return Err(format!("обработчик {handler} не найден рядом с маршрутом"));
        };
        for param in params(p, f.end() - 1) {
            if let Some(c) = body.captures(&param.ty) {
                return Ok((i, Some(c[1].to_string())));
            }
            if param.ty.contains("Json") {
                return Err(format!("тип тела не разобран: {}", param.ty));
            }
        }
        return Ok((i, None));
    }
    Err(format!("нет маршрута /api/v1/{command}"))
}

/// Поля структуры `name`; `None` - структуры в файле нет.
fn dto_fields(p: &Prepared, name: &str) -> Option<Result<Vec<Field>, String>> {
    let head = re(&format!(r"\bstruct\s+{name}\s*\{{")).find(&p.skeleton)?;
    let open = head.end() - 1;
    let close = close_of(&p.skeleton, open).expect("незакрытая структура");
    // Атрибуты структуры стоят после предыдущего элемента (`}` или `;`).
    let before = p.skeleton[..head.start()]
        .rfind(['}', ';'])
        .map_or(0, |k| k + 1);
    let attrs = &p.plain[before..head.start()];
    let camel = attrs.contains(r#"rename_all = "camelCase""#);
    let has_default = re(r"serde\([^\]]*\bdefault\b");
    let all_default = has_default.is_match(attrs);
    let rename = re(r#"\brename\s*=\s*"([^"]+)""#);
    let unsupported = re(r"serde\([^\]]*\b(?:flatten|skip|skip_deserializing)\b");
    let mut out = Vec::new();
    for item in split_commas(p, open + 1, close) {
        let (attrs, item) = split_attrs(&item);
        let (field, ty) = item.split_once(':').expect("поле без типа");
        let field = field.split_whitespace().last().expect("имя поля");
        if unsupported.is_match(&attrs) {
            return Some(Err(format!("{name}.{field}: flatten/skip не поддержаны")));
        }
        let key = match rename.captures(&attrs) {
            Some(c) => c[1].to_string(),
            None if camel => to_camel(field),
            None => field.trim_start_matches("r#").to_string(),
        };
        out.push(Field {
            key,
            optional: all_default || is_option(ty.trim()) || has_default.is_match(&attrs),
        });
    }
    Some(Ok(out))
}

/// Возвращает (число проверенных команд, нарушения).
fn check(cmds: &str, http: &[Prepared], dto: &[Prepared]) -> (usize, Vec<String>) {
    let found = commands(&prepare(cmds));
    let mut bad = Vec::new();
    for (name, attr, params) in &found {
        let mut fail = |msg: String| bad.push(format!("{name}: {msg}"));
        if attr.contains("rename_all") {
            fail("rename_all у команды: клиент шлёт camelCase".into());
        }
        let args: Vec<&Param> = params.iter().filter(|p| !is_injected(&p.ty)).collect();
        if let Some(w) = args.iter().find(|p| WRAPPERS.contains(&p.name.as_str())) {
            fail(format!(
                "принимает `{}: {}` вместо плоских ключей",
                w.name, w.ty
            ));
            continue;
        }
        let fields = match route_body(http, name) {
            Err(e) => {
                fail(e);
                continue;
            }
            Ok((_, None)) => Vec::new(),
            Ok((file, Some(ty))) => {
                // Сначала файл обработчика: у разных файлов бывают одноимённые структуры.
                let hit = std::iter::once(&http[file])
                    .chain(dto)
                    .find_map(|p| dto_fields(p, &ty));
                match hit {
                    Some(Ok(f)) => f,
                    Some(Err(e)) => {
                        fail(e);
                        continue;
                    }
                    None => {
                        fail(format!("структура {ty} не найдена"));
                        continue;
                    }
                }
            }
        };
        for a in &args {
            let key = to_camel(&a.name);
            match fields.iter().find(|f| f.key == key) {
                None => fail(format!("лишний аргумент `{key}`, в DTO такого поля нет")),
                Some(f) if f.optional && !is_option(&a.ty) => fail(format!(
                    "`{key}` необязательно в DTO, а аргумент обязателен ({})",
                    a.ty
                )),
                Some(_) => {}
            }
        }
        for f in &fields {
            if !args.iter().any(|a| to_camel(&a.name) == f.key) {
                fail(format!("нет аргумента `{}` из DTO", f.key));
            }
        }
    }
    (found.len(), bad)
}

fn src() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src")
}

fn read(rel: &str) -> String {
    std::fs::read_to_string(src().join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

/// Подставляет путь вместо `link_proto::PATH_*`: часть маршрутов задана константами.
fn inline_link_paths(src: &str) -> String {
    let consts = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../link-proto/src/update.rs"),
    )
    .expect("link-proto/src/update.rs");
    re(r#"pub const (PATH_\w+): &str = ("[^"]+");"#)
        .captures_iter(&consts)
        .fold(src.to_string(), |s, c| {
            re(&format!(r"\blink_proto::{}\b", &c[1]))
                .replace_all(&s, regex::NoExpand(&c[2]))
                .into_owned()
        })
}

/// Все `*.rs` каталога `src/<rel>` с вложенными.
fn load_dir(rel: &str) -> Vec<Prepared> {
    fn walk(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
        for entry in std::fs::read_dir(dir).expect("read_dir") {
            let path = entry.expect("entry").path();
            if path.is_dir() {
                walk(&path, out);
            } else if path.extension().is_some_and(|e| e == "rs") {
                out.push(path);
            }
        }
    }
    let mut paths = Vec::new();
    walk(&src().join(rel), &mut paths);
    paths.sort();
    paths
        .iter()
        .map(|p| {
            let src = std::fs::read_to_string(p).expect("read source");
            prepare(&inline_link_paths(&src))
        })
        .collect()
}

#[test]
fn commands_take_flat_args() {
    let (http, dto) = (load_dir("http"), load_dir("dto"));
    let mut bad = Vec::new();
    for file in FILES {
        let (count, found) = check(&read(file), &http, &dto);
        assert!(count > 0, "{file}: ни одной #[tauri::command]");
        println!("{file}: команд {count}, нарушений {}", found.len());
        bad.extend(found.into_iter().map(|b| format!("{file}::{b}")));
    }
    assert!(
        bad.is_empty(),
        "аргументы команд расходятся с ключами клиента ({}):\n{}",
        bad.len(),
        bad.join("\n")
    );
}

/// Сколько раз команда стоит в `collect_commands!`.
fn registrations(export: &Prepared, module: &str, command: &str) -> usize {
    re(&format!(r"\b{module}::{command}\b"))
        .find_iter(&export.skeleton)
        .count()
}

#[test]
fn commands_are_registered_once() {
    let export = prepare(&read("specta_export.rs"));
    let mut bad = Vec::new();
    for file in FILES {
        let module = Path::new(file).file_stem().unwrap().to_string_lossy();
        for (name, _, _) in commands(&prepare(&read(file))) {
            let n = registrations(&export, &module, &name);
            if n != 1 {
                bad.push(format!("{module}::{name}: {n}"));
            }
        }
    }
    assert!(
        bad.is_empty(),
        "команда должна быть зарегистрирована ровно раз:\n{}",
        bad.join("\n")
    );
}

/// Самопроверка на вымышленном исходнике: исправный проходит, каждая поломка ловится.
mod mutants {
    use super::*;

    const HTTP: &str = r#"
        pub async fn handler_save(State(ctx): State<AppCtx>, session: Session,
            Json(p): Json<SaveDto>) -> Result<Json<Out>, E> { todo!() }
        pub async fn handler_get(State(ctx): State<AppCtx>) -> Result<Json<Out>, E> { todo!() }
        pub fn router() -> Router<AppCtx> {
            Router::new()
                .route("/api/v1/box_save", post(handler_save))
                .route("/api/v1/box_get", post(handler_get))
        }
    "#;
    const DTO: &str = r#"
        #[derive(Deserialize, Type)]
        #[serde(rename_all = "camelCase", deny_unknown_fields)]
        pub struct SaveDto {
            /// Номер, коробка.
            #[specta(type = i32)]
            pub box_id: i64,
            #[serde(default)]
            #[specta(type = Option<i32>)]
            pub shelf_id: Option<i64>,
            #[serde(default)]
            pub tags: Vec<String>,
            pub state: Option<String>,
        }
    "#;
    const GOOD: &str = r#"
        #[tauri::command]
        #[specta::specta]
        pub async fn box_get(state: tauri::State<'_, AppCtx>) -> Result<Out, E> { todo!() }
        #[tauri::command]
        #[specta::specta]
        pub async fn box_save(
            ctx: tauri::State<'_, AppCtx>,
            box_id: i32,
            shelf_id: Option<i32>,
            tags: Option<Vec<String>>,
            state: Option<String>,
        ) -> Result<Out, E> { todo!() }
    "#;

    fn run(cmds: &str) -> Vec<String> {
        let (count, bad) = check(cmds, &[prepare(HTTP)], &[prepare(DTO)]);
        assert_eq!(count, 2, "обе команды должны быть найдены");
        bad
    }

    /// Заменяет единственное вхождение `from` и требует ровно эти нарушения.
    fn mutant(from: &str, to: &str, expected: &[&str]) {
        assert_eq!(GOOD.matches(from).count(), 1, "якорь не уникален: {from}");
        let bad = run(&GOOD.replace(from, to));
        assert_eq!(bad.len(), expected.len(), "{bad:?}");
        for (b, e) in bad.iter().zip(expected) {
            assert!(b.contains(e), "ожидалось «{e}», получено «{b}»");
        }
    }

    #[test]
    fn good_source_passes() {
        assert_eq!(run(GOOD), Vec::<String>::new());
    }

    #[test]
    fn wrapper_argument_is_caught() {
        for name in WRAPPERS {
            mutant(
                "box_id: i32,\n            shelf_id: Option<i32>,\n            tags: Option<Vec<String>>,\n            state: Option<String>,",
                &format!("{name}: SaveDto,"),
                &[&format!("принимает `{name}: SaveDto`")],
            );
        }
    }

    #[test]
    fn typo_in_name_is_caught() {
        mutant(
            "shelf_id:",
            "shelve_id:",
            &["лишний аргумент `shelveId`", "нет аргумента `shelfId`"],
        );
    }

    #[test]
    fn missing_field_is_caught() {
        mutant("box_id: i32,", "", &["нет аргумента `boxId`"]);
    }

    /// Ключ клиента `state` не путается с `tauri::State`.
    #[test]
    fn missing_state_key_is_caught() {
        mutant(
            "            state: Option<String>,\n",
            "",
            &["нет аргумента `state`"],
        );
    }

    #[test]
    fn required_argument_for_optional_field_is_caught() {
        mutant(
            "shelf_id: Option<i32>",
            "shelf_id: i32",
            &["`shelfId` необязательно"],
        );
        mutant(
            "tags: Option<Vec<String>>",
            "tags: Vec<String>",
            &["`tags` необязательно"],
        );
    }

    #[test]
    fn command_without_route_is_caught() {
        mutant("fn box_get(", "fn box_look(", &["нет маршрута"]);
    }

    /// Путь маршрута, заданный константой, виден гейту; чужая константа маршрутом не станет.
    #[test]
    fn route_from_link_proto_constant_is_found() {
        let cmds = GOOD.replace("fn box_get(", "fn link_prefs_get(");
        let http = |path: &str| {
            let src = HTTP.replace("\"/api/v1/box_get\"", path);
            assert_ne!(src, HTTP);
            [prepare(&inline_link_paths(&src))]
        };
        let dto = [prepare(DTO)];
        let (_, bad) = check(&cmds, &http("link_proto::PATH_PREFS_GET"), &dto);
        assert_eq!(bad, Vec::<String>::new());
        let (_, bad) = check(&cmds, &http("link_proto::PATH_RESUME"), &dto);
        assert_eq!(bad.len(), 1, "{bad:?}");
        assert!(bad[0].contains("нет маршрута"), "{bad:?}");
    }

    #[test]
    fn double_registration_is_counted() {
        let once = prepare("collect_commands![crate::a::boxes::box_get, x::boxes::box_get_all]");
        let twice = prepare("collect_commands![a::boxes::box_get, a::boxes::box_get]");
        assert_eq!(registrations(&once, "boxes", "box_get"), 1);
        assert_eq!(registrations(&twice, "boxes", "box_get"), 2);
        assert_eq!(registrations(&once, "boxes", "box_save"), 0);
    }
}
