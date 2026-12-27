//! Гейт против обхода вычислителя доступа (Phase 55-09, RCH-02, T-55-23).
//!
//! Доступ вызывающего к беседе даёт только `im_access::access_on`. Строка `im_members`
//! (`member_row_on`) доступом не является: у беседы заявки и объявления она ничего не
//! значит (D-02). Поэтому:
//!
//! 1. каждое обращение к `member_row_on` в `trackly-app/src` и `repos/im_*` стоит в
//!    инвентаре (файл, функция, число, причина); лишнее и пропавшее - падение;
//! 2. вид беседы не сравнивается со строками: ветвления идут по `ConversationKind`
//!    через `match` (D-09).
//!
//! Мутационные доказательства - на реальном исходнике, якоря уникальны.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const CALL: &str = "member_row_on";
const KINDS: &[&str] = &["dialog", "room", "request", "announcement", "everyone"];

const IM_SERVICE: &str = "app/services/im_service.rs";
const IM_OPS: &str = "infra/repos/im_ops.rs";
const IM_ACCESS: &str = "infra/repos/im_access.rs";

/// (файл, функция, число обращений, причина). Везде, кроме самого вычислителя, это
/// проверка членства ЦЕЛИ операции, а не доступа вызывающего.
const INVENTORY: &[(&str, &str, usize, &str)] = &[
    (
        IM_OPS,
        "open_to_all_core_on",
        1,
        "«Открыть для всех»: есть ли строка личного состояния; доступ уже проверен вызывающей операцией",
    ),
    (
        IM_ACCESS,
        "access_on",
        1,
        "сам вычислитель: членство даёт доступ только к диалогу и комнате",
    ),
    (
        IM_ACCESS,
        "everyone_access_on",
        1,
        "личное состояние комнаты «для всех»; доступ уже решён по users",
    ),
    (
        IM_SERVICE,
        "resolve_mentions_on",
        1,
        "присутствие упомянутого: отсутствующему упоминание не доставляется",
    ),
    (
        IM_OPS,
        "leave_everyone_on",
        1,
        "личное состояние выходящего: заводится, если строки нет; доступ проверил leave_on",
    ),
    (
        IM_OPS,
        "add_one_member_on",
        1,
        "цель: вернуть вышедшего или добавить новую строку",
    ),
    (
        IM_OPS,
        "add_members_on",
        1,
        "цель: действующего участника не добавляют повторно",
    ),
    (
        IM_OPS,
        "depart_on",
        1,
        "выбывающий: был ли он Автором; доступ проверил вызывающий",
    ),
    (
        IM_OPS,
        "remove_member_on",
        1,
        "цель: исключить можно только действующего участника",
    ),
    (
        IM_OPS,
        "assign_author_core_on",
        1,
        "цель: назначаемого Автора при необходимости сначала добавляют",
    ),
    (
        IM_OPS,
        "transfer_author_on",
        1,
        "цель: роль передают только действующему участнику",
    ),
];

type Sources = BTreeMap<String, String>;

fn collect(dir: &Path, root: &Path, prefix: &str, keep: &dyn Fn(&str) -> bool, out: &mut Sources) {
    for entry in std::fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())) {
        let path = entry.expect("entry").path();
        if path.is_dir() {
            collect(&path, root, prefix, keep, out);
            continue;
        }
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if !name.ends_with(".rs") || !keep(name) {
            continue;
        }
        let rel = path.strip_prefix(root).expect("rel");
        let src = std::fs::read_to_string(&path).expect("read source");
        out.insert(
            format!("{prefix}/{}", rel.display()).replace('\\', "/"),
            src,
        );
    }
}

fn sources() -> Sources {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let app = manifest.join("src");
    let infra = manifest.join("../trackly-infra/src");
    let mut out = Sources::new();
    collect(&app, &app, "app", &|_| true, &mut out);
    collect(
        &infra.join("repos"),
        &infra,
        "infra",
        &|n| n.starts_with("im_"),
        &mut out,
    );
    out
}

/// Убирает комментарии (`//` и `/* */`), схлопывает пробелы. Строки не трогает.
fn normalize(src: &str) -> String {
    let mut out = String::new();
    let mut chars = src.chars().peekable();
    let (mut in_str, mut block) = (false, 0usize);
    while let Some(c) = chars.next() {
        if block > 0 {
            if c == '*' && chars.peek() == Some(&'/') {
                chars.next();
                block -= 1;
            } else if c == '/' && chars.peek() == Some(&'*') {
                chars.next();
                block += 1;
            }
            continue;
        }
        if in_str {
            out.push(c);
            if c == '\\' {
                out.extend(chars.next());
            } else if c == '"' {
                in_str = false;
            }
            continue;
        }
        match c {
            '"' => {
                in_str = true;
                out.push(c);
            }
            // Символьный литерал с кавычкой не открывает строку.
            '\'' if chars.peek() == Some(&'"') => {
                out.push(c);
                out.extend(chars.next());
            }
            '/' if chars.peek() == Some(&'/') => {
                for n in chars.by_ref() {
                    if n == '\n' {
                        break;
                    }
                }
                out.push(' ');
            }
            '/' if chars.peek() == Some(&'*') => {
                chars.next();
                block = 1;
                out.push(' ');
            }
            _ => out.push(c),
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn is_ident(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// Имя последней функции, объявленной до позиции `at`.
fn enclosing_fn(s: &str, at: usize) -> String {
    s[..at]
        .match_indices("fn ")
        .filter(|(p, _)| *p == 0 || !is_ident(s.as_bytes()[p - 1]))
        .filter_map(|(p, _)| {
            let name: String = s[p + 3..]
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .collect();
            (!name.is_empty()).then_some(name)
        })
        .last()
        .unwrap_or_default()
}

/// Обращения к `member_row_on` (вызов или ссылка на метод), без его объявления.
fn check_member_rows(src: &Sources) -> Result<(), String> {
    let mut found: BTreeMap<(String, String), usize> = BTreeMap::new();
    for (file, text) in src {
        let s = normalize(text);
        for (p, _) in s.match_indices(CALL) {
            let b = s.as_bytes();
            let whole = (p == 0 || !is_ident(b[p - 1]))
                && b.get(p + CALL.len()).is_none_or(|n| !is_ident(*n));
            if !whole || s[..p].ends_with("fn ") {
                continue;
            }
            *found
                .entry((file.clone(), enclosing_fn(&s, p)))
                .or_default() += 1;
        }
    }
    let mut v = Vec::new();
    for ((file, func), n) in &found {
        match INVENTORY.iter().find(|i| i.0 == file && i.1 == func) {
            Some(i) if i.2 == *n => {}
            Some(i) => v.push(format!(
                "{file}::{func}: обращений {n}, в инвентаре {}",
                i.2
            )),
            None => v.push(format!(
                "{file}::{func}: {CALL} вне инвентаря - доступ даёт только access_on"
            )),
        }
    }
    for (file, func, _, _) in INVENTORY {
        if !found.contains_key(&(file.to_string(), func.to_string())) {
            v.push(format!("{file}::{func}: обращение из инвентаря пропало"));
        }
    }
    if v.is_empty() {
        Ok(())
    } else {
        Err(v.join("; "))
    }
}

/// Тело макроса от открывающей скобки до парной.
fn balanced(s: &str) -> &str {
    let (mut depth, mut in_str, mut escaped) = (0usize, false, false);
    for (i, c) in s.char_indices() {
        if in_str {
            match c {
                _ if escaped => escaped = false,
                '\\' => escaped = true,
                '"' => in_str = false,
                _ => {}
            }
            continue;
        }
        match c {
            '"' => in_str = true,
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return &s[..=i];
                }
            }
            _ => {}
        }
    }
    s
}

/// Сравнения вида беседы со строкой: `==`, `!=`, `matches!`, `.eq(`, ветки `match`.
fn check_kind_strings(src: &Sources) -> Result<(), String> {
    let mut v = Vec::new();
    for (file, text) in src {
        let s = normalize(text);
        for kind in KINDS {
            let lit = format!("\"{kind}\"");
            for form in [
                format!("== {lit}"),
                format!("!= {lit}"),
                format!("{lit} =="),
                format!("{lit} !="),
                format!(".eq({lit})"),
                format!(".ne({lit})"),
                format!("{lit} =>"),
                format!("{lit} |"),
            ] {
                for (p, _) in s.match_indices(&form) {
                    v.push(format!("{file}::{}: {form}", enclosing_fn(&s, p)));
                }
            }
            for (p, _) in s.match_indices("matches!(") {
                if balanced(&s[p + "matches!".len()..]).contains(&lit) {
                    v.push(format!("{file}::{}: matches! с {lit}", enclosing_fn(&s, p)));
                }
            }
        }
    }
    if v.is_empty() {
        Ok(())
    } else {
        Err(v.join("; "))
    }
}

/// Правка тела одной функции реального исходника: заголовок и якорь уникальны.
fn mutate_in_fn(src: &mut Sources, file: &str, header: &str, anchor: &str, with: &str) {
    let text = src.get(file).unwrap_or_else(|| panic!("нет файла {file}"));
    assert_eq!(
        text.matches(header).count(),
        1,
        "заголовок не уникален: {header}"
    );
    let start = text.find(header).unwrap();
    let rest = &text[start + header.len()..];
    let end = start
        + header.len()
        + ["\n    ///", "\n    pub ", "\n///", "\nfn ", "\npub "]
            .iter()
            .filter_map(|m| rest.find(m))
            .min()
            .unwrap_or(rest.len());
    let body = &text[start..end];
    assert_eq!(
        body.matches(anchor).count(),
        1,
        "якорь не уникален в `{header}`: {anchor}"
    );
    let new = format!(
        "{}{}{}",
        &text[..start],
        body.replacen(anchor, with, 1),
        &text[end..]
    );
    src.insert(file.to_string(), new);
}

const HISTORY: &str = "pub async fn history(";
const HISTORY_ANCHOR: &str = "let w = member_window(m.visible_from_seq, left);";

fn bypass_in_history(src: &mut Sources) {
    mutate_in_fn(
        src,
        IM_SERVICE,
        HISTORY,
        HISTORY_ANCHOR,
        &format!("let _ = repo.member_row_on(&tx, conversation_id, user_id)?;\n{HISTORY_ANCHOR}"),
    );
}

#[test]
fn member_row_reads_match_inventory() {
    let src = sources();
    for file in [IM_SERVICE, IM_OPS, IM_ACCESS] {
        assert!(src.contains_key(file), "нет файла {file}");
    }
    assert!(INVENTORY.iter().all(|i| !i.3.is_empty()));
    check_member_rows(&src).unwrap_or_else(|e| panic!("{e}"));
}

#[test]
fn conversation_kind_is_not_compared_as_string() {
    check_kind_strings(&sources()).unwrap_or_else(|e| panic!("{e}"));
}

#[test]
fn mutant_member_row_in_history_is_red() {
    let mut src = sources();
    bypass_in_history(&mut src);
    let e = check_member_rows(&src).expect_err("гейт обязан краснеть");
    assert!(e.contains("::history:"), "{e}");
}

#[test]
fn mutant_allowed_call_moved_to_another_fn_is_red() {
    let mut src = sources();
    mutate_in_fn(
        &mut src,
        IM_SERVICE,
        "fn resolve_mentions_on(",
        ".member_row_on(conn, conv.id, uid)",
        ".member_row_off(conn, conv.id, uid)",
    );
    bypass_in_history(&mut src);
    // Общее число обращений не изменилось.
    let e = check_member_rows(&src).expect_err("гейт обязан краснеть");
    assert!(
        e.contains("::history:")
            && e.contains("resolve_mentions_on: обращение из инвентаря пропало"),
        "{e}"
    );
}

#[test]
fn comments_are_not_counted() {
    let mut src = sources();
    mutate_in_fn(
        &mut src,
        IM_SERVICE,
        HISTORY,
        HISTORY_ANCHOR,
        &format!("// repo.member_row_on(&tx, id, user)\n/* member_row_on( */\n{HISTORY_ANCHOR}"),
    );
    check_member_rows(&src).unwrap_or_else(|e| panic!("{e}"));
}

#[test]
fn mutant_kind_string_comparisons_are_red() {
    for probe in [
        "if conv.kind.as_str() == \"room\" {}",
        "if \"request\" != kind {}",
        "let _ = matches!(\n kind.as_str(),\n \"dialog\" | \"other\"\n );",
        "match kind.as_str() { \"announcement\" => {} _ => {} }",
    ] {
        let mut src = sources();
        mutate_in_fn(
            &mut src,
            IM_SERVICE,
            HISTORY,
            HISTORY_ANCHOR,
            &format!("{probe}\n{HISTORY_ANCHOR}"),
        );
        let e = check_kind_strings(&src).expect_err(probe);
        assert!(e.contains("::history:"), "{probe}: {e}");
    }
}
