//! Inventory gate "every mutation that changes access to requests has a WS
//! signal" (Phase 55 Plan 11, D-01/D-02/D-03), built from the sources outward.
//!
//! Access to a request depends on `users.role` / `is_active` /
//! `deleted_at_utc`, on `request_participants` and on
//! `requests.deleted_at_utc`. A client cannot close a card it was never told
//! about. The gate scans `src/services`, `src/http`, `src/tauri_cmds`
//! (comments and `#[cfg(test)]` modules removed), finds every function that
//! writes one of these and demands the matching signal:
//! * users — a call of `send_access_changed(`;
//! * request soft delete — a call of `send_request_removed(`;
//! * participants — `WsEvent::RequestStatusChanged`;
//!
//! or a `DELEGATED` row (the signal lives in a named caller), or an `EXEMPT`
//! row with a reason. A stale row is an error, and so is a signal sent inside
//! the parentheses of `writer.execute` (it would survive a rollback).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

const SCANNED: &[&str] = &["services", "http", "tauri_cmds"];

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Kind {
    Users,
    RequestDelete,
    Participants,
}

impl Kind {
    fn signal(self) -> &'static str {
        match self {
            Kind::Users => "send_access_changed(",
            Kind::RequestDelete => "send_request_removed(",
            Kind::Participants => "WsEvent::RequestStatusChanged",
        }
    }
}

/// (file name, fn, carrier fn in the same file). The carrier must itself
/// signal and must call the fn.
const DELEGATED: &[(&str, &str, &str)] = &[("repair_service.rs", "try_create", "create")];

/// (file name, fn, reason).
const EXEMPT: &[(&str, &str, &str)] = &[
    (
        "auth.rs",
        "insert_user_in_tx",
        "revives a soft-deleted login: the sessions of the deleted user are already dead (session_epoch), the user signs in again",
    ),
    (
        "auth.rs",
        "ensure_system_admin",
        "application start: touches only the desktop system record, no client is connected yet",
    ),
];

/// Every mutation known today; the scan must find at least these.
const KNOWN: &[(&str, &str)] = &[
    ("auth.rs", "update_user"),
    ("auth.rs", "delete_user"),
    ("auth.rs", "force_admin_activate_pending"),
    ("auth.rs", "force_admin_revive_blocked"),
    ("auth.rs", "force_admin_escalate_active"),
    ("auth.rs", "ensure_system_admin"),
    ("auth.rs", "insert_user_in_tx"),
    ("request_service.rs", "delete"),
    ("request_service.rs", "approve_ad_register"),
    ("request_service.rs", "reject_ad_register"),
    ("repair_service.rs", "try_create"),
    ("repair_service.rs", "merge_into_open"),
];

/// Two views of a source with identical byte positions: `code` has comments
/// blanked; `mask` additionally blanks string and char literals, so brackets
/// can be matched on it.
fn lex(src: &str) -> (String, String) {
    let b = src.as_bytes();
    let mut code = b.to_vec();
    let mut mask = b.to_vec();
    let blank = |v: &mut Vec<u8>, from: usize, to: usize| {
        for c in &mut v[from..to] {
            if *c != b'\n' {
                *c = b' ';
            }
        }
    };
    let ident = |c: u8| c.is_ascii_alphanumeric() || c == b'_';
    let mut i = 0;
    while i < b.len() {
        let rest = &b[i..];
        if rest.starts_with(b"//") {
            let end = i + rest.iter().position(|&c| c == b'\n').unwrap_or(rest.len());
            blank(&mut code, i, end);
            blank(&mut mask, i, end);
            i = end;
        } else if rest.starts_with(b"/*") {
            let end = i + src[i + 2..].find("*/").map_or(rest.len(), |p| p + 4);
            blank(&mut code, i, end);
            blank(&mut mask, i, end);
            i = end;
        } else if b[i] == b'r'
            && (i == 0 || !ident(b[i - 1]) || b[i - 1] == b'b')
            && rest[1..].iter().find(|&&c| c != b'#') == Some(&b'"')
        {
            let hashes = rest[1..].iter().take_while(|&&c| c == b'#').count();
            let close = format!("\"{}", "#".repeat(hashes));
            let body = i + 2 + hashes;
            let end = src[body..]
                .find(&close)
                .map_or(b.len(), |p| body + p + close.len());
            blank(&mut mask, i, end);
            i = end;
        } else if b[i] == b'"' {
            let mut j = i + 1;
            while j < b.len() && b[j] != b'"' {
                j += if b[j] == b'\\' { 2 } else { 1 };
            }
            let end = (j + 1).min(b.len());
            blank(&mut mask, i, end);
            i = end;
        } else if b[i] == b'\'' {
            // Char literal or lifetime.
            let end = if rest.get(1) == Some(&b'\\') {
                src.get(i + 3..)
                    .and_then(|s| s.find('\''))
                    .map(|p| i + 4 + p)
            } else {
                src[i + 1..].chars().next().and_then(|c| {
                    let close = i + 1 + c.len_utf8();
                    (b.get(close) == Some(&b'\'')).then_some(close + 1)
                })
            };
            match end {
                Some(end) => {
                    blank(&mut mask, i, end);
                    i = end;
                }
                None => i += 1,
            }
        } else {
            i += 1;
        }
    }
    (
        String::from_utf8(code).expect("code is utf-8"),
        String::from_utf8(mask).expect("mask is utf-8"),
    )
}

/// Index just past the bracket closing the one at `open`.
fn close_of(mask: &str, open: usize) -> usize {
    let mut depth = 0usize;
    for (i, c) in mask.bytes().enumerate().skip(open) {
        match c {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => {
                depth -= 1;
                if depth == 0 {
                    return i + 1;
                }
            }
            _ => {}
        }
    }
    mask.len()
}

/// Blanks every `#[cfg(test)] mod … { … }`.
fn drop_test_modules(code: &mut String, mask: &mut String) {
    while let Some(at) = mask.find("#[cfg(test)]") {
        let after = at + "#[cfg(test)]".len();
        let is_mod = mask[after..].trim_start().starts_with("mod ")
            || mask[after..].trim_start().starts_with("pub(crate) mod ");
        let end = match mask[after..].find(['{', ';']) {
            Some(p) if is_mod && mask.as_bytes()[after + p] == b'{' => close_of(mask, after + p),
            _ => after,
        };
        for s in [&mut *code, &mut *mask] {
            let spaces = " ".repeat(end - at);
            s.replace_range(at..end, &spaces);
        }
    }
}

struct Func {
    name: String,
    start: usize,
    end: usize,
}

/// Every `fn` with a body, delimited by its own braces.
fn fns(mask: &str) -> Vec<Func> {
    let mut out = Vec::new();
    for (at, _) in mask.match_indices("fn ") {
        let prev = at.checked_sub(1).map(|p| mask.as_bytes()[p]);
        if prev.is_some_and(|c| c.is_ascii_alphanumeric() || c == b'_') {
            continue;
        }
        let name: String = mask[at + 3..]
            .chars()
            .take_while(|c| c.is_alphanumeric() || *c == '_')
            .collect();
        if name.is_empty() {
            continue;
        }
        let mut depth = 0i32;
        for (i, c) in mask.bytes().enumerate().skip(at) {
            match c {
                b'(' | b'[' => depth += 1,
                b')' | b']' => depth -= 1,
                b';' if depth == 0 => break,
                b'{' if depth == 0 => {
                    out.push(Func {
                        name,
                        start: at,
                        end: close_of(mask, i),
                    });
                    break;
                }
                _ => {}
            }
        }
    }
    out
}

/// Joins `\`-continued literal lines, collapses whitespace and glues a leading
/// `.` to the previous token.
fn normalize(body: &str) -> String {
    let mut joined = String::new();
    let mut rest = body;
    while let Some(p) = rest.find("\\\n") {
        joined.push_str(&rest[..p]);
        rest = rest[p + 2..].trim_start();
    }
    joined.push_str(rest);
    joined
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace(" .", ".")
}

/// True when one of `columns` is assigned in the SET part of `update` — the
/// text up to the nearest `WHERE` or the end of the literal. Conditions after
/// `WHERE` do not count.
fn assigns(body: &str, update: &str, columns: &[&str]) -> bool {
    body.match_indices(update).any(|(at, _)| {
        let rest = &body[at + update.len()..];
        let end = [rest.find("WHERE"), rest.find('"')]
            .into_iter()
            .flatten()
            .min()
            .unwrap_or(rest.len());
        let set = &rest[..end];
        columns.iter().any(|col| {
            set.match_indices(col).any(|(i, _)| {
                let prev = set[..i].chars().next_back();
                !prev.is_some_and(|c| c.is_alphanumeric() || c == '_')
                    && set[i + col.len()..].trim_start().starts_with('=')
            })
        })
    })
}

fn kinds(body: &str) -> BTreeSet<Kind> {
    let mut out = BTreeSet::new();
    if assigns(
        body,
        "UPDATE users SET",
        &["role", "is_active", "deleted_at_utc"],
    ) {
        out.insert(Kind::Users);
    }
    if assigns(body, "UPDATE requests SET", &["deleted_at_utc"]) {
        out.insert(Kind::RequestDelete);
    }
    let calls_add = body
        .match_indices("add_participant_in_tx(")
        .any(|(i, _)| !body[..i].ends_with("fn "));
    if calls_add
        || body.contains("DELETE FROM request_participants")
        || body.contains("INTO request_participants")
    {
        out.insert(Kind::Participants);
    }
    out
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            walk(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

/// `(file name, text)` of every scanned source.
fn sources() -> Vec<(String, String)> {
    let src = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut paths = Vec::new();
    for dir in SCANNED {
        walk(&src.join(dir), &mut paths);
    }
    paths.sort();
    paths
        .into_iter()
        .map(|p| {
            let name = p.file_name().unwrap().to_string_lossy().to_string();
            let text = std::fs::read_to_string(&p).unwrap();
            (name, text)
        })
        .collect()
}

/// Returns violations and the distinct `(file, fn)` access mutations.
fn check(files: &[(String, String)]) -> (Vec<String>, BTreeSet<(String, String)>) {
    let mut v = Vec::new();
    let mut found = BTreeSet::new();
    for (file, text) in files {
        let (mut code, mut mask) = lex(text);
        drop_test_modules(&mut code, &mut mask);
        let all = fns(&mask);
        let body = |f: &Func| normalize(&code[f.start..f.end]);
        for f in &all {
            let own = body(f);
            let needed = kinds(&own);
            if needed.is_empty() {
                continue;
            }
            found.insert((file.clone(), f.name.clone()));
            let exempt = EXEMPT.iter().find(|(fl, n, _)| fl == file && *n == f.name);
            if let Some((_, _, why)) = exempt {
                if why.chars().count() < 40 {
                    v.push(format!("{file}::{}: exemption reason too short", f.name));
                }
                continue;
            }
            let carrier = DELEGATED
                .iter()
                .find(|(fl, n, _)| fl == file && *n == f.name)
                .map(|(_, _, c)| *c);
            for kind in needed {
                if own.contains(kind.signal()) {
                    continue;
                }
                let delegated = carrier.is_some_and(|c| {
                    all.iter().filter(|x| x.name == c).any(|x| {
                        let cb = body(x);
                        cb.contains(kind.signal()) && cb.contains(&format!("{}(", f.name))
                    })
                });
                if !delegated {
                    v.push(format!(
                        "{file}::{}: {kind:?} mutation without `{}`",
                        f.name,
                        kind.signal()
                    ));
                }
            }
        }
        // A send inside the writer closure would survive a rollback.
        for (at, _) in mask.match_indices("execute") {
            let before = mask[..at].trim_end();
            let Some(receiver) = before.strip_suffix('.') else {
                continue;
            };
            if !receiver.trim_end().ends_with("writer") {
                continue;
            }
            let Some(open) = mask[at..].find('(').map(|p| at + p) else {
                continue;
            };
            let inside = &code[open..close_of(&mask, open)];
            for kind in [Kind::Users, Kind::RequestDelete, Kind::Participants] {
                if inside.contains(kind.signal()) {
                    let owner = all
                        .iter()
                        .filter(|f| f.start <= at && at < f.end)
                        .map(|f| f.name.as_str())
                        .next_back()
                        .unwrap_or("<top level>");
                    v.push(format!(
                        "{file}::{owner}: `{}` inside writer.execute",
                        kind.signal()
                    ));
                }
            }
        }
    }
    let has = |file: &str, name: &str| found.contains(&(file.to_string(), name.to_string()));
    for (file, name, _) in EXEMPT {
        if !has(file, name) {
            v.push(format!("stale EXEMPT row {file}::{name}"));
        }
    }
    for (file, name, _) in DELEGATED {
        if !has(file, name) {
            v.push(format!("stale DELEGATED row {file}::{name}"));
        }
    }
    for (file, name) in KNOWN {
        if !has(file, name) {
            v.push(format!("known mutation not found: {file}::{name}"));
        }
    }
    (v, found)
}

fn replace_in_file(
    files: &[(String, String)],
    file: &str,
    f: impl Fn(&str) -> String,
) -> Vec<(String, String)> {
    assert!(files.iter().any(|(n, _)| n == file), "no file {file}");
    files
        .iter()
        .map(|(n, t)| (n.clone(), if n == file { f(t) } else { t.clone() }))
        .collect()
}

fn assert_flags(violations: &[String], file: &str, names: &[&str]) {
    for name in names {
        let prefix = format!("{file}::{name}:");
        assert!(
            violations.iter().any(|x| x.starts_with(&prefix)),
            "{prefix} not flagged: {violations:#?}"
        );
    }
}

#[test]
fn every_access_mutation_has_a_ws_signal() {
    let (v, found) = check(&sources());
    assert!(v.is_empty(), "{v:#?}");
    assert!(found.len() >= KNOWN.len(), "{found:#?}");
    // `deleted_at_utc IS NULL` in a condition is not an assignment.
    for name in [
        "sync_active_user_name_on",
        "change_password",
        "reset_password",
    ] {
        assert!(
            !found.contains(&("auth.rs".to_string(), name.to_string())),
            "{name} must not count as an access mutation"
        );
    }
}

#[test]
fn mutation_removed_access_changed_turns_the_inventory_red() {
    let m = replace_in_file(&sources(), "auth.rs", |t| {
        t.replace("send_access_changed", "send_nothing")
    });
    let (v, _) = check(&m);
    assert_flags(
        &v,
        "auth.rs",
        &[
            "update_user",
            "delete_user",
            "force_admin_activate_pending",
            "force_admin_revive_blocked",
            "force_admin_escalate_active",
        ],
    );
}

#[test]
fn mutation_removed_request_signals_turns_the_inventory_red() {
    let m = replace_in_file(&sources(), "request_service.rs", |t| {
        t.replace("send_request_removed", "send_nothing")
            .replace("send_access_changed", "send_nothing")
    });
    let (v, _) = check(&m);
    assert_flags(
        &v,
        "request_service.rs",
        &["delete", "approve_ad_register", "reject_ad_register"],
    );
}

#[test]
fn mutation_removed_participant_signal_turns_the_inventory_red() {
    let m = replace_in_file(&sources(), "repair_service.rs", |t| {
        t.replace("WsEvent::RequestStatusChanged", "WsEvent::Nothing")
    });
    let (v, _) = check(&m);
    assert_flags(&v, "repair_service.rs", &["try_create", "merge_into_open"]);
}

#[test]
fn mutation_new_access_writer_without_a_signal_turns_the_inventory_red() {
    let m = replace_in_file(&sources(), "auth.rs", |t| {
        format!("{t}\nfn rogue_writer(c: &Conn) {{ c.execute(\"UPDATE users SET \\\n role = 'x' WHERE id = 1\"); }}\n")
    });
    let (v, _) = check(&m);
    assert_flags(&v, "auth.rs", &["rogue_writer"]);
}

#[test]
fn mutation_send_inside_the_writer_closure_turns_the_inventory_red() {
    let m = replace_in_file(&sources(), "auth.rs", |t| {
        format!("{t}\nasync fn early_sender(&self) {{ self.writer\n.execute(move |conn| {{ send_access_changed(&tx, 1); Ok(()) }}).await; }}\n")
    });
    let (v, _) = check(&m);
    assert!(
        v.iter()
            .any(|x| x.contains("early_sender") && x.contains("inside writer.execute")),
        "{v:#?}"
    );
}

#[test]
fn condition_on_deleted_at_is_not_a_mutation() {
    let body = "fn f() { \"UPDATE users SET password_hash = ?1 WHERE id = ?2 AND deleted_at_utc IS NULL\" }";
    assert!(kinds(body).is_empty());
}
