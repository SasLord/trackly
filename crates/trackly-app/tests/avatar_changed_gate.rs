//! Гейт порядка `AvatarService` (55.3-06, D-16, D-18). Проверка позиционная:
//! счёт вызовов порядка не видит.
//!
//! * инвентарь: `writer.execute(` есть ровно в функциях [`OWNERS`] и [`SILENT`];
//! * новые файлы пишутся ДО транзакции, и запись дождались;
//! * стирание и событие стоят ПОСЛЕ `writer.execute(..).await`;
//! * запись, стирание и отправка есть только в своих функциях, а
//!   `WsEvent::AvatarChanged` вне сервиса не создаётся.

use std::path::{Path, PathBuf};

mod entities_support;

use entities_support::scan::{parse_fns, prepare, writer_call_ranges, FnInfo, Prepared};

const SERVICE: &str = "src/services/avatar_service.rs";

/// Владелец `writer.execute(` и пишет ли он новые файлы.
const OWNERS: &[(&str, bool)] = &[("store_photo", true), ("delete", false)];

/// Писатели, которые фото не меняют: ни файлов, ни события.
const SILENT: &[(&str, &str)] = &[(
    "notice_take",
    "снимает непоказанное уведомление владельца: фото и rev прежние, рассылать нечего",
)];

const WRITE: &str = "store.write(";
const ERASE: &str = "erase_files(";
const NOTIFY: &str = "notify_changed(";

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn service() -> String {
    std::fs::read_to_string(root().join(SERVICE)).expect("avatar_service.rs")
}

fn positions(p: &Prepared, f: &FnInfo, needle: &str) -> Vec<usize> {
    p.skeleton[f.body.0..=f.body.1]
        .match_indices(needle)
        .map(|(i, _)| f.body.0 + i)
        .collect()
}

fn check(src: &str) -> Vec<String> {
    let p = prepare(src);
    let fns = parse_fns(&p);
    let mut v = Vec::new();

    for f in &fns {
        let owner = OWNERS.iter().find(|(n, _)| *n == f.name);
        let writes = positions(&p, f, WRITE);
        let ranges = writer_call_ranges(&p, f);
        if SILENT.iter().any(|(n, _)| *n == f.name) {
            if ranges.len() != 1 {
                v.push(format!("`{}`: ожидался один writer.execute", f.name));
            }
            for needle in [WRITE, ERASE, NOTIFY] {
                if !positions(&p, f, needle).is_empty() {
                    v.push(format!("`{}`: лишний {needle}", f.name));
                }
            }
            continue;
        }
        let Some((name, stores)) = owner else {
            if !ranges.is_empty() {
                v.push(format!("инвентарь: writer.execute в `{}`", f.name));
            }
            if !writes.is_empty() {
                v.push(format!("запись файлов в `{}`", f.name));
            }
            continue;
        };
        let [(open, close)] = ranges[..] else {
            v.push(format!("`{name}`: ожидался один writer.execute"));
            continue;
        };
        let tail: String = p.skeleton[close + 1..]
            .chars()
            .filter(|c| !c.is_whitespace())
            .take(6)
            .collect();
        if tail != ".await" {
            v.push(format!("`{name}`: writer.execute не дождались сразу"));
        }
        for needle in [ERASE, NOTIFY] {
            let calls = positions(&p, f, needle);
            if calls.is_empty() {
                v.push(format!("`{name}`: нет {needle}"));
            }
            if calls.iter().any(|c| *c < close) {
                v.push(format!("`{name}`: {needle} до конца транзакции"));
            }
        }
        if writes.is_empty() == *stores {
            v.push(format!("`{name}`: запись файлов не там, где ожидалась"));
        }
        for w in writes {
            if w > open {
                v.push(format!("`{name}`: файлы пишутся не до транзакции"));
            } else if !p.skeleton[w..open].contains(".await") {
                v.push(format!("`{name}`: запись файлов не дождались"));
            }
        }
    }
    let owners = OWNERS.iter().map(|(n, _)| n);
    for name in owners.chain(SILENT.iter().map(|(n, _)| n)) {
        if !fns.iter().any(|f| f.name == *name) {
            v.push(format!("инвентарь: нет функции `{name}`"));
        }
    }
    for (needle, only_in) in [
        (".send(", "notify_changed"),
        ("store.remove(", "erase_files"),
    ] {
        let total = p.skeleton.matches(needle).count();
        let inside: usize = fns
            .iter()
            .filter(|f| f.name == only_in)
            .map(|f| positions(&p, f, needle).len())
            .sum();
        if (total, inside) != (1, 1) {
            v.push(format!("{needle} должен быть один и только в `{only_in}`"));
        }
    }
    v
}

/// Заменяет единственное вхождение `anchor`.
fn mutate(src: &str, anchor: &str, with: &str) -> String {
    assert_eq!(
        src.matches(anchor).count(),
        1,
        "якорь не уникален: {anchor}"
    );
    src.replacen(anchor, with, 1)
}

fn assert_red(src: &str, part: &str) {
    let v = check(src);
    assert!(v.iter().any(|m| m.contains(part)), "нет «{part}»: {v:#?}");
}

#[test]
fn files_transaction_erase_event_order_holds() {
    let v = check(&service());
    assert!(v.is_empty(), "{v:#?}");
}

#[test]
fn avatar_changed_is_created_only_by_the_service() {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        for e in std::fs::read_dir(dir).unwrap() {
            let path = e.unwrap().path();
            if path.is_dir() {
                walk(&path, out);
            } else if path.extension().is_some_and(|x| x == "rs") {
                out.push(path);
            }
        }
    }
    let mut files = Vec::new();
    walk(&root().join("src"), &mut files);
    let users: Vec<_> = files
        .into_iter()
        .filter(|f| {
            // В dto/printer.rs вариант разбирает is_visible_to.
            !f.ends_with("dto/printer.rs")
                && prepare(&std::fs::read_to_string(f).unwrap())
                    .skeleton
                    .contains("WsEvent::AvatarChanged")
        })
        .collect();
    assert_eq!(users, [root().join(SERVICE)]);
}

const COMMITTED: &str = "Ok(Ok((target, rev, previous)))";
const BEFORE_TX: &str = "let new_key = key.clone();\n            let outcome = svc";
const EVENT: &str = "svc.notify_changed(target, rev, Some(key.clone()));";

#[test]
fn mutation_event_inside_the_writer_closure_is_red() {
    let m = mutate(
        &service(),
        COMMITTED,
        &format!("svc.notify_changed(target, rev, None);\n{COMMITTED}"),
    );
    assert_red(&m, "`store_photo`: notify_changed( до конца транзакции");
}

#[test]
fn mutation_erase_before_the_transaction_is_red() {
    let m = mutate(
        &service(),
        BEFORE_TX,
        &format!("svc.erase_files(old).await;\n{BEFORE_TX}"),
    );
    assert_red(&m, "`store_photo`: erase_files( до конца транзакции");
}

#[test]
fn mutation_files_written_after_the_transaction_is_red() {
    let m = mutate(
        &service(),
        EVENT,
        &format!("store.write(&key, &a, &b, &c);\n{EVENT}"),
    );
    assert_red(&m, "файлы пишутся не до транзакции");
}

#[test]
fn mutation_dropped_event_is_red() {
    let m = mutate(&service(), EVENT, "");
    assert_red(&m, "`store_photo`: нет notify_changed(");
}

#[test]
fn mutation_event_from_notice_take_is_red() {
    let anchor = "Ok(AvatarNoticeDto { kind })";
    let m = mutate(
        &service(),
        anchor,
        &format!("self.notify_changed(user_id, 0, None);\n{anchor}"),
    );
    assert_red(&m, "`notice_take`: лишний notify_changed(");
}

#[test]
fn mutation_unlisted_writer_is_red() {
    let anchor = "let repo = self.repo.clone();\n        let (rows, allowed)";
    let m = mutate(
        &service(),
        anchor,
        &format!("self.writer.execute(|_c| Ok(())).await?;\n{anchor}"),
    );
    assert_red(&m, "writer.execute в `snapshot`");
}
