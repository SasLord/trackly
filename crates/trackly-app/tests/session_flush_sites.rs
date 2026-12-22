//! Инвентарь мест `session.flush()` в `src/http/*.rs` (Фаза 52-40, ADM-04; D-01, T-52-40-01).
//! Сеанс может закончиться любым из этих мест; каждое обязано закрывать режим
//! расследования (`close_session_mode` до flush) либо иметь письменное обоснование.
//! Список сверяется по исходнику и краснеет на новом неучтённом месте.

use std::fs;
use std::path::PathBuf;

/// (файл, функция, сколько вызовов, вердикт). Вердикт `None` = закрывает режим;
/// `Some(текст)` = обосновано письменно.
const INVENTORY: &[(&str, &str, usize, Option<&str>)] = &[
    ("auth.rs", "establish_session", 1, None),
    ("auth.rs", "build_auth_logout", 1, None),
    ("link.rs", "handler_logout", 1, None),
    ("mod.rs", "refresh_session_role", 2, None),
    ("mod.rs", "link_guard", 1, None),
];

#[derive(Debug)]
struct Site {
    file: String,
    func: String,
    closes: bool,
}

fn scan(files: &[(String, String)]) -> Vec<Site> {
    let mut out = Vec::new();
    for (name, src) in files {
        let lines: Vec<&str> = src.lines().collect();
        for (i, line) in lines.iter().enumerate() {
            let t = line.trim_start();
            if t.starts_with("//") || !t.contains("session.flush()") {
                continue;
            }
            let start = (0..=i)
                .rev()
                .find(|&j| {
                    let l = lines[j].trim_start();
                    l.starts_with("fn ")
                        || l.starts_with("pub fn ")
                        || l.starts_with("async fn ")
                        || l.starts_with("pub async fn ")
                })
                .unwrap_or(0);
            let func = lines[start]
                .split("fn ")
                .nth(1)
                .and_then(|r| r.split(|c: char| !(c.is_alphanumeric() || c == '_')).next())
                .unwrap_or("?")
                .to_string();
            let closes = lines[start..i]
                .iter()
                .any(|l| !l.trim_start().starts_with("//") && l.contains("close_session_mode("));
            out.push(Site {
                file: name.clone(),
                func,
                closes,
            });
        }
    }
    out
}

fn problems(sites: &[Site]) -> Vec<String> {
    let mut p = Vec::new();
    for s in sites {
        match INVENTORY
            .iter()
            .find(|(f, func, _, _)| *f == s.file && *func == s.func)
        {
            None => p.push(format!(
                "неучтённое место session.flush(): {}::{}",
                s.file, s.func
            )),
            Some((_, _, _, None)) if !s.closes => p.push(format!(
                "{}::{} обязан закрывать режим (close_session_mode до flush)",
                s.file, s.func
            )),
            Some(_) => {}
        }
    }
    for (f, func, n, _) in INVENTORY {
        let got = sites
            .iter()
            .filter(|s| s.file == *f && s.func == *func)
            .count();
        if got != *n {
            p.push(format!("{f}::{func}: вызовов {got}, в инвентаре {n}"));
        }
    }
    p
}

fn http_sources() -> Vec<(String, String)> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/http");
    let mut v: Vec<(String, String)> = fs::read_dir(&dir)
        .unwrap()
        .filter_map(Result::ok)
        .filter(|e| e.path().extension().is_some_and(|x| x == "rs"))
        .map(|e| {
            (
                e.file_name().to_string_lossy().to_string(),
                fs::read_to_string(e.path()).unwrap(),
            )
        })
        .collect();
    v.sort();
    v
}

#[test]
fn session_flush_sites_all_six_accounted_and_close_the_mode() {
    let sites = scan(&http_sources());
    assert_eq!(
        sites.len(),
        6,
        "ждали шесть мест session.flush(): {sites:?}"
    );
    let p = problems(&sites);
    assert!(p.is_empty(), "{p:#?}");
}

#[test]
fn session_flush_sites_mutation_unaccounted_flush_is_caught() {
    let mut files = http_sources();
    files[0].1.push_str(
        "\nasync fn sneaky_logout(session: Session) {\n    let _ = session.flush().await;\n}\n",
    );
    let p = problems(&scan(&files));
    assert!(
        p.iter().any(|m| m.contains("sneaky_logout")),
        "новый flush должен краснить: {p:?}"
    );
}

#[test]
fn session_flush_sites_mutation_removed_close_is_caught() {
    let mut files = http_sources();
    let auth = files.iter_mut().find(|f| f.0 == "auth.rs").unwrap();
    let anchor = "close_session_mode(ctx, &session, ModeOffReason::Logout).await;";
    assert_eq!(auth.1.matches(anchor).count(), 1, "якорь уникален");
    auth.1 = auth.1.replace(anchor, "");
    let p = problems(&scan(&files));
    assert!(
        p.iter().any(|m| m.contains("build_auth_logout")),
        "снятое закрытие должно краснить: {p:?}"
    );
}
