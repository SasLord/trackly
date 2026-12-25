//! Контракт прав окон спайка «поверх всех» (Phase 53, план 08).
//!
//! Окна `announce-*` получают ровно `core:default` и только из
//! `capabilities/announce.json`; ни один другой файл прав не должен
//! распространяться на эти метки, а `announce.json` — на другие окна.
//! Tauri включает все файлы из `capabilities/`, если в `tauri.conf.json` нет
//! явного списка, поэтому каталог обходится целиком (и будущие файлы тоже).

use std::path::{Path, PathBuf};

use link_app::overlay::LABEL_PREFIX;
use serde_json::{json, Value};

type Caps = Vec<(String, Value)>;

fn caps_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("capabilities")
}

/// Все файлы прав: (имя файла, JSON).
fn load_caps() -> Vec<(String, Value)> {
    let mut out: Vec<(String, Value)> = std::fs::read_dir(caps_dir())
        .expect("read capabilities dir")
        .map(|e| e.expect("dir entry").path())
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("json"))
        .map(|p| {
            let name = p.file_name().unwrap().to_string_lossy().into_owned();
            let v: Value = serde_json::from_str(&std::fs::read_to_string(&p).expect("read"))
                .unwrap_or_else(|e| panic!("{name}: невалидный JSON: {e}"));
            (name, v)
        })
        .collect();
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

/// Глоб Tauri для меток окон: `*` — любая подстрока, `?` — один символ.
fn glob_match(pattern: &str, text: &str) -> bool {
    fn rec(p: &[char], t: &[char]) -> bool {
        match p.split_first() {
            None => t.is_empty(),
            Some(('*', rest)) => (0..=t.len()).any(|i| rec(rest, &t[i..])),
            Some(('?', rest)) => !t.is_empty() && rec(rest, &t[1..]),
            Some((c, rest)) => t.first() == Some(c) && rec(rest, &t[1..]),
        }
    }
    let p: Vec<char> = pattern.chars().collect();
    let t: Vec<char> = text.chars().collect();
    rec(&p, &t)
}

fn str_list(v: &Value, key: &str) -> Vec<String> {
    v.get(key)
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .map(|x| {
                    x.as_str()
                        .map(str::to_string)
                        // Объект-разрешение (с scope) — не строка: сериализуем,
                        // чтобы точное сравнение заведомо не совпало.
                        .unwrap_or_else(|| x.to_string())
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Метки окон, на которых проверяется отсутствие пересечений.
fn announce_labels() -> Vec<String> {
    (0..4).map(|i| format!("{LABEL_PREFIX}{i}")).collect()
}

/// Проверка набора файлов прав; `Err` — описание нарушения.
fn check_caps(caps: &[(String, Value)]) -> Result<(), String> {
    let announce: Vec<&(String, Value)> = caps
        .iter()
        .filter(|(_, v)| v.get("identifier").and_then(Value::as_str) == Some("announce"))
        .collect();
    let [(file, a)] = announce.as_slice() else {
        return Err(format!(
            "ожидался ровно один capability с identifier=announce, найдено {}",
            announce.len()
        ));
    };
    if file != "announce.json" {
        return Err(format!("capability announce лежит в {file}"));
    }

    let expected_pattern = format!("{LABEL_PREFIX}*");
    if str_list(a, "windows") != vec![expected_pattern.clone()] {
        return Err(format!(
            "announce.windows = {:?}, ожидалось [{expected_pattern:?}]",
            a.get("windows")
        ));
    }
    if str_list(a, "permissions") != vec!["core:default".to_string()] {
        return Err(format!(
            "announce.permissions = {:?}, ожидалось [\"core:default\"]",
            a.get("permissions")
        ));
    }
    // Никаких расширений охвата: webviews, remote (удалённые URL), platforms и т.п.
    let mut keys: Vec<&str> = a
        .as_object()
        .ok_or("announce.json не объект")?
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    if keys
        != [
            "$schema",
            "description",
            "identifier",
            "permissions",
            "windows",
        ]
    {
        return Err(format!("announce.json: лишние/недостающие ключи {keys:?}"));
    }
    // announce.json не должен задевать окна main и notify.
    for other in ["main", "notify"] {
        if glob_match(&expected_pattern, other) {
            return Err(format!("шаблон announce задевает окно {other}"));
        }
    }

    for (name, v) in caps {
        if name == "announce.json" {
            continue;
        }
        for key in ["windows", "webviews"] {
            for pattern in str_list(v, key) {
                for label in announce_labels() {
                    if glob_match(&pattern, &label) {
                        return Err(format!(
                            "{name}: {key} {pattern:?} распространяется на окно {label}"
                        ));
                    }
                }
            }
        }
    }
    Ok(())
}

#[test]
fn announce_capability_is_core_default_only_and_isolated() {
    let caps = load_caps();
    assert!(
        caps.iter().any(|(n, _)| n == "main.json") && caps.iter().any(|(n, _)| n == "notify.json"),
        "ожидались main.json и notify.json: {:?}",
        caps.iter().map(|(n, _)| n).collect::<Vec<_>>()
    );
    if let Err(e) = check_caps(&caps) {
        panic!("{e}");
    }
}

#[test]
fn tauri_conf_has_no_inline_capabilities() {
    // Встроенный в tauri.conf.json список прав обошёл бы проверку каталога.
    let conf: Value = serde_json::from_str(include_str!("../tauri.conf.json")).expect("conf");
    assert!(
        conf.pointer("/app/security/capabilities").is_none(),
        "app.security.capabilities задан в tauri.conf.json — расширить этот контракт"
    );
}

#[test]
fn glob_matcher_follows_tauri_semantics() {
    assert!(glob_match("announce-*", "announce-0"));
    assert!(glob_match("announce-*", "announce-"));
    assert!(glob_match("*", "announce-0"));
    assert!(glob_match("ann?unce-*", "announce-3"));
    assert!(!glob_match("announce-*", "main"));
    assert!(!glob_match("main", "announce-0"));
    assert!(!glob_match("notify", "notify-x"));
}

/// Мутационная проверка: расширенные копии реальных файлов обязаны краснеть.
#[test]
fn capabilities_check_rejects_widened_copies() {
    let real = load_caps();
    assert!(
        check_caps(&real).is_ok(),
        "реальный набор должен быть зелёным"
    );

    let mutate = |f: &dyn Fn(&mut Caps)| {
        let mut c = real.clone();
        f(&mut c);
        check_caps(&c)
    };
    let announce_mut =
        |c: &mut Caps| -> usize { c.iter().position(|(n, _)| n == "announce.json").unwrap() };

    let cases: Vec<(&str, Result<(), String>)> = vec![
        (
            "лишнее разрешение",
            mutate(&|c| {
                let i = announce_mut(c);
                c[i].1["permissions"] = json!(["core:default", "core:window:allow-set-size"]);
            }),
        ),
        (
            "разрешение с scope вместо строки",
            mutate(&|c| {
                let i = announce_mut(c);
                c[i].1["permissions"] =
                    json!([{ "identifier": "core:default", "allow": [{ "path": "*" }] }]);
            }),
        ),
        (
            "окна расширены до *",
            mutate(&|c| {
                let i = announce_mut(c);
                c[i].1["windows"] = json!(["*"]);
            }),
        ),
        (
            "вторая метка окна",
            mutate(&|c| {
                let i = announce_mut(c);
                c[i].1["windows"] = json!(["announce-*", "main"]);
            }),
        ),
        (
            "удалённые URL",
            mutate(&|c| {
                let i = announce_mut(c);
                c[i].1["remote"] = json!({ "urls": ["https://*"] });
            }),
        ),
        (
            "main.json задевает announce-*",
            mutate(&|c| {
                let i = c.iter().position(|(n, _)| n == "main.json").unwrap();
                c[i].1["windows"] = json!(["main", "announce-*"]);
            }),
        ),
        (
            "notify.json с шаблоном *",
            mutate(&|c| {
                let i = c.iter().position(|(n, _)| n == "notify.json").unwrap();
                c[i].1["windows"] = json!(["*"]);
            }),
        ),
        (
            "будущий файл с webviews ann*",
            mutate(&|c| {
                c.push((
                    "extra.json".into(),
                    json!({ "identifier": "extra", "webviews": ["ann*"], "permissions": ["core:default"] }),
                ));
            }),
        ),
        (
            "второй capability announce",
            mutate(&|c| {
                c.push((
                    "dup.json".into(),
                    json!({ "identifier": "announce", "windows": ["x"], "permissions": [] }),
                ));
            }),
        ),
    ];
    for (name, res) in cases {
        assert!(res.is_err(), "мутация «{name}» должна краснеть");
    }
}
