//! Позиционный гейт CR-01, эшелон 2 (Phase 47-12, T-47-12-01/02).
//!
//! Каждая функция `im_service.rs` с параметром `caller: &Identity` вызывает
//! `require_active_caller_on(` ПЕРВЫМ действием внутри замыкания писателя
//! (`.execute(move`) либо читателя (`spawn_blocking(move`): после якоря
//! замыкания и раньше любого `repo.`, `im_ops::`, `tx.` и `conversation_dto_on(`.
//! Инвентарь точный: 13 функций, из них 12 проверяют сами, одна (`send`)
//! освобождена, потому что целиком делегирует в `send_request`.
//! Мутационные доказательства — на реальном исходнике, якоря уникальны.

use std::path::PathBuf;

const SERVICE: &str = "src/services/im_service.rs";
const CHECK: &str = "require_active_caller_on(";

/// Все функции с `caller: &Identity` (точный инвентарь).
const CALLER_FNS: &[&str] = &[
    "send",
    "send_request",
    "people_search",
    "open_dialog",
    "room_create",
    "members_add",
    "member_remove",
    "leave",
    "transfer_author",
    "members_list",
    "pin",
    "edit",
    "delete",
    "react",
    "reactions_unread",
    "reactions_seen",
    "message_pin",
    "forward",
    "message_info",
    "search",
    "mark_read",
    "list",
    "sync",
    "history",
    "draft_put",
    "draft_list",
    "emoji_recent_list",
    "emoji_use",
    "link_prefs_get",
    "link_prefs_set",
    "hide",
    "mute",
];
const TOTAL: usize = 32;
const CHECKED: usize = 31;
/// (функция, причина): освобождение действительно, только пока тело вызывает `delegate(`.
const EXEMPT: &[(&str, &str, &str)] = &[("send", "делегирует в send_request", "send_request(")];

fn read_service() -> String {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(SERVICE);
    std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("read {}: {e}", p.display()))
}

/// Убирает `//`-комментарии, схлопывает пробелы и приклеивает ведущую точку.
fn normalize(src: &str) -> String {
    let mut no_comments = String::new();
    for line in src.lines() {
        let mut in_str = false;
        let b = line.as_bytes();
        let mut cut = line.len();
        let mut i = 0;
        while i < b.len() {
            match b[i] {
                b'\\' if in_str => i += 1,
                b'"' => in_str = !in_str,
                b'/' if !in_str && i + 1 < b.len() && b[i + 1] == b'/' => {
                    cut = i;
                    break;
                }
                _ => {}
            }
            i += 1;
        }
        no_comments.push_str(&line[..cut]);
        no_comments.push('\n');
    }
    no_comments
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace(" .", ".")
}

/// `(имя, начало, конец)` каждой `fn` (конец — заголовок следующей или EOF).
fn fns(s: &str) -> Vec<(String, usize, usize)> {
    let mut heads = Vec::new();
    let mut from = 0;
    while let Some(p) = s[from..].find("fn ") {
        let at = from + p;
        let prev_ok = at == 0 || s.as_bytes()[at - 1] == b' ';
        let name: String = s[at + 3..]
            .chars()
            .take_while(|c| c.is_alphanumeric() || *c == '_')
            .collect();
        if prev_ok && !name.is_empty() {
            heads.push((name, at));
        }
        from = at + 3;
    }
    heads
        .iter()
        .enumerate()
        .map(|(k, (n, st))| (n.clone(), *st, heads.get(k + 1).map_or(s.len(), |h| h.1)))
        .collect()
}

fn mutate_in_fn(src: &str, fn_header: &str, anchor: &str, with: &str) -> String {
    assert_eq!(
        src.matches(fn_header).count(),
        1,
        "заголовок не уникален: {fn_header}"
    );
    let start = src.find(fn_header).unwrap();
    let rest = &src[start + fn_header.len()..];
    let end = start
        + fn_header.len()
        + rest
            .find("\n    ///")
            .or_else(|| rest.find("\n    pub "))
            .unwrap_or(rest.len());
    let body = &src[start..end];
    assert_eq!(
        body.matches(anchor).count(),
        1,
        "якорь не уникален в `{fn_header}`: {anchor}"
    );
    format!(
        "{}{}{}",
        &src[..start],
        body.replacen(anchor, with, 1),
        &src[end..]
    )
}

fn replace_once(src: &str, anchor: &str, with: &str) -> String {
    assert_eq!(
        src.matches(anchor).count(),
        1,
        "якорь не уникален: {anchor}"
    );
    src.replacen(anchor, with, 1)
}

fn check(src: &str) -> Result<(), String> {
    let s = normalize(src);
    let f = fns(&s);
    let mut v: Vec<String> = Vec::new();
    let with_caller: Vec<&(String, usize, usize)> = f
        .iter()
        .filter(|(_, a, b)| s[*a..*b].contains("caller: &Identity"))
        .collect();
    let names: Vec<&str> = with_caller.iter().map(|(n, _, _)| n.as_str()).collect();
    if names.len() != TOTAL {
        v.push(format!(
            "инвентарь: функций с caller {}, ожидалось {TOTAL}: {names:?}",
            names.len()
        ));
    }
    let mut checked = 0usize;
    for (name, a, b) in &with_caller {
        let body = &s[*a..*b];
        if let Some((_, _, delegate)) = EXEMPT.iter().find(|(n, _, _)| n == name) {
            if !body.contains(delegate) {
                v.push(format!(
                    "`{name}`: освобождение недействительно, нет вызова {delegate}"
                ));
            }
            continue;
        }
        if !CALLER_FNS.contains(&name.as_str()) {
            v.push(format!(
                "`{name}`: функция с caller вне инвентаря и без проверки"
            ));
        }
        let anchor = [".execute(move", "spawn_blocking(move"]
            .iter()
            .filter_map(|m| body.find(m))
            .min();
        let Some(anchor) = anchor else {
            v.push(format!(
                "`{name}`: нет якоря замыкания (.execute(move / spawn_blocking(move)"
            ));
            continue;
        };
        let Some(check_at) = body[anchor..].find(CHECK).map(|p| p + anchor) else {
            v.push(format!("`{name}`: нет вызова {CHECK}) внутри замыкания"));
            continue;
        };
        let first_other = ["repo.", "im_ops::", "tx.", "conversation_dto_on("]
            .iter()
            .flat_map(|m| {
                body[anchor..]
                    .match_indices(m)
                    .map(|(p, _)| p + anchor)
                    .filter(|&p| {
                        !(*m == "im_ops::" && body[p..].starts_with("im_ops::require_active"))
                    })
                    .collect::<Vec<_>>()
            })
            .min();
        if let Some(o) = first_other {
            if o < check_at {
                v.push(format!(
                    "`{name}`: проверка стоит позже первого обращения к данным"
                ));
                continue;
            }
        }
        checked += 1;
    }
    if checked != CHECKED {
        v.push(format!(
            "проверяющих функций {checked}, ожидалось {CHECKED}"
        ));
    }
    if v.is_empty() {
        Ok(())
    } else {
        Err(v.join("; "))
    }
}

#[test]
fn every_caller_method_checks_active_caller() {
    let src = read_service();
    assert_eq!(EXEMPT.len(), 1);
    assert_eq!(CALLER_FNS.len(), TOTAL);
    check(&src).unwrap_or_else(|e| panic!("{e}"));
}

const CALL_WRITER: &str = "                im_ops::require_active_caller_on(&tx, user_id)?;\n";
const CALL_READER: &str = "            im_ops::require_active_caller_on(&conn, user_id)?;\n";

#[test]
fn mutant_remove_check_in_sync_is_red() {
    let m = mutate_in_fn(&read_service(), "pub async fn sync(", CALL_READER, "");
    let e = check(&m).expect_err("гейт обязан краснеть");
    assert!(e.contains("`sync`"), "{e}");
}

#[test]
fn mutant_remove_check_in_send_request_is_red() {
    let m = mutate_in_fn(
        &read_service(),
        "pub async fn send_request(",
        CALL_WRITER,
        "",
    );
    let e = check(&m).expect_err("гейт обязан краснеть");
    assert!(e.contains("`send_request`"), "{e}");
}

#[test]
fn mutant_move_check_after_repo_call_in_pin_is_red() {
    let src = read_service();
    let m = mutate_in_fn(&src, "pub async fn pin(", CALL_WRITER, "");
    let m = mutate_in_fn(
        &m,
        "pub async fn pin(",
        "                if pinned {\n",
        &format!("{CALL_WRITER}                if pinned {{\n"),
    );
    let e = check(&m).expect_err("гейт обязан краснеть");
    assert!(e.contains("`pin`") && e.contains("позже"), "{e}");
}

#[test]
fn mutant_new_caller_fn_without_check_is_red() {
    let m = replace_once(
        &read_service(),
        "    pub async fn people_search(",
        "    pub async fn probe(&self, caller: &Identity) -> Result<(), AppError> {\n        \
         let _ = caller;\n        Ok(())\n    }\n\n    pub async fn people_search(",
    );
    let e = check(&m).expect_err("гейт обязан краснеть");
    assert!(e.contains("`probe`"), "{e}");
}

#[test]
fn mutant_send_stops_delegating_is_red() {
    let m = mutate_in_fn(
        &read_service(),
        "pub async fn send(",
        "self.send_request(",
        "self.send_requestx(",
    );
    let e = check(&m).expect_err("гейт обязан краснеть");
    assert!(e.contains("освобождение недействительно"), "{e}");
}
