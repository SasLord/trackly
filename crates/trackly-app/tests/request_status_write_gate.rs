//! Гейт жизни беседы заявки (Фаза 56-14, D-17, D-20).
//!
//! Закрытие и удаление заявки стирают черновики её чата, новая заявка получает беседу.
//! Правило живёт в репозитории, поэтому обойти его можно только новой записью в `requests`.
//! Инвентарь снимается с кода: в `crates/*/src` (без тестов и комментариев) каждый
//! `UPDATE requests`, меняющий `status` или `deleted_at_utc`, каждый `INSERT INTO requests`
//! и каждый `DELETE FROM requests` обязан лежать в функции из [`VERDICTS`].
//!
//! Проверяется и вторая половина правила: вызывающий берёт список стёртых черновиков и
//! после коммита сообщает о них владельцам.
//!
//! Слепые зоны: имя таблицы, подставленное в SQL из переменной, и запись триггером.

use std::path::Path;

use regex::Regex;

mod entities_support;

use entities_support::scan::{parse_fns, prepare, writer_call_ranges, FnInfo, Prepared};

const REQUEST_SERVICE: &str = "trackly-app/src/services/request_service.rs";
const REPAIR_SERVICE: &str = "trackly-app/src/services/repair_service.rs";
const AUTH: &str = "trackly-app/src/services/auth.rs";
const REQUESTS_REPO: &str = "trackly-infra/src/repos/requests_sqlite.rs";
const REPAIRS_REPO: &str = "trackly-infra/src/repos/repairs_sqlite.rs";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Op {
    /// Смена статуса; сюда же SET, собранный из переменной: его состав не виден.
    Status,
    /// Мягкое или настоящее удаление.
    Delete,
    Insert,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Rule {
    /// `clear_drafts_on` стоит после записи статуса.
    ClearsAfter,
    /// `clear_drafts_on` в той же функции.
    Clears,
    /// Вставка репозитория: беседу заводит каждый вызывающий ([`check_creators`]).
    CallersEnsure,
    /// Только `ad_register`: у него чата нет.
    AdRegisterOnly,
}

/// (файл, функция, запись, правило, причина); одна строка - одна запись.
const VERDICTS: &[(&str, &str, Op, Rule, &str)] = &[
    (
        REQUESTS_REPO,
        "transition_in_tx",
        Op::Status,
        Rule::ClearsAfter,
        "общий переход: выполнение, отклонение, отмена автором, выполнение ремонта",
    ),
    (
        REPAIRS_REPO,
        "set_request_status_in_tx",
        Op::Status,
        Rule::ClearsAfter,
        "цикл ремонта: отмена, объединение, возврат на рабочее место",
    ),
    (
        REQUEST_SERVICE,
        "delete",
        Op::Delete,
        Rule::Clears,
        "удаление заявки в любом статусе",
    ),
    (
        REQUESTS_REPO,
        "insert_in_tx",
        Op::Insert,
        Rule::CallersEnsure,
        "единственная вставка заявок с чатом",
    ),
    (
        REQUEST_SERVICE,
        "approve_ad_register",
        Op::Status,
        Rule::AdRegisterOnly,
        "только ad_register, беседы нет",
    ),
    (
        AUTH,
        "force_admin_activate_pending",
        Op::Status,
        Rule::AdRegisterOnly,
        "только ad_register, беседы нет",
    ),
    (
        AUTH,
        "reuse_or_create_pending_registration",
        Op::Insert,
        Rule::AdRegisterOnly,
        "только ad_register, беседы нет",
    ),
    (
        AUTH,
        "auto_register_ad_user",
        Op::Insert,
        Rule::AdRegisterOnly,
        "только ad_register, беседы нет",
    ),
    (
        AUTH,
        "create_pending_registration",
        Op::Insert,
        Rule::AdRegisterOnly,
        "только ad_register, беседы нет",
    ),
    (
        AUTH,
        "ensure_open_restore_request",
        Op::Insert,
        Rule::AdRegisterOnly,
        "только ad_register, беседы нет",
    ),
];

/// Сервисы, где создают заявки: по строке на вызов `insert_in_tx`.
const CREATORS: &[(&str, &str)] = &[(REPAIR_SERVICE, "try_create"), (REQUEST_SERVICE, "create")];

/// Сколько функций сервисов закрывают или меняют статус заявки через репозиторий.
const CLOSERS: usize = 12;

type Sources = Vec<(String, String)>;

fn sources() -> Sources {
    fn walk(dir: &Path, root: &Path, out: &mut Sources) {
        for e in std::fs::read_dir(dir).expect("каталог") {
            let p = e.expect("запись").path();
            if p.is_dir() {
                walk(&p, root, out);
            } else if p.extension().is_some_and(|x| x == "rs") {
                let rel = p.strip_prefix(root).expect("префикс");
                out.push((
                    rel.to_string_lossy().replace('\\', "/"),
                    std::fs::read_to_string(&p).expect("исходник"),
                ));
            }
        }
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut out = Vec::new();
    for c in std::fs::read_dir(&root).expect("crates") {
        let src = c.expect("крейт").path().join("src");
        if src.is_dir() {
            walk(&src, &root, &mut out);
        }
    }
    out.sort();
    out
}

fn re(p: &str) -> Regex {
    Regex::new(p).expect("regex")
}

fn owner(fns: &[FnInfo], at: usize) -> Option<&FnInfo> {
    fns.iter().find(|f| f.body.0 <= at && at <= f.body.1)
}

fn body<'a>(p: &'a Prepared, f: &FnInfo) -> &'a str {
    &p.plain[f.body.0..=f.body.1]
}

/// Записи в `requests`, за которыми следит гейт: (вид, позиция).
fn writes(p: &Prepared) -> Vec<(Op, usize)> {
    // Между словами SQL - пробелы и перенос строки литерала через `\`.
    let update = re(
        r#"(?i)\bUPDATE(?:[\s\\]+OR[\s\\]+\w+)?[\s\\]+["`]?requests\b["`]?(?:[\s\\]+(?:AS[\s\\]+)?\w+)??[\s\\]+SET\b"#,
    );
    let insert =
        re(r#"(?i)\b(?:INSERT(?:[\s\\]+OR[\s\\]+\w+)?|REPLACE)[\s\\]+INTO[\s\\]+["`]?requests\b"#);
    let delete = re(r#"(?i)\bDELETE[\s\\]+FROM[\s\\]+["`]?requests\b"#);
    let clause_end = re(r#"(?i)\bWHERE\b|""#);
    let status = re(r"(?i)\bstatus[\s\\]*=|\{");
    let deleted = re(r"(?i)\bdeleted_at_utc[\s\\]*=");
    let mut out = Vec::new();
    for m in update.find_iter(&p.plain) {
        let rest = &p.plain[m.end()..];
        let clause = &rest[..clause_end.find(rest).map_or(rest.len(), |e| e.start())];
        if status.is_match(clause) {
            out.push((Op::Status, m.start()));
        }
        if deleted.is_match(clause) {
            out.push((Op::Delete, m.start()));
        }
    }
    out.extend(insert.find_iter(&p.plain).map(|m| (Op::Insert, m.start())));
    out.extend(delete.find_iter(&p.plain).map(|m| (Op::Delete, m.start())));
    out
}

/// Каждая запись - по вердикту; ни одного лишнего вердикта.
fn check_writes(files: &[(String, Prepared)], errs: &mut Vec<String>) {
    let clear = re(r"\bclear_drafts_on\(");
    let mut seen = vec![0usize; VERDICTS.len()];
    for (file, p) in files {
        let fns = parse_fns(p);
        for (op, at) in writes(p) {
            let Some(f) = owner(&fns, at) else {
                errs.push(format!("{file}: {op:?} вне функции"));
                continue;
            };
            let verdict = VERDICTS
                .iter()
                .position(|(vf, vn, vo, ..)| vf == file && *vn == f.name && *vo == op);
            let Some(i) = verdict else {
                errs.push(format!("{file}::{}: {op:?} без вердикта", f.name));
                continue;
            };
            seen[i] += 1;
            let ok = match VERDICTS[i].3 {
                Rule::ClearsAfter => clear.is_match(&p.plain[at..=f.body.1]),
                Rule::Clears => clear.is_match(body(p, f)),
                Rule::CallersEnsure => true,
                Rule::AdRegisterOnly => body(p, f).contains("ad_register"),
            };
            if !ok {
                errs.push(format!("{file}::{}: нарушено {:?}", f.name, VERDICTS[i].3));
            }
        }
    }
    for ((file, name, op, ..), n) in VERDICTS.iter().zip(&seen) {
        if *n != 1 {
            errs.push(format!(
                "{file}::{name}: {op:?} ожидалась одна, найдено {n}"
            ));
        }
    }
}

/// Вставка заявки и беседа - одной функцией, беседа после вставки.
fn check_creators(files: &[(String, Prepared)], errs: &mut Vec<String>) {
    let insert = re(r"\.\s*insert_in_tx\(");
    let mut found = Vec::new();
    for (file, p) in files {
        // Одноимённый метод есть и у других репозиториев.
        if file.starts_with("trackly-infra/") || !p.plain.contains("SqliteRequestRepository") {
            continue;
        }
        let fns = parse_fns(p);
        for m in insert.find_iter(&p.skeleton) {
            let Some(f) = owner(&fns, m.start()) else {
                continue;
            };
            found.push((file.as_str(), f.name.clone()));
            if !p.skeleton[m.end()..=f.body.1].contains("ensure_conversation_on(") {
                errs.push(format!("{file}::{}: заявка без беседы", f.name));
            }
        }
    }
    let want: Vec<_> = CREATORS.iter().map(|(f, n)| (*f, n.to_string())).collect();
    if found != want {
        errs.push(format!("места создания: {found:?}, ожидались {want:?}"));
    }
}

/// Вызывающий сообщает владельцам стёртых черновиков, и только после коммита.
fn check_closers(files: &[(String, Prepared)], errs: &mut Vec<String>) {
    let call = re(r"\b(?:transition_in_tx|set_request_status_in_tx|clear_drafts_on)\(");
    let mut closers = 0;
    for (file, p) in files {
        if file.starts_with("trackly-infra/") || !p.plain.contains("SqliteRequestRepository") {
            continue;
        }
        for f in parse_fns(p) {
            let text = &p.skeleton[f.body.0..=f.body.1];
            let calls: Vec<_> = call.find_iter(text).collect();
            let Some(last) = calls.last() else { continue };
            closers += 1;
            let mut bad = |what: &str| errs.push(format!("{file}::{}: {what}", f.name));
            if text.matches("let cleared =").count() != calls.len() {
                bad("список стёртых черновиков не взят");
            }
            if !text[last.end()..].contains("cleared_drafts_on(&tx, ") {
                bad("адресаты сигнала не прочитаны в транзакции");
            }
            let committed = writer_call_ranges(p, &f).iter().map(|r| r.1).max();
            let publish = p.skeleton[f.body.0..=f.body.1]
                .rfind("publisher.drafts_cleared(")
                .map(|at| at + f.body.0);
            match (committed, publish) {
                (Some(c), Some(at)) if at > c => {}
                _ => bad("нет сигнала после коммита"),
            }
        }
    }
    if closers != CLOSERS {
        errs.push(format!(
            "закрывающих функций {closers}, ожидалось {CLOSERS}"
        ));
    }
}

fn check(src: &Sources) -> Result<(), String> {
    let files: Vec<_> = src.iter().map(|(f, s)| (f.clone(), prepare(s))).collect();
    let mut errs = Vec::new();
    check_writes(&files, &mut errs);
    check_creators(&files, &mut errs);
    check_closers(&files, &mut errs);
    if errs.is_empty() {
        Ok(())
    } else {
        Err(errs.join("\n"))
    }
}

/// Меняет в файле `anchor`; он обязан встретиться `times` раз. Гейт обязан назвать `expect`.
fn assert_red(file: &str, anchor: &str, times: usize, with: &str, expect: &str) {
    let mut src = sources();
    let slot = src.iter_mut().find(|(f, _)| f == file).expect("файл");
    assert_eq!(slot.1.matches(anchor).count(), times, "якорь: {anchor}");
    slot.1 = slot.1.replacen(anchor, with, 1);
    let err = check(&src).expect_err("гейт обязан покраснеть");
    assert!(err.contains(expect), "ожидалось «{expect}»:\n{err}");
}

/// Дописывает в файл метод и ждёт, что гейт назовёт его.
fn assert_new_fn_red(file: &str, sql: &str) {
    let mut src = sources();
    let slot = src.iter_mut().find(|(f, _)| f == file).expect("файл");
    slot.1.push_str(&format!(
        "\nfn sneaky(tx: &Transaction<'_>) {{\n    tx.execute({sql}, []).unwrap();\n}}\n"
    ));
    let err = check(&src).expect_err("гейт обязан покраснеть");
    assert!(err.contains("::sneaky: "), "{sql}:\n{err}");
}

#[test]
fn every_status_write_and_insert_has_a_verdict() {
    check(&sources()).unwrap_or_else(|e| panic!("{e}"));
}

#[test]
fn mutant_new_write_in_a_service_is_red() {
    for sql in [
        r#""UPDATE requests SET status = 'completed' WHERE id = 1""#,
        "\"UPDATE requests \\\n     SET version = version + 1, \\\n     status='rejected'\"",
        r#""update requests as r set updated_at_utc = 1, status = 'cancelled'""#,
        r#""UPDATE requests SET deleted_at_utc = 1 WHERE id = 1""#,
        r#"&format!("UPDATE requests SET {cols} WHERE id = 1")"#,
        r#""INSERT INTO requests (request_type) VALUES ('free_form')""#,
        r#""INSERT OR IGNORE INTO requests (request_type) VALUES ('repair')""#,
        r#""DELETE FROM requests WHERE id = 1""#,
    ] {
        assert_new_fn_red(REPAIR_SERVICE, sql);
        assert_new_fn_red("trackly-app/src/services/request_chat_service.rs", sql);
    }
}

#[test]
fn unrelated_update_and_test_code_are_not_flagged() {
    let mut src = sources();
    let slot = src.iter_mut().find(|(f, _)| f == AUTH).expect("файл");
    slot.1.push_str(
        "\nfn fine(tx: &Transaction<'_>) {\n    \
         tx.execute(\"UPDATE requests SET description = ?1 WHERE status = 'open'\", []);\n    \
         // UPDATE requests SET status = 'open'\n}\n\
         #[cfg(test)]\nmod more {\n    \
         fn f(tx: &T) { tx.execute(\"UPDATE requests SET status = 'open'\", []); }\n}\n",
    );
    check(&src).unwrap_or_else(|e| panic!("{e}"));
}

#[test]
fn mutant_without_clearing_is_red() {
    let call = "        clear_drafts_on(tx, request_id)\n";
    let gone = "        Ok(Vec::new())\n";
    for (file, name) in [
        (REQUESTS_REPO, "transition_in_tx"),
        (REPAIRS_REPO, "set_request_status_in_tx"),
    ] {
        assert_red(
            file,
            call,
            1,
            gone,
            &format!("{name}: нарушено ClearsAfter"),
        );
    }
    assert_red(
        REQUEST_SERVICE,
        "request_chat::clear_drafts_on(&tx, id)?",
        1,
        "Vec::new()",
        "delete: нарушено Clears",
    );
}

#[test]
fn mutant_creation_without_conversation_is_red() {
    assert_red(
        REQUEST_SERVICE,
        "request_chat::ensure_conversation_on(&tx, id, requested_by, now)?;",
        1,
        "",
        "::create: заявка без беседы",
    );
    assert_red(
        REPAIR_SERVICE,
        "request_chat::ensure_conversation_on(&tx, id, new.requested_by_user_id, now)?;",
        1,
        "",
        "::try_create: заявка без беседы",
    );
}

#[test]
fn mutant_ignoring_cleared_drafts_is_red() {
    // Первое вхождение в каждом файле: `accept` и `transition`.
    for (file, n, name) in [
        (REPAIR_SERVICE, 8, "accept"),
        (REQUEST_SERVICE, 4, "transition"),
    ] {
        assert_red(
            file,
            "self.publisher.drafts_cleared(drafts.as_ref());",
            n,
            "",
            &format!("::{name}: нет сигнала после коммита"),
        );
        assert_red(
            file,
            "let cleared =",
            n,
            "",
            &format!("::{name}: список стёртых черновиков не взят"),
        );
    }
    // Сигнал до коммита пережил бы откат.
    let mut src = sources();
    let slot = src.iter_mut().find(|(f, _)| f == REQUEST_SERVICE).unwrap();
    let signal = "        self.publisher.drafts_cleared(drafts.as_ref());\n";
    let commit =
        "                tx.commit().map_err(map_rusqlite)?;\n                Ok(drafts)\n";
    slot.1 = slot
        .1
        .replacen(signal, "", 1)
        .replacen(commit, &format!("{signal}{commit}"), 1);
    let err = check(&src).expect_err("гейт обязан покраснеть");
    assert!(
        err.contains("::transition: нет сигнала после коммита"),
        "{err}"
    );
}

#[test]
fn verdicts_name_the_ad_register_files() {
    for file in [AUTH, REQUEST_SERVICE] {
        assert!(VERDICTS
            .iter()
            .any(|v| v.0 == file && v.4 == "только ad_register, беседы нет"));
    }
}
