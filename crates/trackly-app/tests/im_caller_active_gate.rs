//! Позиционный гейт CR-01, эшелон 2 (Phase 47-12, T-47-12-01/02).
//!
//! Каждая функция `im_service.rs` с параметром `caller: &Identity` вызывает
//! `require_active_caller_on(` ПЕРВЫМ действием внутри замыкания писателя
//! (`.execute(move`) либо читателя (`spawn_blocking(move`): после якоря
//! замыкания и раньше любого `repo.`, `im_ops::`, `tx.` и `conversation_dto_on(`.
//! Инвентарь точный (`TOTAL`/`CHECKED`): все проверяют сами, одна (`send`)
//! освобождена, потому что целиком делегирует в `send_request`.
//! Мутационные доказательства — на реальном исходнике, якоря уникальны.

use std::path::PathBuf;

const SERVICE: &str = "src/services/im_service.rs";
/// Сервис модерации (Фаза 52): тот же гейт, свои числа; растут планами, добавляющими функции с caller.
const SERVICE_MOD: &str = "src/services/im_moderation_service.rs";
/// Сервис чата заявки (Фаза 56).
const SERVICE_REQ: &str = "src/services/request_chat_service.rs";
const CHECK: &str = "require_active_caller_on(";

/// Все функции с `caller: &Identity` (точный инвентарь).
const CALLER_FNS: &[&str] = &[
    "send",
    "send_request",
    "people_search",
    "open_dialog",
    "room_create",
    "everyone_overview",
    "members_add",
    "member_remove",
    "leave",
    "room_return",
    "room_open_to_all",
    "transfer_author",
    "members_list",
    "pin",
    "edit",
    "delete",
    "react",
    "reactions_unread",
    "reactions_seen",
    "mentions_seen",
    "mention_notices",
    "mention_notice_hide",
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
    "presence_snapshot",
    "typing",
];
const TOTAL: usize = 40;
const CHECKED: usize = 39;
/// (функция, причина): освобождение действительно, только пока тело вызывает `delegate(`.
const EXEMPT: &[(&str, &str, &str)] = &[("send", "делегирует в send_request", "send_request(")];

/// Инвентарь модерации: на каркасе пуст.
const CALLER_FNS_MOD: &[&str] = &[
    "mode_enable",
    "mode_disable",
    "mode_get",
    "log_list",
    "message_purge",
    "message_delete",
    "deleted_list",
    "deleted_show",
    "conversations_list",
    "requests_list",
    "conversation_open",
    "history",
    "message_info",
    "revisions",
    "file_download_log",
    "rooms_list",
    "people_search",
    "author_assign",
    "room_archive",
    "room_unarchive",
    "room_open_to_all",
];
const TOTAL_MOD: usize = 22;
const CHECKED_MOD: usize = 21;
/// (функция, причина, делегат): системные функции без caller сюда не входят — у них нет `caller`.
/// Закрытие режима по таймауту/выходу/рестарту (close_key, sweep, close_link_modes, restore_unpaired) — системный
/// вызов без caller; вердикт «публикация false» записывается в im_changed_gate (VERDICTS_MOD).
const EXEMPT_MOD: &[(&str, &str, &str)] = &[(
    "mode_set",
    "делегирует в mode_enable / mode_disable, где стоят проверки",
    "mode_enable(",
)];

/// Описание одного проверяемого файла сервиса.
struct Inv {
    callers: &'static [&'static str],
    total: usize,
    checked: usize,
    exempt: &'static [(&'static str, &'static str, &'static str)],
    /// `require_mode(` стоит после `require_active_caller_on(` и раньше любого обращения к данным.
    mode_order: bool,
}

const INV_IM: Inv = Inv {
    callers: CALLER_FNS,
    total: TOTAL,
    checked: CHECKED,
    exempt: EXEMPT,
    mode_order: false,
};
const INV_MOD: Inv = Inv {
    callers: CALLER_FNS_MOD,
    total: TOTAL_MOD,
    checked: CHECKED_MOD,
    exempt: EXEMPT_MOD,
    mode_order: true,
};

const INV_REQ: Inv = Inv {
    callers: &[
        "open",
        "events",
        "events_read",
        "unread",
        "search",
        "people",
        "mute",
        "feed",
        "search_requests",
    ],
    total: 9,
    checked: 9,
    exempt: &[],
    mode_order: false,
};

fn read_service() -> String {
    read_file(SERVICE)
}

fn read_file(rel: &str) -> String {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(rel);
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
    check_inv(src, &INV_IM)
}

fn check_inv(src: &str, inv: &Inv) -> Result<(), String> {
    let (total, expected_checked, exempt, caller_fns) =
        (inv.total, inv.checked, inv.exempt, inv.callers);
    let s = normalize(src);
    let f = fns(&s);
    let mut v: Vec<String> = Vec::new();
    let with_caller: Vec<&(String, usize, usize)> = f
        .iter()
        .filter(|(_, a, b)| s[*a..*b].contains("caller: &Identity"))
        .collect();
    let names: Vec<&str> = with_caller.iter().map(|(n, _, _)| n.as_str()).collect();
    if names.len() != total {
        v.push(format!(
            "инвентарь: функций с caller {}, ожидалось {total}: {names:?}",
            names.len()
        ));
    }
    let mut checked = 0usize;
    for (name, a, b) in &with_caller {
        let body = &s[*a..*b];
        if let Some((_, _, delegate)) = exempt.iter().find(|(n, _, _)| n == name) {
            if !body.contains(delegate) {
                v.push(format!(
                    "`{name}`: освобождение недействительно, нет вызова {delegate}"
                ));
            }
            continue;
        }
        if !caller_fns.contains(&name.as_str()) {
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
        // `access_on(` ловит и `im_access::access_on`, и `require_access_on`.
        let first_other = [
            "repo.",
            "im_ops::",
            "tx.",
            "conversation_dto_on(",
            "access_on(",
            "request_chat::",
            "request_feed::",
            "require_viewer_on(",
        ]
        .iter()
        .flat_map(|m| {
            body[anchor..]
                .match_indices(m)
                .map(|(p, _)| p + anchor)
                .filter(|&p| !(*m == "im_ops::" && body[p..].starts_with("im_ops::require_active")))
                .collect::<Vec<_>>()
        })
        .min();
        if inv.mode_order {
            if let Some(m) = body[anchor..].find("require_mode(").map(|p| p + anchor) {
                if m < check_at {
                    v.push(format!(
                        "`{name}`: require_mode( раньше require_active_caller_on("
                    ));
                    continue;
                }
                if let Some(o) = first_other {
                    if o < m {
                        v.push(format!(
                            "`{name}`: проверка режима позже первого обращения к данным"
                        ));
                        continue;
                    }
                }
            }
        }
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
    if checked != expected_checked {
        v.push(format!(
            "проверяющих функций {checked}, ожидалось {expected_checked}"
        ));
    }
    if v.is_empty() {
        Ok(())
    } else {
        Err(v.join("; "))
    }
}

#[test]
fn moderation_service_caller_inventory_is_exact() {
    let src = read_file(SERVICE_MOD);
    assert_eq!(CALLER_FNS_MOD.len() + EXEMPT_MOD.len(), TOTAL_MOD);
    check_inv(&src, &INV_MOD).unwrap_or_else(|e| panic!("{e}"));
}

#[test]
fn request_chat_service_caller_inventory_is_exact() {
    check_inv(&read_file(SERVICE_REQ), &INV_REQ).unwrap_or_else(|e| panic!("{e}"));
}

/// Проверка убрана или стоит после проверки доступа: гейт краснеет в каждой функции.
#[test]
fn mutant_request_chat_without_or_after_check_is_red() {
    let src = read_file(SERVICE_REQ);
    for name in INV_REQ.callers {
        let header = format!("    pub async fn {name}(");
        let call = if matches!(*name, "events_read" | "mute") {
            CALL_WRITER
        } else {
            CALL_READER
        };
        let gone = mutate_in_fn(&src, &header, call, "");
        let e = check_inv(&gone, &INV_REQ).expect_err("гейт обязан краснеть");
        assert!(e.contains(&format!("`{name}`: нет вызова")), "{e}");

        let late = mutate_in_fn(
            &src,
            &header,
            call,
            &format!("                require_viewer_on(&conn, 1, user_id)?;\n{call}"),
        );
        let e = check_inv(&late, &INV_REQ).expect_err("гейт обязан краснеть");
        assert!(
            e.contains(&format!("`{name}`: проверка стоит позже")),
            "{e}"
        );
    }
}

/// Синтетический исходник модерации для мутационных доказательств порядка и инвентаря.
const MOD_FIXTURE_OK: &str =
    "pub async fn probe_one(&self, caller: &Identity) -> Result<(), AppError> {
    self.writer.execute(move |conn| {
        let tx = conn.transaction()?;
        im_ops::require_active_caller_on(&tx, user_id)?;
        require_mode(&tx, now)?;
        repo.touch(&tx)?;
        Ok(())
    }).await
}
";

const INV_PROBE: Inv = Inv {
    callers: &["probe_one"],
    total: 1,
    checked: 1,
    exempt: &[],
    mode_order: true,
};

#[test]
fn moderation_fixture_baseline_is_green() {
    check_inv(MOD_FIXTURE_OK, &INV_PROBE).expect("эталон обязан быть зелёным");
}

#[test]
fn mutant_moderation_remove_active_caller_is_red() {
    let m = replace_once(
        MOD_FIXTURE_OK,
        "        im_ops::require_active_caller_on(&tx, user_id)?;\n",
        "",
    );
    let e = check_inv(&m, &INV_PROBE).expect_err("гейт обязан краснеть");
    assert!(e.contains("`probe_one`"), "{e}");
}

#[test]
fn mutant_moderation_swap_mode_and_caller_is_red() {
    let m = replace_once(
        MOD_FIXTURE_OK,
        "        im_ops::require_active_caller_on(&tx, user_id)?;\n        require_mode(&tx, now)?;\n",
        "        require_mode(&tx, now)?;\n        im_ops::require_active_caller_on(&tx, user_id)?;\n",
    );
    let e = check_inv(&m, &INV_PROBE).expect_err("гейт обязан краснеть");
    assert!(e.contains("раньше"), "{e}");
}

#[test]
fn mutant_moderation_mode_after_repo_is_red() {
    let m = replace_once(
        MOD_FIXTURE_OK,
        "        require_mode(&tx, now)?;\n        repo.touch(&tx)?;\n",
        "        repo.touch(&tx)?;\n        require_mode(&tx, now)?;\n",
    );
    let e = check_inv(&m, &INV_PROBE).expect_err("гейт обязан краснеть");
    assert!(e.contains("режима"), "{e}");
}

#[test]
fn mutant_moderation_new_caller_fn_without_check_is_red() {
    let m = format!(
        "{MOD_FIXTURE_OK}pub async fn probe_two(&self, caller: &Identity) -> Result<(), AppError> {{\n    let _ = caller;\n    Ok(())\n}}\n"
    );
    let e = check_inv(&m, &INV_PROBE).expect_err("гейт обязан краснеть");
    assert!(e.contains("`probe_two`"), "{e}");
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

/// Фаза 55: вычислитель доступа читает беседу и заявку - не раньше проверки вызывающего.
#[test]
fn mutant_access_before_active_check_in_send_request_is_red() {
    let m = mutate_in_fn(
        &read_service(),
        "pub async fn send_request(",
        CALL_WRITER,
        &format!(
            "                let _ = im_access::access_on(&conn, conversation_id, user_id)?;\n{CALL_WRITER}"
        ),
    );
    let e = check(&m).expect_err("гейт обязан краснеть");
    assert!(e.contains("`send_request`") && e.contains("позже"), "{e}");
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
