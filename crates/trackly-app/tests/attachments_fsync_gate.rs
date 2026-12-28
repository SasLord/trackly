//! Гейт сброса на диск вне писателя (55.4, T-55.4-12).
//!
//! `fsync` файла в сотни мегабайт внутри `writer.execute` останавливает все записи программы, а
//! тесты этого не видят: на быстром диске разницы нет. Поэтому проверяется исходник:
//! * ни одно задание `writer.execute(…)` в `src/` не вызывает `sync_all`, `sync_data`,
//!   `sync_staged`;
//! * `commit_staged`, который задания вызывают, тоже;
//! * каждая функция, где `commit_staged` вызывается, до задания вызывает `sync_staged`: без
//!   сброса после сбоя питания строка указывала бы на пустой файл.
//!
//! Гейт не видит `fsync` за вызовом другой вспомогательной функции.

use std::path::{Path, PathBuf};

const STORE: &str = "services/attachment_store.rs";
const ATT: &str = "services/attachment_service.rs";
const BUILDS: &str = "services/link_build_service.rs";
/// Все места, где файл переносится в хранилище: (файл, функция).
const COMMITTERS: [(&str, &str); 2] = [(ATT, "ingest"), (BUILDS, "add_build")];
const SYNCS: [&str; 3] = [".sync_all(", ".sync_data(", ".sync_staged("];

type Sources = Vec<(String, String)>;

fn load(dir: &Path, root: &Path, out: &mut Sources) {
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            load(&p, root, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            let rel = p.strip_prefix(root).unwrap().to_string_lossy();
            let text = std::fs::read_to_string(&p).unwrap();
            out.push((rel.replace('\\', "/"), text.replace("\r\n", "\n")));
        }
    }
}

fn sources() -> Sources {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut out = Vec::new();
    load(&root, &root, &mut out);
    out
}

/// Код без комментариев, пробелов, содержимого строк и модуля тестов.
fn squeeze(src: &str) -> String {
    let src = src.split("\n#[cfg(test)]\nmod ").next().unwrap();
    let c: Vec<char> = src.chars().collect();
    let at = |i: usize| c.get(i).copied().unwrap_or('\0');
    let mut out = String::new();
    let mut i = 0;
    while i < c.len() {
        match c[i] {
            '/' if at(i + 1) == '/' => {
                while i < c.len() && c[i] != '\n' {
                    i += 1;
                }
            }
            '/' if at(i + 1) == '*' => {
                i += 2;
                while i < c.len() && !(c[i] == '*' && at(i + 1) == '/') {
                    i += 1;
                }
                i += 2;
            }
            'r' if (at(i + 1) == '"' || (at(i + 1) == '#' && matches!(at(i + 2), '"' | '#')))
                && !at(i.wrapping_sub(1)).is_alphanumeric() =>
            {
                let hashes = c[i + 1..].iter().take_while(|x| **x == '#').count();
                i += 2 + hashes;
                while i < c.len() && !(c[i] == '"' && (1..=hashes).all(|k| at(i + k) == '#')) {
                    i += 1;
                }
                i += 1 + hashes;
                out.push_str("\"\"");
            }
            '"' => {
                i += 1;
                while i < c.len() && c[i] != '"' {
                    i += if c[i] == '\\' { 2 } else { 1 };
                }
                i += 1;
                out.push_str("\"\"");
            }
            // Символьный литерал; у времени жизни закрывающей кавычки нет.
            '\'' if at(i + 1) == '\\' => {
                i += 3;
                while i < c.len() && c[i] != '\'' {
                    i += 1;
                }
                i += 1;
            }
            '\'' if at(i + 2) == '\'' => i += 3,
            x => {
                // Пробел между словами нужен, чтобы `fn ingest` не слиплось.
                let word = |x: char| x.is_alphanumeric() || x == '_';
                if !x.is_whitespace() {
                    out.push(x);
                } else if out.chars().next_back().is_some_and(word)
                    && c[i..]
                        .iter()
                        .find(|x| !x.is_whitespace())
                        .is_some_and(|x| word(*x))
                {
                    out.push(' ');
                }
                i += 1;
            }
        }
    }
    out
}

/// Текст от первой `open` после `from` до парной ей `close`.
fn balanced(s: &str, from: usize, open: char, close: char) -> &str {
    let start = from + s[from..].find(open).expect("нет открывающей скобки");
    let mut depth = 0;
    for (i, x) in s[start..].char_indices() {
        if x == open {
            depth += 1;
        } else if x == close {
            depth -= 1;
            if depth == 0 {
                return &s[start..=start + i];
            }
        }
    }
    panic!("скобка {open} не закрыта");
}

/// Функции файла: (имя, тело).
fn functions(code: &str) -> Vec<(String, &str)> {
    code.match_indices("fn ")
        .filter(|(at, _)| *at == 0 || !code.as_bytes()[at - 1].is_ascii_alphanumeric())
        .filter_map(|(at, _)| {
            let rest = &code[at + 3..];
            let name: String = rest
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .collect();
            // Объявление без тела (трейт) заканчивается `;` раньше `{`.
            let brace = rest.find('{')?;
            if name.is_empty() || rest.find(';').is_some_and(|semi| semi < brace) {
                return None;
            }
            Some((name, balanced(code, at + 3, '{', '}')))
        })
        .collect()
}

/// Задания писателя: (место, текст в скобках `execute(…)`).
fn jobs(code: &str) -> Vec<(usize, &str)> {
    [
        "writer.execute(",
        "writer().execute(",
        "writer.clone().execute(",
    ]
    .iter()
    .flat_map(|call| {
        code.match_indices(call)
            .map(|(at, m)| (at, at + m.len() - 1))
    })
    .map(|(at, paren)| (at, balanced(code, paren, '(', ')')))
    .collect()
}

fn check(src: &Sources) -> Vec<String> {
    let mut bad = Vec::new();
    let mut committers = Vec::new();
    let mut job_count = 0;
    for (file, text) in src {
        let code = squeeze(text);
        for (_, job) in jobs(&code) {
            job_count += 1;
            for sync in SYNCS.iter().filter(|s| job.contains(**s)) {
                bad.push(format!("{file}: {sync} внутри задания писателя"));
            }
        }
        for (name, body) in functions(&code) {
            if file == STORE && name == "commit_staged" {
                committers.push((file.as_str(), name.clone()));
                for sync in SYNCS.iter().filter(|s| body.contains(**s)) {
                    bad.push(format!("{file}: {sync} внутри commit_staged"));
                }
            } else if body.contains(".commit_staged(") {
                let job = jobs(body)
                    .into_iter()
                    .find(|j| j.1.contains(".commit_staged("));
                let sync = body.find(".sync_staged(");
                if !matches!((sync, &job), (Some(s), Some((j, _))) if s < *j) {
                    bad.push(format!(
                        "{file}: {name}: sync_staged не раньше задания писателя"
                    ));
                }
                committers.push((file.as_str(), name.clone()));
            }
        }
    }
    let mut want = vec![(STORE, "commit_staged".to_string())];
    want.extend(COMMITTERS.iter().map(|(f, n)| (*f, n.to_string())));
    committers.sort();
    want.sort();
    if committers != want {
        bad.push(format!(
            "места переноса файла: {committers:?}, ожидались {want:?}"
        ));
    }
    if job_count < 100 {
        bad.push(format!("найдено заданий писателя {job_count}: гейт ослеп"));
    }
    bad
}

#[test]
fn attachments_fsync_stays_outside_the_writer() {
    assert_eq!(check(&sources()), Vec::<String>::new());
}

/// Каждая поломка настоящего исходника обязана покраснеть.
#[test]
fn attachments_fsync_gate_catches_mutants() {
    const SYNC_ATT: &str = "spawn_blocking(move || store.sync_staged(&temp).map(|()| temp))";
    const SYNC_BUILD: &str = "flush.sync_staged(&staged).map_err(BuildError::Internal)?;";
    let mutants: [(&str, &str, &str, &str); 7] = [
        (
            STORE,
            "let dest = self.blob_path(hash)?;",
            "let dest = self.blob_path(hash)?; let _ = temp.as_file().sync_all();",
            "внутри commit_staged",
        ),
        (
            ATT,
            "store.commit_staged(temp, &hash)?;",
            "store.sync_staged(&temp)?; store.commit_staged(temp, &hash)?;",
            "внутри задания писателя",
        ),
        (
            BUILDS,
            "store.commit_staged(staged, &sha)?;\n                db(tx.execute(",
            "staged.as_file().sync_all().ok(); store.commit_staged(staged, &sha)?; db(tx.execute(",
            "внутри задания писателя",
        ),
        (ATT, SYNC_ATT, "spawn_blocking(move || Ok(temp))", "ingest: sync_staged"),
        (BUILDS, SYNC_BUILD, "", "add_build: sync_staged"),
        // Вызов остался, но уехал за задание.
        (
            ATT,
            "let Some(row) = row else {\n            return Ok(reject(RejectCode::TooMany));",
            "store.sync_staged(&temp)?; let Some(row) = row else {\n            return Ok(reject(RejectCode::TooMany));",
            "ingest: sync_staged",
        ),
        // Закомментированный вызов вызовом не считается.
        (
            BUILDS,
            SYNC_BUILD,
            "// flush.sync_staged(&staged)?;\n",
            "add_build: sync_staged",
        ),
    ];
    let clean = sources();
    for (i, (file, from, to, want)) in mutants.into_iter().enumerate() {
        let mut src = clean.clone();
        let text = &mut src.iter_mut().find(|s| s.0 == file).expect(file).1;
        assert_eq!(text.matches(from).count(), 1, "якорь мутанта {i}: {from}");
        *text = text.replace(from, to);
        if i == 5 {
            assert_eq!(text.matches(SYNC_ATT).count(), 1);
            *text = text.replace(SYNC_ATT, "spawn_blocking(move || Ok(temp))");
        }
        let bad = check(&src);
        assert!(
            bad.iter().any(|b| b.contains(want)),
            "мутант {i} не пойман: {bad:?}"
        );
    }
}
