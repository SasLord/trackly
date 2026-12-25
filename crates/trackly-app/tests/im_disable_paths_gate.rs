//! Позиционный гейт путей отключения учётной записи (Phase 47-07, D-10, T-47-30).
//!
//! * Инвентарь идёт ОТ исходника: каждый литерал `UPDATE users SET …` в
//!   `auth.rs` и `request_service.rs` классифицируется как «отключающий»
//!   (`is_active` выставляется не в литерал 1 либо `deleted_at_utc` не в `NULL`)
//!   или «прочий».
//! * Отключающее место обязано быть в `VERDICTS`; функция-владелец вызывает
//!   `detach_user_on(` ПОСЛЕ этого UPDATE и ДО `.commit()` и публикует
//!   `publish_im_effects(` ПОСЛЕ `.commit()`. Счёт вхождений слеп к порядку,
//!   поэтому проверка позиционная.
//! * Прочие места перечислены в `EXEMPT` с причиной и точным числом; новое
//!   неизвестное место (отключающее или нет) краснит гейт.
//! * WR-01 (47-17): отключающее место обязано ещё и собрать эффекты ДИАЛОГОВ
//!   (`dialog_effects_of_user_on(`) между UPDATE и `.commit()`. Оживляющие места
//!   (`is_active` -> 1 либо `deleted_at_utc` -> NULL) классифицированы: либо в
//!   `REVIVES` (функция-публикатор собирает эффекты диалогов до commit и
//!   публикует после), либо в `EXEMPT` с причиной. Новое оживляющее место
//!   краснит гейт.
//! * Мутационные доказательства: удаление вызова и перестановка за `.commit()`
//!   на реальном исходнике для каждого из трёх путей; якоря `count == 1`.

use std::path::PathBuf;

const AUTH: &str = "src/services/auth.rs";
const REQ: &str = "src/services/request_service.rs";

/// (файл, функция, причина): отключающие пути.
const VERDICTS: &[(&str, &str, &str)] = &[
    (AUTH, "update_user", "is_active -> false из админ-формы"),
    (AUTH, "delete_user", "мягкое удаление пользователя"),
    (
        REQ,
        "reject_ad_register",
        "отклонение уже принятой AD-регистрации",
    ),
];

/// Оживляющие места: (файл, функция с UPDATE, функция-публикатор, причина).
/// Публикатор совпадает с владельцем UPDATE, кроме `insert_user_in_tx` (свободная
/// функция внутри транзакции `create_user`).
const REVIVES: &[(&str, &str, &str, &str)] = &[
    (
        AUTH,
        "force_admin_activate_pending",
        "force_admin_activate_pending",
        "ожидающий обычно без диалогов, но отключённый с открытой заявкой мог их иметь: публикуем (пустой набор безвреден)",
    ),
    (
        AUTH,
        "force_admin_revive_blocked",
        "force_admin_revive_blocked",
        "возврат заблокированного/удалённого админом из AD",
    ),
    (
        AUTH,
        "insert_user_in_tx",
        "create_user",
        "ревайв мягко удалённого логина админом",
    ),
    (
        REQ,
        "approve_ad_register",
        "approve_ad_register",
        "активация и ревайв по одобрению AD-заявки (2 UPDATE)",
    ),
];

/// (файл, функция, число мест, причина): не отключающие `UPDATE users SET`.
const EXEMPT: &[(&str, &str, usize, &str)] = &[
    (
        AUTH,
        "force_admin_escalate_active",
        1,
        "только роль admin у активного",
    ),
    (AUTH, "sync_active_user_name_on", 1, "только full_name"),
    (AUTH, "change_password", 1, "смена пароля"),
    (AUTH, "reset_password", 1, "сброс пароля"),
    (
        AUTH,
        "ensure_system_admin",
        1,
        "оживляет системного администратора: он вне чата (is_system, D-07), диалогов не имеет",
    ),
];

fn read(rel: &str) -> String {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(rel);
    std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("read {}: {e}", p.display()))
}

/// Убирает `//`-комментарии, схлопывает пробелы, склеивает ведущую `.` и
/// продолжения строковых литералов (`\` + перенос).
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
    collapsed.replace(" .", ".").replace("\\ ", "")
}

/// `(имя, начало, конец)` каждой `fn` (конец = заголовок следующей `fn` или EOF).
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
        .map(|(k, (name, start))| {
            let end = heads.get(k + 1).map(|h| h.1).unwrap_or(s.len());
            (name.clone(), *start, end)
        })
        .collect()
}

fn enclosing(f: &[(String, usize, usize)], pos: usize) -> Option<&(String, usize, usize)> {
    f.iter().find(|(_, s, e)| pos >= *s && pos < *e)
}

/// Значения, которым set-часть присваивает `col`.
fn assigned_values<'a>(set_clause: &'a str, col: &str) -> Vec<&'a str> {
    let pat = format!("{col} = ");
    set_clause
        .match_indices(&pat)
        .map(|(i, _)| {
            let rest = &set_clause[i + pat.len()..];
            rest.split([',', ' ']).next().unwrap_or("")
        })
        .collect()
}

#[derive(Debug)]
struct Site {
    owner: String,
    pos: usize,
    disabling: bool,
    reviving: bool,
}

/// Все `UPDATE users SET …` нормализованного текста.
fn inventory(s: &str, f: &[(String, usize, usize)]) -> Vec<Site> {
    let mut out = Vec::new();
    for (pos, _) in s.match_indices("UPDATE users SET ") {
        let lit_end = s[pos..].find('"').map(|e| pos + e).unwrap_or(s.len());
        let stmt = &s[pos + "UPDATE users SET ".len()..lit_end];
        let set_clause = stmt.split(" WHERE ").next().unwrap_or(stmt);
        let disabling = assigned_values(set_clause, "is_active")
            .iter()
            .any(|v| *v != "1")
            || assigned_values(set_clause, "deleted_at_utc")
                .iter()
                .any(|v| *v != "NULL");
        let reviving = !disabling
            && (assigned_values(set_clause, "is_active").contains(&"1")
                || assigned_values(set_clause, "deleted_at_utc").contains(&"NULL"));
        out.push(Site {
            owner: enclosing(f, pos)
                .map(|x| x.0.clone())
                .unwrap_or_else(|| "<top level>".to_string()),
            pos,
            disabling,
            reviving,
        });
    }
    out
}

/// Проверка одного файла; возвращает нарушения.
fn check_file(file: &str, src: &str) -> (Vec<String>, usize) {
    let s = normalize(src);
    let f = fns(&s);
    let sites = inventory(&s, &f);
    let mut v = Vec::new();
    let mut disabling_total = 0;

    for site in sites.iter().filter(|x| x.disabling) {
        disabling_total += 1;
        if !VERDICTS
            .iter()
            .any(|(vf, vn, _)| *vf == file && *vn == site.owner)
        {
            v.push(format!(
                "{file}: неизвестное ОТКЛЮЧАЮЩЕЕ место в fn `{}` — нужен detach_user_on до commit и запись в VERDICTS",
                site.owner
            ));
            continue;
        }
        let (_, start, end) = f.iter().find(|x| x.0 == site.owner).unwrap();
        let body = &s[*start..*end];
        let rel_up = site.pos - start;
        let Some(rel_commit) = body[rel_up..].find(".commit()").map(|p| p + rel_up) else {
            v.push(format!(
                "{file}::{}: после UPDATE нет .commit()",
                site.owner
            ));
            continue;
        };
        let detach_ok = body
            .match_indices("detach_user_on(")
            .any(|(p, _)| p > rel_up && p < rel_commit);
        if !detach_ok {
            v.push(format!(
                "{file}::{}: detach_user_on( не стоит между UPDATE users и .commit()",
                site.owner
            ));
        }
        let dialogs_ok = body
            .match_indices("dialog_effects_of_user_on(")
            .any(|(p, _)| p > rel_up && p < rel_commit);
        if !dialogs_ok {
            v.push(format!(
                "{file}::{}: dialog_effects_of_user_on( не стоит между UPDATE users и .commit()",
                site.owner
            ));
        }
        let publish_ok = body
            .match_indices("publish_im_effects(")
            .any(|(p, _)| p > rel_commit);
        if !publish_ok {
            v.push(format!(
                "{file}::{}: publish_im_effects( не стоит ПОСЛЕ .commit()",
                site.owner
            ));
        }
    }

    // Оживляющие места: эффекты диалогов до commit, публикация после.
    for site in sites.iter().filter(|x| x.reviving) {
        let Some((_, _, publisher, _)) = REVIVES
            .iter()
            .find(|(rf, rn, _, _)| *rf == file && *rn == site.owner)
        else {
            continue; // не в REVIVES: проверяется как EXEMPT ниже
        };
        let Some((_, pstart, pend)) = f.iter().find(|x| x.0 == *publisher) else {
            v.push(format!("{file}: публикатор `{publisher}` не найден"));
            continue;
        };
        let body = &s[*pstart..*pend];
        let from = if *publisher == site.owner {
            site.pos - pstart
        } else {
            match body.find(&format!("{}(", site.owner)) {
                Some(p) => p,
                None => {
                    v.push(format!(
                        "{file}::{publisher}: вызов `{}(` не найден",
                        site.owner
                    ));
                    continue;
                }
            }
        };
        let Some(rel_commit) = body[from..].find(".commit()").map(|p| p + from) else {
            v.push(format!(
                "{file}::{publisher}: после оживления нет .commit()"
            ));
            continue;
        };
        if !body
            .match_indices("dialog_effects_of_user_on(")
            .any(|(p, _)| p > from && p < rel_commit)
        {
            v.push(format!(
                "{file}::{publisher}: оживление `{}` без dialog_effects_of_user_on( до .commit()",
                site.owner
            ));
        }
        if !body
            .match_indices("publish_im_effects(")
            .any(|(p, _)| p > rel_commit)
        {
            v.push(format!(
                "{file}::{publisher}: оживление `{}` без publish_im_effects( ПОСЛЕ .commit()",
                site.owner
            ));
        }
    }
    for (rf, rn, _, _) in REVIVES.iter().filter(|(rf, ..)| *rf == file) {
        if !sites.iter().any(|x| x.reviving && x.owner == *rn) {
            v.push(format!("{rf}::{rn}: запись REVIVES устарела — места нет"));
        }
    }

    // Прочие места: точное совпадение с EXEMPT.
    let mut others: Vec<(String, usize)> = Vec::new();
    let in_revives = |owner: &str| {
        REVIVES
            .iter()
            .any(|(rf, rn, _, _)| *rf == file && *rn == owner)
    };
    for site in sites
        .iter()
        .filter(|x| !(x.disabling || x.reviving && in_revives(&x.owner)))
    {
        match others.iter_mut().find(|(n, _)| *n == site.owner) {
            Some(e) => e.1 += 1,
            None => others.push((site.owner.clone(), 1)),
        }
    }
    for (name, n) in &others {
        match EXEMPT
            .iter()
            .find(|(ef, en, _, _)| *ef == file && en == name)
        {
            Some((_, _, want, _)) if want == n => {}
            Some((_, _, want, _)) => v.push(format!(
                "{file}::{name}: прочих UPDATE users — {n}, в EXEMPT — {want}"
            )),
            None => v.push(format!(
                "{file}::{name}: неизвестное UPDATE users SET (не в EXEMPT): классифицируйте"
            )),
        }
    }
    for (ef, en, _, _) in EXEMPT.iter().filter(|(ef, ..)| *ef == file) {
        if !others.iter().any(|(n, _)| n == en) {
            v.push(format!("{ef}::{en}: запись EXEMPT устарела — места нет"));
        }
    }
    (v, disabling_total)
}

/// Оба файла. Возвращает нарушения и число найденных отключающих мест.
fn check(auth_src: &str, req_src: &str) -> (Vec<String>, usize) {
    let (mut a, na) = check_file(AUTH, auth_src);
    let (r, nr) = check_file(REQ, req_src);
    a.extend(r);
    (a, na + nr)
}

/// Заменяет `anchor` ровно один раз внутри функции (сырой срез от заголовка
/// до следующего `///` / `pub ` / `fn ` на уровне методов).
fn mutate_in_fn(src: &str, fn_header: &str, anchor: &str, with: &str) -> String {
    assert_eq!(
        src.matches(fn_header).count(),
        1,
        "заголовок fn должен быть уникален: {fn_header}"
    );
    let start = src.find(fn_header).unwrap();
    let rest = &src[start + fn_header.len()..];
    let end = start
        + fn_header.len()
        + ["\n    ///", "\n    pub ", "\n    async fn ", "\n    fn "]
            .iter()
            .filter_map(|m| rest.find(m))
            .min()
            .unwrap_or(rest.len());
    let body = &src[start..end];
    assert_eq!(
        body.matches(anchor).count(),
        1,
        "якорь мутации неуникален в `{fn_header}` (count != 1): {anchor}"
    );
    format!(
        "{}{}{}",
        &src[..start],
        body.replacen(anchor, with, 1),
        &src[end..]
    )
}

const COMMIT: &str = "tx.commit().map_err(map_rusqlite)?;";
const PUBLISH: &str = "self.publish_im_effects(&effects);";

/// (файл, заголовок fn, сырой текст вызова detach_user_on).
const PATHS: &[(&str, &str, &str)] = &[
    (
        AUTH,
        "pub async fn update_user(",
        "trackly_infra::repos::im_ops::detach_user_on(&tx, id, now)?",
    ),
    (
        AUTH,
        "pub async fn delete_user(",
        "trackly_infra::repos::im_ops::detach_user_on(&tx, id, now)?",
    ),
    (
        REQ,
        "async fn reject_ad_register(",
        "trackly_infra::repos::im_ops::detach_user_on(\n                        &tx,\n                        target_user_id,\n                        now,\n                    )?",
    ),
];

fn mutated(idx: usize, f: impl Fn(&str, &str, &str, &str) -> String) -> (Vec<String>, usize) {
    let (file, header, call) = PATHS[idx];
    let (auth, req) = (read(AUTH), read(REQ));
    let src = if file == AUTH { &auth } else { &req };
    let new = f(src, header, call, file);
    if file == AUTH {
        check(&new, &req)
    } else {
        check(&auth, &new)
    }
}

#[test]
fn gate_on_real_sources() {
    let (v, n) = check(&read(AUTH), &read(REQ));
    assert!(v.is_empty(), "нарушения гейта: {v:#?}");
    assert!(n >= 3, "вакуумный гейт: найдено отключающих мест {n} < 3");
}

#[test]
fn inventory_finds_all_three_disable_paths() {
    let (_, n) = check(&read(AUTH), &read(REQ));
    assert_eq!(n, VERDICTS.len(), "инвентарь расходится с VERDICTS");
}

/// Удаляет вызов каскада из одного пути.
fn drop_call(idx: usize) -> (Vec<String>, usize) {
    mutated(idx, |src, header, call, _| {
        mutate_in_fn(src, header, call, "Vec::new()")
    })
}

/// Переставляет вызов каскада ЗА commit (убрав исходный).
fn move_after_commit(idx: usize) -> (Vec<String>, usize) {
    mutated(idx, |src, header, call, _| {
        let without = mutate_in_fn(src, header, call, "Vec::new()");
        mutate_in_fn(
            &without,
            header,
            COMMIT,
            &format!("{COMMIT} let _late = {call};"),
        )
    })
}

#[test]
fn mutation_drop_call_update_user_is_red() {
    assert!(!drop_call(0).0.is_empty());
}

#[test]
fn mutation_drop_call_delete_user_is_red() {
    assert!(!drop_call(1).0.is_empty());
}

#[test]
fn mutation_drop_call_reject_ad_register_is_red() {
    assert!(!drop_call(2).0.is_empty());
}

#[test]
fn mutation_move_after_commit_update_user_is_red() {
    assert!(!move_after_commit(0).0.is_empty());
}

#[test]
fn mutation_move_after_commit_delete_user_is_red() {
    assert!(!move_after_commit(1).0.is_empty());
}

#[test]
fn mutation_move_after_commit_reject_ad_register_is_red() {
    assert!(!move_after_commit(2).0.is_empty());
}

#[test]
fn mutation_publish_before_commit_is_red() {
    for idx in 0..PATHS.len() {
        let (v, _) = mutated(idx, |src, header, _, _| {
            let without = mutate_in_fn(src, header, PUBLISH, "");
            mutate_in_fn(&without, header, COMMIT, &format!("{PUBLISH} {COMMIT}"))
        });
        assert!(!v.is_empty(), "путь {idx}: публикация до commit прошла");
    }
}

#[test]
fn mutation_drop_publish_is_red() {
    for idx in 0..PATHS.len() {
        let (v, _) = mutated(idx, |src, header, _, _| {
            mutate_in_fn(src, header, PUBLISH, "")
        });
        assert!(!v.is_empty(), "путь {idx}: снятая публикация прошла");
    }
}

#[test]
fn mutation_new_disabling_site_is_red() {
    // Четвёртый путь: новый отключающий UPDATE в функции вне VERDICTS.
    let auth = read(AUTH);
    let header = "pub async fn change_password(";
    let anchor = "let now = self.clock.unix_seconds();";
    let new = mutate_in_fn(
        &auth,
        header,
        anchor,
        "let now = self.clock.unix_seconds(); let _q = \"UPDATE users SET is_active = 0 WHERE id = 1\";",
    );
    let (v, _) = check(&new, &read(REQ));
    assert!(
        v.iter().any(|m| m.contains("ОТКЛЮЧАЮЩЕЕ")),
        "новый отключающий путь не пойман: {v:#?}"
    );
}

/// WR-01: (файл, заголовок fn, якорь вызова сборщика эффектов диалогов).
const DIALOG_PATHS: &[(&str, &str, &str)] = &[
    (
        AUTH,
        "pub async fn update_user(",
        "trackly_infra::repos::im_ops::dialog_effects_of_user_on(&tx, id)?",
    ),
    (
        AUTH,
        "pub async fn delete_user(",
        "trackly_infra::repos::im_ops::dialog_effects_of_user_on(&tx, id)?",
    ),
    (
        REQ,
        "async fn reject_ad_register(",
        "trackly_infra::repos::im_ops::dialog_effects_of_user_on(&tx, target_user_id)?",
    ),
    // оживляющие места
    (
        AUTH,
        "async fn force_admin_revive_blocked(",
        "trackly_infra::repos::im_ops::dialog_effects_of_user_on(&tx, user_id)?",
    ),
    (
        AUTH,
        "async fn force_admin_activate_pending(",
        "trackly_infra::repos::im_ops::dialog_effects_of_user_on(&tx, user_id)?",
    ),
    (
        AUTH,
        "pub async fn create_user(",
        "trackly_infra::repos::im_ops::dialog_effects_of_user_on(&tx, id)?",
    ),
    (
        REQ,
        "pub async fn approve_ad_register(",
        "trackly_infra::repos::im_ops::dialog_effects_of_user_on(&tx, target_user_id)?",
    ),
];

fn mutated_dialog(idx: usize, f: impl Fn(&str, &str, &str) -> String) -> (Vec<String>, usize) {
    let (file, header, call) = DIALOG_PATHS[idx];
    let (auth, req) = (read(AUTH), read(REQ));
    let src = if file == AUTH { &auth } else { &req };
    let new = f(src, header, call);
    if file == AUTH {
        check(&new, &req)
    } else {
        check(&auth, &new)
    }
}

#[test]
fn dialog_calls_unmutated_are_green() {
    let (v, _) = check(&read(AUTH), &read(REQ));
    assert!(v.is_empty(), "{v:#?}");
}

#[test]
fn mutation_drop_dialog_call_is_red_on_every_path() {
    for (idx, path) in DIALOG_PATHS.iter().enumerate() {
        let (v, _) = mutated_dialog(idx, |src, header, call| {
            mutate_in_fn(src, header, call, "Vec::new()")
        });
        assert!(
            !v.is_empty(),
            "путь {idx} ({}): снятый вызов эффектов диалогов прошёл",
            path.1
        );
    }
}

#[test]
fn mutation_move_dialog_call_after_commit_is_red_on_every_path() {
    for (idx, path) in DIALOG_PATHS.iter().enumerate() {
        let (v, _) = mutated_dialog(idx, |src, header, call| {
            let without = mutate_in_fn(src, header, call, "Vec::new()");
            mutate_in_fn(
                &without,
                header,
                COMMIT,
                &format!("{COMMIT} let _late = {call};"),
            )
        });
        assert!(
            !v.is_empty(),
            "путь {idx} ({}): вызов за commit прошёл",
            path.1
        );
    }
}

#[test]
fn mutation_drop_publish_in_reviving_paths_is_red() {
    for (idx, path) in DIALOG_PATHS.iter().enumerate().skip(3) {
        let (v, _) = mutated_dialog(idx, |src, header, _| mutate_in_fn(src, header, PUBLISH, ""));
        assert!(
            !v.is_empty(),
            "оживление {}: снятая публикация прошла",
            path.1
        );
    }
}

#[test]
fn mutation_new_reviving_site_is_red() {
    let auth = read(AUTH);
    let new = mutate_in_fn(
        &auth,
        "pub async fn change_password(",
        "let now = self.clock.unix_seconds();",
        "let now = self.clock.unix_seconds(); let _q = \"UPDATE users SET is_active = 1 WHERE id = 1\";",
    );
    let (v, _) = check(&new, &read(REQ));
    assert!(
        v.iter().any(|m| m.contains("change_password")),
        "новое оживляющее место не поймано: {v:#?}"
    );
}

#[test]
fn reviving_inventory_is_not_vacuous() {
    for (file, src) in [(AUTH, read(AUTH)), (REQ, read(REQ))] {
        let s = normalize(&src);
        let f = fns(&s);
        let n = inventory(&s, &f).iter().filter(|x| x.reviving).count();
        let want_sites = match file {
            AUTH => 4, // activate_pending, revive_blocked, ensure_system_admin, insert_user_in_tx
            _ => 2,    // approve_ad_register x2
        };
        assert_eq!(n, want_sites, "{file}: число оживляющих мест");
    }
}
