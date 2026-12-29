//! Гейт «в старые таблицы чата не пишем» (Фаза 56-31, T-56-31-01).
//!
//! `chat_messages`, `chat_reads` и `chat_mutes` остались источником переноса в `im_*`.
//! Код во всех `crates/*/src` пишет в них ровно в двух местах (`WRITES`). Комментарии и
//! тестовые модули не считаются, миграции лежат вне `src`.
//!
//! Имя таблицы, подставленное в SQL, прямой поиск не увидел бы. Поэтому отдельный литерал
//! с именем таблицы тоже на учёте (`NAMED`), а функция, где имя старой таблицы стоит рядом
//! с подстановкой в `INSERT` / `UPDATE` / `DELETE`, краснит гейт.

use std::path::{Path, PathBuf};

const TABLES: [&str; 3] = ["chat_messages", "chat_reads", "chat_mutes"];

/// (файл, функция, запись, решение).
const WRITES: &[(&str, &str, &str, &str)] = &[
    (
        "trackly-infra/src/repos/im_ops.rs",
        "purge_message_on",
        "update chat_messages",
        "D-31: «Удалить навсегда» стирает и исходный текст",
    ),
    (
        "trackly-infra/src/repos/request_chat_merge.rs",
        "legacy_move_messages_on",
        "update chat_messages",
        "D-33: объединение заявок, пока переписка не перенесена",
    ),
];

/// (файл, функция, зачем ей имя таблицы отдельным литералом).
const NAMED: &[(&str, &str, &str)] = &[(
    "trackly-infra/src/repos/request_chat_verify.rs",
    "old_tables_on",
    "отпечаток старых таблиц до и после переноса: только SELECT",
)];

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

/// Все `crates/*/src`: `(путь от crates, текст)`.
fn sources() -> Vec<(String, String)> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let crates = root.parent().unwrap();
    let mut paths = Vec::new();
    for e in std::fs::read_dir(crates).unwrap() {
        let src = e.unwrap().path().join("src");
        if src.is_dir() {
            walk(&src, &mut paths);
        }
    }
    paths.sort();
    paths
        .iter()
        .map(|p| {
            let rel = p.strip_prefix(crates).unwrap().to_string_lossy();
            (rel.replace('\\', "/"), std::fs::read_to_string(p).unwrap())
        })
        .collect()
}

/// Рабочий код строчными буквами: без тестового модуля и комментариев, переносы внутри
/// строк SQL склеены.
fn code(src: &str) -> String {
    let src = src.replace("\r\n", "\n");
    let cut = src.find("#[cfg(test)]\nmod ").unwrap_or(src.len());
    let mut out = String::new();
    for line in src[..cut].lines() {
        let (b, mut in_str, mut end, mut i) = (line.as_bytes(), false, line.len(), 0);
        while i < b.len() {
            match b[i] {
                b'\\' if in_str => i += 1,
                b'"' => in_str = !in_str,
                b'/' if !in_str && b.get(i + 1) == Some(&b'/') => {
                    end = i;
                    break;
                }
                _ => {}
            }
            i += 1;
        }
        out.push_str(line[..end].trim_end_matches('\\'));
        out.push(' ');
    }
    out.to_lowercase()
}

/// Тело каждой `fn` до заголовка следующей; код до первой функции - `<верх файла>`.
fn functions(code: &str) -> Vec<(String, &str)> {
    let mut heads = vec![("<верх файла>".to_string(), 0)];
    for (at, _) in code.match_indices("fn ") {
        let name: String = code[at + 3..]
            .chars()
            .take_while(|c| c.is_alphanumeric() || *c == '_')
            .collect();
        if !name.is_empty() && (at == 0 || code[..at].ends_with([' ', '('])) {
            heads.push((name, at));
        }
    }
    let ends = heads.iter().skip(1).map(|h| h.1).chain([code.len()]);
    let bounds: Vec<usize> = ends.collect();
    heads
        .into_iter()
        .zip(bounds)
        .map(|((name, start), end)| (name, &code[start..end]))
        .collect()
}

/// Записи в старые таблицы в теле функции: `update chat_messages`.
fn writes(body: &str) -> Vec<String> {
    let words: Vec<&str> = body
        .split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .filter(|w| !w.is_empty() && *w != "main")
        .collect();
    let mut out = Vec::new();
    for (i, table) in words.iter().enumerate() {
        if !TABLES.contains(table) {
            continue;
        }
        let back = |n: usize| i.checked_sub(n).map_or("", |j| words[j]);
        let verb = match back(1) {
            "into" => "insert",
            "update" => "update",
            // `UPDATE OR IGNORE t`
            _ if back(2) == "or" && back(3) == "update" => "update",
            "from" if back(2) == "delete" => "delete",
            // `ALTER TABLE t`, `DROP TABLE [IF EXISTS] t`
            "table" | "exists" => "table",
            _ => continue,
        };
        out.push(format!("{verb} {table}"));
    }
    out
}

/// Подстановка вместо имени таблицы: `UPDATE {table}`.
fn has_substituted_write(body: &str) -> bool {
    let flat = body.split_whitespace().collect::<Vec<_>>().join(" ");
    [
        "into {",
        "update {",
        "ignore {",
        "replace {",
        "delete from {",
    ]
    .iter()
    .any(|w| flat.contains(w))
}

fn check(files: &[(String, String)]) -> Result<(), String> {
    let mut errors = Vec::new();
    let (mut found, mut named) = (Vec::new(), Vec::new());
    for (file, text) in files {
        let code = code(text);
        for (name, body) in functions(&code) {
            let known = TABLES.iter().any(|t| body.contains(t));
            if !known {
                continue;
            }
            for w in writes(body) {
                found.push((file.clone(), name.clone(), w));
            }
            if TABLES.iter().any(|t| body.contains(&format!("\"{t}\""))) {
                named.push((file.clone(), name.clone()));
            }
            if has_substituted_write(body) {
                errors.push(format!(
                    "{file}::{name}: имя таблицы подставляется в запись"
                ));
            }
        }
    }
    let mut want: Vec<_> = WRITES
        .iter()
        .map(|(f, n, w, _)| (f.to_string(), n.to_string(), w.to_string()))
        .collect();
    want.sort();
    found.sort();
    if found != want {
        errors.push(format!("записи: ожидались {want:?}, найдены {found:?}"));
    }
    let want: Vec<_> = NAMED
        .iter()
        .map(|(f, n, _)| (f.to_string(), n.to_string()))
        .collect();
    if named != want {
        errors.push(format!(
            "имена таблиц: ожидались {want:?}, найдены {named:?}"
        ));
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("\n"))
    }
}

/// Исходники с функцией `sneaky`, дописанной в начало файла.
fn with_fn(file: &str, body: &str) -> Vec<(String, String)> {
    let mut files = sources();
    let slot = files.iter_mut().find(|(f, _)| f == file).expect("файл");
    slot.1 = format!("fn sneaky(c: &Connection) {{\n    {body}\n}}\n{}", slot.1);
    files
}

#[test]
fn old_chat_tables_are_written_in_two_places_only() {
    check(&sources()).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(WRITES.len(), 2);
    for (decision, row) in ["D-31", "D-33"].iter().zip(WRITES) {
        assert!(row.3.starts_with(decision), "{row:?}");
    }
}

#[test]
fn mutant_third_write_is_red() {
    for sql in [
        r#""INSERT INTO chat_messages (body) VALUES ('x')""#,
        r#""insert or replace into chat_reads VALUES (1)""#,
        r#""REPLACE INTO main.chat_mutes VALUES (1)""#,
        "\"UPDATE \\\n     chat_reads \\\n     SET last_audit_id = 1\"",
        r#""UPDATE OR IGNORE \"chat_mutes\" SET user_id = 1""#,
        r#""DELETE FROM chat_messages WHERE id = 1""#,
        r#""DROP TABLE IF EXISTS chat_reads""#,
        r#""ALTER TABLE chat_messages ADD COLUMN x""#,
        // Вторая запись той же функции-исключения: число тоже на учёте.
        r#""UPDATE chat_messages SET body = ''""#,
    ] {
        for file in [
            "trackly-app/src/services/im_service.rs",
            "trackly-infra/src/repos/request_chat_merge.rs",
            "link-app/src/lib.rs",
        ] {
            let err = check(&with_fn(file, &format!("c.execute({sql}, []);")))
                .expect_err("гейт обязан покраснеть");
            assert!(err.contains("sneaky"), "{sql}: {err}");
        }
    }
}

#[test]
fn mutant_substituted_table_name_is_red() {
    let file = "trackly-infra/src/repos/im_ops.rs";
    let body = "for t in [\"chat_reads\"] { c.execute(&format!(\"DELETE FROM {t}\"), []); }";
    let err = check(&with_fn(file, body)).expect_err("гейт обязан покраснеть");
    assert!(err.contains("sneaky: имя таблицы подставляется"), "{err}");
    let err = check(&with_fn(file, "wipe(c, \"chat_mutes\");")).expect_err("литерал");
    assert!(
        err.contains("имена таблиц") && err.contains("sneaky"),
        "{err}"
    );
}

#[test]
fn mutant_missing_exception_is_red() {
    for (file, name, _, _) in WRITES {
        let mut files = sources();
        let slot = files.iter_mut().find(|(f, _)| f == file).expect("файл");
        assert_eq!(slot.1.matches("\"UPDATE chat_messages").count(), 1);
        slot.1 = slot.1.replace("\"UPDATE chat_messages", "\"UPDATE other");
        let err = check(&files).expect_err("гейт обязан покраснеть");
        assert!(err.contains("записи") && err.contains(name), "{err}");
    }
}

#[test]
fn reads_comments_and_tests_are_not_writes() {
    let body = "c.query_row(\"SELECT 1 FROM chat_messages\", []); // DELETE FROM chat_reads";
    let mut files = with_fn("trackly-app/src/services/im_service.rs", body);
    let slot = files.iter_mut().find(|(f, _)| f == "link-app/src/lib.rs");
    slot.expect("файл").1.push_str(
        "\n#[cfg(test)]\nmod extra {\n    fn f(c: &C) { c.execute(\"DELETE FROM chat_reads\"); }\n}\n",
    );
    check(&files).unwrap_or_else(|e| panic!("{e}"));
}
