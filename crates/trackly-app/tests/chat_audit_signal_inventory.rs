//! Inventory gate "every audit_log entry of a request has a WS signal"
//! (Phase 41.5 Plan 08, D-24), built from the repository outward.
//!
//! The feed, the unread counters and the "История" of a request follow its
//! audit entries; an entry written without any WS signal leaves them stale at
//! other clients. The gate scans every source under `src/`, finds each
//! function that writes a request entry (`entity_type: "request"` or a raw
//! `INSERT INTO audit_log` with `'request'`) and demands one of:
//! * the function itself sends `RequestStatusChanged` / `AttachmentsChanged` /
//!   `NewRequest` or calls `finish_transition(`;
//! * rows in `DELEGATED` (the signal lives in the named callers that call it; every
//!   row must hold);
//! * a row in `EXEMPT` with a reason of at least 40 characters.
//!
//! The repository crate has no WS sender, so a writer there (Phase 56: a file
//! sent in the request chat) is followed through its callers up to the
//! services. The services found must be exactly those of `INFRA`, and each
//! must signal. That the signal comes after the writer await is held by
//! `im_changed_gate`.
//!
//! A new function with such an audit entry and no row turns the gate red; a
//! count floor guards against a green-by-emptiness scan.

use std::path::{Path, PathBuf};

const SIGNALS: &[&str] = &[
    "WsEvent::RequestStatusChanged",
    "WsEvent::AttachmentsChanged",
    "WsEvent::NewRequest",
    // файл сообщения заявки: `ImPublisher` шлёт `AttachmentsChanged` (Phase 56)
    "publisher.attachments_changed(",
    "finish_transition(",
    "send_request_removed(",
    // единственный отправитель `AttachmentsChanged` в attachment_service.rs;
    // порядок относительно писателя держит `attachments_changed_gate`
    "self.notify_changed(",
];

/// (file name, fn, carrier fn in the same file). The carrier must itself
/// signal and must call the fn.
const DELEGATED: &[(&str, &str, &str)] = &[
    ("repair_service.rs", "try_create", "create"),
    // Файл сообщения заявки (Phase 56, D-19).
    ("attachment_service.rs", "insert_message_audit", "delete"),
    ("attachment_service.rs", "insert_message_audit", "restore"),
    ("attachment_service.rs", "insert_message_audit", "purge"),
];

/// (file name, fn, reason).
const EXEMPT: &[(&str, &str, &str)] = &[];

/// (writer fn in `trackly-infra`, services that reach it).
const INFRA: &[(&str, &[&str])] = &[
    // «Приложен файл» в «Истории» заявки: отправка и правка сообщения с файлом.
    (
        "message_file_added_on",
        &["im_service.rs::edit", "im_service.rs::send_request"],
    ),
    // «Удалён файл»: его убрали правкой сообщения (quick 261230-e56).
    ("message_file_removed_on", &["im_service.rs::edit"]),
];

/// Prefix of a `trackly-infra` file name in the source list.
const INFRA_DIR: &str = "infra/";

const MIN_FUNCTIONS: usize = 10;

/// Drops `//` comments (line and doc), collapses whitespace and glues a
/// leading `.` to the previous token so formatting does not matter.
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
    let collapsed = no_comments.split_whitespace().collect::<Vec<_>>().join(" ");
    collapsed.replace(" .", ".")
}

/// `(name, start, end)` of every `fn` (end = next fn header or EOF).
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
    let mut out = Vec::new();
    for (k, (name, start)) in heads.iter().enumerate() {
        let end = heads.get(k + 1).map(|h| h.1).unwrap_or(s.len());
        out.push((name.clone(), *start, end));
    }
    out
}

fn all_positions(hay: &str, needle: &str) -> Vec<usize> {
    hay.match_indices(needle).map(|(i, _)| i).collect()
}

fn enclosing(f: &[(String, usize, usize)], pos: usize) -> Option<&str> {
    f.iter()
        .find(|(_, s, e)| pos >= *s && pos < *e)
        .map(|(n, _, _)| n.as_str())
}

/// Replaces `anchor` exactly once inside the function `fn_header` (a raw
/// source slice from that header to the next `\n    ///` / `\n    pub`).
fn mutate_in_fn(src: &str, fn_header: &str, anchor: &str, with: &str) -> String {
    assert_eq!(
        src.matches(fn_header).count(),
        1,
        "fn header must be unique: {fn_header}"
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
        "mutation anchor must occur exactly once in `{fn_header}`: {anchor}"
    );
    format!(
        "{}{}{}",
        &src[..start],
        body.replacen(anchor, with, 1),
        &src[end..]
    )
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

fn sources() -> Vec<(String, String)> {
    let mut out = Vec::new();
    for (dir, prefix) in [("src", ""), ("../trackly-infra/src", INFRA_DIR)] {
        let mut paths = Vec::new();
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(dir);
        walk(&root, &mut paths);
        paths.sort();
        out.extend(paths.into_iter().map(|p| {
            // Имя от `src` без `services/`: одноимённые `http/auth.rs` и `auth.rs` различимы.
            let rel = p.strip_prefix(&root).unwrap().to_string_lossy();
            let rel = rel.replace('\\', "/");
            let name = rel.trim_start_matches("services/");
            let text = std::fs::read_to_string(&p).unwrap();
            (format!("{prefix}{name}"), text)
        }));
    }
    out
}

/// Normalized source without its test modules.
fn production(text: &str) -> String {
    let cut = text.find("#[cfg(test)]\nmod ").unwrap_or(text.len());
    normalize(&text[..cut])
}

/// Positions of raw `INSERT INTO audit_log` statements of a request.
fn raw_writes(s: &str) -> Vec<usize> {
    let mut at = all_positions(s, "INSERT INTO audit_log");
    at.retain(|p| {
        let sql = &s[*p..];
        sql[..sql.find('"').unwrap_or(sql.len())].contains("'request'")
    });
    at
}

/// Services that reach the infra fn `name`, following calls inside the infra crate.
fn services_calling(files: &[(String, String)], name: &str) -> Vec<(String, String)> {
    let mut queue = vec![name.to_string()];
    let mut seen = queue.clone();
    let mut out: Vec<(String, String)> = Vec::new();
    while let Some(target) = queue.pop() {
        for (file, text) in files {
            let s = production(text);
            let f = fns(&s);
            for p in all_positions(&s, &format!("{target}(")) {
                let before = &s[..p];
                let part = before.ends_with(|c: char| c.is_alphanumeric() || c == '_');
                if part || before.ends_with("fn ") {
                    continue;
                }
                let owner = enclosing(&f, p).unwrap_or("<top level>").to_string();
                if !file.starts_with(INFRA_DIR) {
                    if !out.contains(&(file.clone(), owner.clone())) {
                        out.push((file.clone(), owner));
                    }
                } else if !seen.contains(&owner) {
                    seen.push(owner.clone());
                    queue.push(owner);
                }
            }
        }
    }
    out.sort();
    out
}

/// Writers of the infra crate: their services are listed and signal.
fn check_infra(files: &[(String, String)], writers: &[String]) -> Vec<String> {
    let mut v = Vec::new();
    for name in writers {
        let found = services_calling(files, name);
        let names: Vec<String> = found.iter().map(|(f, n)| format!("{f}::{n}")).collect();
        let listed = INFRA.iter().find(|(n, _)| n == name).map(|(_, s)| *s);
        if listed.is_none_or(|l| l != names) {
            v.push(format!("infra {name}: listed {listed:?}, found {names:?}"));
        }
        for (file, owner) in found {
            let text = &files.iter().find(|(n, _)| *n == file).unwrap().1;
            let s = production(text);
            let silent = !fns(&s)
                .iter()
                .any(|(n, a, b)| *n == owner && signals(&s[*a..*b]));
            if silent {
                v.push(format!("infra {name}: `{file}::{owner}` does not signal"));
            }
        }
    }
    for (name, _) in INFRA {
        if !writers.iter().any(|w| w == name) {
            v.push(format!("stale INFRA row {name}"));
        }
    }
    v
}

fn signals(body: &str) -> bool {
    SIGNALS.iter().any(|s| body.contains(s))
}

/// Returns violations and the number of distinct `(file, fn)` audit writers.
fn check(files: &[(String, String)]) -> (Vec<String>, usize) {
    let mut v = Vec::new();
    let mut found: Vec<(String, String)> = Vec::new();
    let mut infra: Vec<String> = Vec::new();
    for (file, text) in files {
        let s = production(text);
        let f = fns(&s);
        let mut at = all_positions(&s, "entity_type: \"request\"");
        at.extend(raw_writes(&s));
        for p in at {
            let owner = enclosing(&f, p).unwrap_or("<top level>").to_string();
            if file.starts_with(INFRA_DIR) {
                if !infra.contains(&owner) {
                    infra.push(owner);
                }
            } else if !found.contains(&(file.clone(), owner.clone())) {
                found.push((file.clone(), owner));
            }
        }
    }
    v.extend(check_infra(files, &infra));
    for (file, name) in &found {
        let text = &files.iter().find(|(n, _)| n == file).unwrap().1;
        let s = normalize(text);
        let f = fns(&s);
        let body_of = |n: &str| {
            f.iter()
                .find(|(x, _, _)| x == n)
                .map(|(_, a, b)| s[*a..*b].to_string())
        };
        let body = body_of(name).unwrap_or_default();
        if signals(&body) {
            continue;
        }
        let carriers: Vec<&str> = DELEGATED
            .iter()
            .filter(|(fl, n, _)| fl == file && n == name)
            .map(|(_, _, carrier)| *carrier)
            .collect();
        if !carriers.is_empty() {
            for carrier in carriers {
                match body_of(carrier) {
                    Some(cb) if signals(&cb) && cb.contains(&format!("{name}(")) => {}
                    _ => v.push(format!(
                        "{file}::{name}: carrier `{carrier}` does not signal or does not call it"
                    )),
                }
            }
            // Вызов из функции без строки тоже виден: иначе новый писатель молчал бы.
            for p in all_positions(&s, &format!("{name}(")) {
                let owner = enclosing(&f, p).unwrap_or("<top level>");
                let listed = DELEGATED
                    .iter()
                    .any(|(fl, n, c)| fl == file && n == name && *c == owner);
                if owner != name && !listed {
                    v.push(format!("{file}::{name}: called from unlisted `{owner}`"));
                }
            }
            continue;
        }
        if let Some((_, _, why)) = EXEMPT.iter().find(|(fl, n, _)| fl == file && n == name) {
            if why.chars().count() < 40 {
                v.push(format!("{file}::{name}: exemption reason too short"));
            }
            continue;
        }
        v.push(format!(
            "{file}::{name}: audit entry for a request without a WS signal"
        ));
    }
    for (file, name, _) in EXEMPT {
        if !found.iter().any(|(f, n)| f == file && n == name) {
            v.push(format!("stale EXEMPT row {file}::{name}"));
        }
    }
    for (file, name, _) in DELEGATED {
        if !found.iter().any(|(f, n)| f == file && n == name) {
            v.push(format!("stale DELEGATED row {file}::{name}"));
        }
    }
    if found.len() < MIN_FUNCTIONS {
        v.push(format!(
            "only {} audit-writing functions found, floor is {MIN_FUNCTIONS}",
            found.len()
        ));
    }
    let n = found.len();
    (v, n)
}

fn replace_in_file(
    files: &[(String, String)],
    file: &str,
    f: impl Fn(&str) -> String,
) -> Vec<(String, String)> {
    files
        .iter()
        .map(|(n, t)| (n.clone(), if n == file { f(t) } else { t.clone() }))
        .collect()
}

#[test]
fn every_request_audit_entry_has_a_ws_signal() {
    let (v, n) = check(&sources());
    assert!(v.is_empty(), "{v:#?}");
    assert!(n >= MIN_FUNCTIONS);
}

#[test]
fn mutation_removed_signal_turns_the_inventory_red() {
    let files = sources();
    let m = replace_in_file(&files, "repair_service.rs", |t| {
        mutate_in_fn(
            t,
            "pub async fn complete(",
            "self.finish_transition(request_id, true, caller).await",
            "self.get_state(request_id, caller).await.map(|_| unreachable!())",
        )
    });
    let (v, _) = check(&m);
    assert!(v.iter().any(|x| x.contains("::complete")), "{v:#?}");
}

#[test]
fn mutation_new_audit_writer_without_a_row_turns_the_inventory_red() {
    let files = sources();
    let m = replace_in_file(&files, "request_service.rs", |t| {
        format!("{t}\nfn rogue_writer() {{ let _ = AuditEntry {{ entity_type: \"request\", entity_id: 1 }}; }}\n")
    });
    let (v, _) = check(&m);
    assert!(v.iter().any(|x| x.contains("::rogue_writer")), "{v:#?}");
}

/// Каждый из трёх писателей файла сообщения обязан сигналить сам, а новый - иметь строку.
#[test]
fn mutation_message_file_writer_without_a_signal_is_red() {
    let files = sources();
    for name in ["delete", "restore", "purge"] {
        let m = replace_in_file(&files, "attachment_service.rs", |t| {
            let anchor = if name == "purge" {
                "self.notify_changed(changed.parent)"
            } else {
                "self.notify_changed(c.parent)"
            };
            mutate_in_fn(t, &format!("pub async fn {name}("), anchor, "self.gone()")
        });
        let (v, _) = check(&m);
        let want = format!("insert_message_audit: carrier `{name}`");
        assert!(v.iter().any(|x| x.contains(&want)), "{name}: {v:#?}");
    }
    let m = replace_in_file(&files, "attachment_service.rs", |t| {
        format!("{t}\nfn rogue_writer() {{ insert_message_audit(); }}\n")
    });
    let (v, _) = check(&m);
    assert!(
        v.iter().any(|x| x.contains("unlisted `rogue_writer`")),
        "{v:#?}"
    );
}

#[test]
fn mutation_broken_delegation_turns_the_inventory_red() {
    let files = sources();
    let m = replace_in_file(&files, "repair_service.rs", |t| {
        mutate_in_fn(t, "pub async fn create(", "try_create(", "try_make(")
    });
    let (v, _) = check(&m);
    assert!(v.iter().any(|x| x.contains("try_create")), "{v:#?}");
}

/// Запись «Приложен файл» идёт из репозитория: отправка и правка обязаны сигналить.
#[test]
fn mutation_file_history_without_a_signal_is_red() {
    let files = sources();
    for (name, call) in [
        (
            "send_request",
            "self.publisher.attachments_changed(effect.request.as_ref())",
        ),
        ("edit", "self.publisher.attachments_changed(Some(request))"),
    ] {
        let m = replace_in_file(&files, "im_service.rs", |t| {
            mutate_in_fn(t, &format!("pub async fn {name}("), call, "self.gone()")
        });
        let (v, _) = check(&m);
        let want = format!("`im_service.rs::{name}` does not signal");
        assert!(v.iter().any(|x| x.contains(&want)), "{name}: {v:#?}");
    }
}

/// Новый путь к записи, новый писатель в репозитории и пропажа самой записи видны.
#[test]
fn mutation_infra_writer_inventory_is_red() {
    let files = sources();
    let ops = "infra/repos/im_ops.rs";
    let call = "SqliteAuditLogRepository.message_file_added_on(";
    let raw = "INSERT INTO audit_log (entity_type) VALUES ('request')";
    type Edit = Box<dyn Fn(&str) -> String>;
    let cases: [(&str, Edit, &str); 4] = [
        (
            "request_service.rs",
            Box::new(|t| format!("fn rogue() {{ im_ops::claim_draft_attachment_on(); }}\n{t}")),
            "`request_service.rs::rogue` does not signal",
        ),
        (
            ops,
            Box::new(move |t| format!("fn rogue_sql() {{ c.execute(\"{raw}\"); }}\n{t}")),
            "infra rogue_sql: listed None",
        ),
        (
            "request_service.rs",
            Box::new(move |t| format!("fn rogue_sql() {{ c.execute(\"{raw}\"); }}\n{t}")),
            "request_service.rs::rogue_sql: audit entry",
        ),
        (
            ops,
            Box::new(move |t| {
                assert_eq!(t.matches(call).count(), 1);
                t.replace(call, "SqliteAuditLogRepository.nothing(")
            }),
            "found []",
        ),
    ];
    for (file, edit, want) in cases {
        let (v, _) = check(&replace_in_file(&files, file, edit));
        assert!(v.iter().any(|x| x.contains(want)), "{want}: {v:#?}");
    }
}
