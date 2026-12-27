//! Гейт мест запуска сервера приложения (Phase 55.2): каждая функция, вызывающая
//! `start_server_with_drain(`, обязана запустить и тикер присутствия
//! (`spawn_presence_ticker(`), иначе на этом пути запуска кружки не обновляются.
//!
//! Инвентарь идёт от исходников `src/**`, поэтому новое место запуска краснит гейт
//! само.
//!
//! IN-04 ревью 55.2: не только счёт. В каждой функции запуска тикер получает токен
//! ИНСТАНСА сервера (`let child_token = ctx.shutdown.child_token();`,
//! `spawn_presence_ticker(ctx, child_token.clone())`), тот же токен уходит в
//! `start_server_with_drain`, и порядок «токен -> тикер -> запуск» соблюдён. Мутации
//! реального исходника (подмена токена, тикер после запуска) обязаны краснить проверку.
//! Чего гейт не видит: вызов в мёртвой ветке (`if false { … }`).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const LAUNCH: &str = "start_server_with_drain(";
const TICKER: &str = "spawn_presence_ticker(";

/// (файл, функция, причина): обёртки, не поднимающие сервер приложения сами.
const EXEMPT: &[(&str, &str, &str)] = &[
    (
        "server/mod.rs",
        "start_server",
        "обёртка над готовым Router, AppCtx не получает",
    ),
    (
        "server/mod.rs",
        "start_server_on_addr",
        "обёртка: bind по адресу и передача готового Router, AppCtx не получает",
    ),
];

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("read_dir") {
        let path = entry.expect("entry").path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// Исходник без строк-комментариев.
fn code_of(src: &str) -> String {
    src.lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Позиции вызовов `needle` (объявление `fn needle` вызовом не считается).
fn calls(code: &str, needle: &str) -> Vec<usize> {
    code.match_indices(needle)
        .map(|(i, _)| i)
        .filter(|&i| !code[..i].ends_with("fn "))
        .collect()
}

/// Имя функции, внутри которой стоит позиция `at`.
fn enclosing_fn(code: &str, at: usize) -> String {
    let start = code[..at].rfind("fn ").expect("вызов вне функции") + 3;
    code[start..]
        .chars()
        .take_while(|c| c.is_alphanumeric() || *c == '_')
        .collect()
}

const CHILD: &str = "let child_token = ctx.shutdown.child_token();";
const TICKER_CALL: &str = "spawn_presence_ticker(ctx, child_token.clone());";

/// Тело функции верхнего уровня, внутри которой стоит позиция `at` (до `\n}`).
fn body_at(code: &str, at: usize) -> &str {
    let start = code[..at].rfind("fn ").expect("вызов вне функции");
    let end = code[at..].find("\n}").map_or(code.len(), |e| at + e);
    &code[start..end]
}

/// Аргументы вызова, начинающегося в `at` (до парной закрывающей скобки).
fn call_args(code: &str, at: usize) -> &str {
    let open = at + code[at..].find('(').expect("(");
    let mut depth = 0usize;
    for (i, c) in code[open..].char_indices() {
        match c {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return &code[open + 1..open + i];
                }
            }
            _ => {}
        }
    }
    panic!("нет парной скобки");
}

/// Нарушения токена и порядка в функциях запуска файла (кроме освобождённых).
fn launch_violations(rel: &str, code: &str) -> Vec<String> {
    let mut bad = Vec::new();
    for at in calls(code, LAUNCH) {
        let func = enclosing_fn(code, at);
        if EXEMPT.iter().any(|(f, n, _)| *f == rel && *n == func) {
            continue;
        }
        let body = body_at(code, at);
        let launch = body.find(LAUNCH).expect("launch");
        let tag = format!("{rel}::{func}");
        let Some(child) = body.find(CHILD) else {
            bad.push(format!("{tag}: нет «{CHILD}»"));
            continue;
        };
        let tickers: Vec<_> = body.match_indices(TICKER_CALL).map(|(i, _)| i).collect();
        if tickers.len() != 1 {
            bad.push(format!(
                "{tag}: «{TICKER_CALL}» встречается {} раз",
                tickers.len()
            ));
            continue;
        }
        if !(child < tickers[0] && tickers[0] < launch) {
            bad.push(format!("{tag}: порядок «токен -> тикер -> запуск» нарушен"));
        }
        let args: Vec<_> = call_args(body, launch)
            .split(',')
            .map(|a| a.trim().to_string())
            .collect();
        if !args.iter().any(|a| a == "child_token") {
            bad.push(format!("{tag}: в {LAUNCH} уходит не child_token: {args:?}"));
        }
    }
    bad
}

fn src_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src")
}

fn real_code(rel: &str) -> String {
    code_of(&std::fs::read_to_string(src_root().join(rel)).expect("read"))
}

const LAUNCH_FILES: [&str; 3] = ["server/mod.rs", "http/settings.rs", "tauri_cmds/auth.rs"];

#[test]
fn presence_ticker_gets_instance_token_before_launch() {
    for rel in LAUNCH_FILES {
        let bad = launch_violations(rel, &real_code(rel));
        assert!(bad.is_empty(), "{bad:#?}");
    }
}

/// Мутации реального исходника: каждая обязана дать нарушение в своём файле.
#[test]
fn presence_ticker_token_gate_catches_mutations() {
    let swap = |code: &str, from: &str, to: &str| {
        assert_eq!(
            code.matches(from).count(),
            1,
            "якорь мутации не уникален: {from}"
        );
        code.replacen(from, to, 1)
    };
    for rel in LAUNCH_FILES {
        let code = real_code(rel);
        let ticker_line = code
            .lines()
            .find(|l| l.contains(TICKER_CALL))
            .expect("строка тикера")
            .to_string();
        let mutants = [
            (
                "тикеру отдан токен приложения",
                swap(
                    &code,
                    TICKER_CALL,
                    "spawn_presence_ticker(ctx, ctx.shutdown.clone());",
                ),
            ),
            (
                "токен инстанса не дочерний",
                swap(&code, CHILD, "let child_token = ctx.shutdown.clone();"),
            ),
            ("тикер после запуска", {
                let without = swap(&code, &format!("{ticker_line}\n"), "");
                let at = without.find(LAUNCH).expect("launch");
                let close = at + without[at..].find(".await").expect(".await");
                format!(
                    "{}.await; {TICKER_CALL}{}",
                    &without[..close],
                    &without[close + 6..]
                )
            }),
            (
                "серверу отдан другой токен",
                swap(
                    &code,
                    "            child_token,\n",
                    "            other_token,\n",
                ),
            ),
        ];
        for (name, mutated) in mutants {
            assert!(
                !launch_violations(rel, &mutated).is_empty(),
                "{rel}: мутант «{name}» не пойман"
            );
        }
    }
}

#[test]
fn every_server_launch_starts_presence_ticker() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    rust_files(&root, &mut files);

    let mut launches: BTreeMap<(String, String), usize> = BTreeMap::new();
    let mut tickers: BTreeMap<(String, String), usize> = BTreeMap::new();
    for path in files {
        let rel = path
            .strip_prefix(&root)
            .expect("prefix")
            .to_string_lossy()
            .replace('\\', "/");
        let code = code_of(&std::fs::read_to_string(&path).expect("read"));
        for at in calls(&code, LAUNCH) {
            *launches
                .entry((rel.clone(), enclosing_fn(&code, at)))
                .or_default() += 1;
        }
        for at in calls(&code, TICKER) {
            *tickers
                .entry((rel.clone(), enclosing_fn(&code, at)))
                .or_default() += 1;
        }
    }

    for (file, func, reason) in EXEMPT {
        assert!(
            launches
                .remove(&(file.to_string(), func.to_string()))
                .is_some(),
            "освобождение устарело: {file}::{func} ({reason})"
        );
    }

    for file in ["server/mod.rs", "http/settings.rs", "tauri_cmds/auth.rs"] {
        assert!(
            launches.keys().any(|(f, _)| f == file),
            "в {file} не найдено место запуска сервера — инвентарь сломан"
        );
    }

    for (key, expected) in &launches {
        let actual = tickers.get(key).copied().unwrap_or(0);
        assert!(
            actual >= *expected,
            "{}::{}: запусков сервера {expected}, вызовов {TICKER} {actual}",
            key.0,
            key.1
        );
    }
}

/// Тело функции `name` (от `fn name(` до следующего `fn ` верхнего уровня или конца).
fn fn_body<'a>(code: &'a str, name: &str) -> &'a str {
    let start = code
        .find(&format!("fn {name}("))
        .unwrap_or_else(|| panic!("нет fn {name}"));
    let rest = &code[start + 3..];
    let end = rest
        .find("\nasync fn ")
        .or_else(|| rest.find("\nfn "))
        .unwrap_or(rest.len());
    &rest[..end]
}

/// IN-02 ревью 55.2: соединение регистрируется в `PresenceHub` только в `ws_loop`,
/// ПОСЛЕ первой проверки допуска с выходом при отказе и ДО hello и цикла. Гейт по
/// порядку позиций, а не по числу вызовов: перенос регистрации выше проверки краснит его.
#[test]
fn ws_presence_registers_after_first_access_check() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/http/ws.rs");
    let code = code_of(&std::fs::read_to_string(path).expect("read ws.rs"));
    const CONNECT: &str = "presence_hub.connect(";
    let all = calls(&code, CONNECT);
    assert_eq!(all.len(), 1, "{CONNECT}: вызовов {}, нужен один", all.len());
    assert_eq!(
        enclosing_fn(&code, all[0]),
        "ws_loop",
        "{CONNECT} вне ws_loop"
    );

    let body = fn_body(&code, "ws_loop");
    let pos = |needle: &str| {
        body.find(needle)
            .unwrap_or_else(|| panic!("в ws_loop нет «{needle}»"))
    };
    let check = pos("if !still_allowed(access.as_ref(), &mut identity).await {");
    let reject = pos("send_revoked_close(&mut socket, is_link).await;\n        return;\n    }");
    let connect = pos(CONNECT);
    let hello = pos("send_text(&mut socket, &hello.to_string())");
    let lp = pos("\n    loop {");
    assert!(
        check < reject && reject < connect,
        "регистрация присутствия раньше проверки допуска или без выхода при отказе"
    );
    assert!(
        connect < hello && hello < lp,
        "регистрация после hello или в цикле"
    );
}
