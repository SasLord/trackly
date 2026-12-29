//! Гейт атомарности записей (Phase 53, план 06, DBT-02, D-10/D-13).
//!
//! Инвентарь снимается ОТ репозитория: обходятся все `src/**/*.rs` (кроме
//! `*_tests.rs` и элементов `#[cfg(test)]`), а не список файлов. Разбор —
//! `entities_support::scan` (комментарии, строки, тестовые элементы).
//!
//! Правила:
//!
//! * R1 — замыкание `writer.execute` без `transaction()` допустимо только со
//!   строкой [`SINGLE_WRITES`]; числа SQL-вызовов и передач соединения сверяются.
//! * R2 — функция с двумя и более точками записи (свои замыкания, вызовы
//!   пишущих методов того же типа, сервисов-полей и свободных функций; вторая
//!   транзакция внутри замыкания) или с точкой записи в цикле требует строки
//!   [`MULTI_WRITES`] категории `Exclusive` либо `Independent`. Других категорий
//!   и освобождений по файлу или шаблону имени нет.
//! * R3 — устаревшая строка реестра и писатель под другим именем краснят.
//! * R4 — в замыкании с транзакцией соединение нельзя использовать нигде, кроме
//!   открытия транзакции и чтений из явного списка: пока транзакция жива,
//!   соединение заимствовано, значит всякое такое обращение стоит вне неё.
//!
//! Слепые зоны (гейт их НЕ видит):
//!
//! * несколько записей внутри репозиторного помощника, вызванного из замыкания
//!   без транзакции, — ловится только изменением числа `conn_calls`;
//! * вызов сервиса через переменную, названную не так, как поле сервиса, или
//!   через трейт-объект (например, хранилище сессий);
//! * запись через `query_row` с `RETURNING` напрямую на соединении вне
//!   транзакции (метод числится чтением);
//! * одноимённые функции одного файла суммируются в одну строку реестра.
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use regex::Regex;

mod entities_support;

use entities_support::scan::{parse_fns, prepare, writer_call_ranges, Prepared};

/// Все `src/**/*.rs`, кроме `*_tests.rs`: (путь относительно `src/`, текст).
fn load_sources() -> Vec<(String, String)> {
    fn walk(dir: &Path, root: &Path, out: &mut Vec<(String, String)>) {
        for entry in std::fs::read_dir(dir).expect("read_dir src") {
            let path = entry.expect("entry").path();
            if path.is_dir() {
                walk(&path, root, out);
            } else if path.extension().is_some_and(|e| e == "rs")
                && !path.to_string_lossy().ends_with("_tests.rs")
            {
                let rel = path.strip_prefix(root).expect("prefix");
                let src = std::fs::read_to_string(&path).expect("read source");
                out.push((rel.to_string_lossy().replace('\\', "/"), src));
            }
        }
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut out = Vec::new();
    walk(&root, &root, &mut out);
    out.sort();
    out
}

fn match_close(sk: &[u8], open: usize) -> Option<usize> {
    let (o, c) = match sk[open] {
        b'{' => (b'{', b'}'),
        b'(' => (b'(', b')'),
        _ => return None,
    };
    let mut depth = 0usize;
    for (k, &x) in sk.iter().enumerate().skip(open) {
        if x == o {
            depth += 1;
        } else if x == c {
            depth -= 1;
            if depth == 0 {
                return Some(k);
            }
        }
    }
    None
}

/// Первая `{` на нулевой глубине () и [] начиная с `from`.
fn body_open(sk: &[u8], from: usize) -> Option<usize> {
    let (mut par, mut brk) = (0i64, 0i64);
    for (k, &x) in sk.iter().enumerate().skip(from) {
        match x {
            b'(' => par += 1,
            b')' => par -= 1,
            b'[' => brk += 1,
            b']' => brk -= 1,
            b'{' if par == 0 && brk == 0 => return Some(k),
            b';' if par == 0 && brk == 0 => return None,
            _ => {}
        }
    }
    None
}

fn re(pattern: &str) -> Regex {
    Regex::new(pattern).expect("regex")
}

/// Блоки `impl`: (имя типа, `{`, `}`).
fn impl_blocks(p: &Prepared) -> Vec<(String, usize, usize)> {
    let head = re(r"(?m)^[ \t]*impl\b[^{;]*");
    let name = re(r"([A-Za-z_]\w*)\s*(?:<[^{]*>)?\s*(?:where\b[^{]*)?$");
    let sk = p.skeleton.as_bytes();
    let mut out = Vec::new();
    for m in head.find_iter(&p.skeleton) {
        if sk.get(m.end()) != Some(&b'{') {
            continue;
        }
        let Some(ty) = name.captures(m.as_str().trim_end()) else {
            continue;
        };
        if let Some(close) = match_close(sk, m.end()) {
            out.push((ty[1].to_string(), m.end(), close));
        }
    }
    out
}

struct Func {
    file: usize,
    name: String,
    /// Тип `impl`-блока; `None` — свободная функция.
    ty: Option<String>,
    body: (usize, usize),
    /// Скобки `writer.execute( .. )`.
    closures: Vec<(usize, usize)>,
}

struct Model {
    files: Vec<(String, Prepared)>,
    fns: Vec<Func>,
    /// Имя поля или переменной сервиса -> типы.
    fields: BTreeMap<String, BTreeSet<String>>,
}

fn build(sources: &[(String, String)]) -> Model {
    let field_re = re(
        r"(?m)^\s*(?:pub(?:\([^)]*\))?\s+)?([a-z_]\w*)\s*:\s*(?:Option\s*<\s*|OnceLock\s*<\s*|OnceCell\s*<\s*)*(?:Arc\s*<\s*)?(?:[a-z_]\w*\s*::\s*)*([A-Z]\w*(?:Service|Hub))\b",
    );
    let mut files = Vec::new();
    let mut fns = Vec::new();
    let mut fields: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (i, (rel, src)) in sources.iter().enumerate() {
        let p = prepare(src);
        for c in field_re.captures_iter(&p.skeleton) {
            fields
                .entry(c[1].to_string())
                .or_default()
                .insert(c[2].to_string());
        }
        let impls = impl_blocks(&p);
        for f in parse_fns(&p) {
            let ty = impls
                .iter()
                .find(|(_, a, b)| f.body.0 > *a && f.body.1 < *b)
                .map(|(t, _, _)| t.clone());
            let closures = writer_call_ranges(&p, &f);
            fns.push(Func {
                file: i,
                name: f.name,
                ty,
                body: f.body,
                closures,
            });
        }
        files.push((rel.clone(), p));
    }
    Model { files, fns, fields }
}

/// Что пишет: имена пишущих методов и свободных функций.
struct Callees {
    /// Пишущие методы по типу.
    methods: BTreeMap<String, BTreeSet<String>>,
    /// Пишущие свободные функции.
    free: BTreeSet<String>,
}

fn alternation(names: &BTreeSet<String>) -> String {
    names
        .iter()
        .map(|n| regex::escape(n))
        .collect::<Vec<_>>()
        .join("|")
}

struct Matchers(Vec<Regex>);

fn matchers_for(m: &Model, ty: Option<&str>, w: &Callees) -> Matchers {
    let mut out = Vec::new();
    if let Some(own) = ty.and_then(|t| w.methods.get(t)) {
        out.push(re(&format!(
            r"(?:\bself\s*\.|\bSelf\s*::)\s*({})\s*\(",
            alternation(own)
        )));
    }
    for (field, types) in &m.fields {
        let names: BTreeSet<String> = types
            .iter()
            .filter_map(|t| w.methods.get(t))
            .flatten()
            .cloned()
            .collect();
        if !names.is_empty() {
            out.push(re(&format!(
                r"\b{field}\b\s*(?:\(\s*\)\s*\??\s*)?(?:\.\s*(?:clone|as_ref|with_\w+)\s*\([^()]*(?:\([^()]*\))?[^()]*\)\s*)*\.\s*({})\s*\(",
                alternation(&names)
            )));
        }
    }
    if !w.free.is_empty() {
        out.push(re(&format!(r"(?:^|[^.\w])({})\s*\(", alternation(&w.free))));
    }
    Matchers(out)
}

/// Точки записи тела: `writer.execute(..)` и вызовы пишущих функций вне них.
fn write_points(m: &Model, f: &Func, matchers: &Matchers) -> Vec<(usize, usize)> {
    let p = &m.files[f.file].1;
    let sk = p.skeleton.as_bytes();
    let (open, close) = f.body;
    let mut set: BTreeSet<(usize, usize)> = f.closures.iter().copied().collect();
    for rx in &matchers.0 {
        for c in rx.captures_iter(&p.skeleton[open..=close]) {
            let name = c.get(1).expect("name");
            // Рекурсия не вторая запись.
            if name.as_str() == f.name {
                continue;
            }
            let paren = open + c.get(0).expect("m").end() - 1;
            if f.closures.iter().any(|(a, b)| paren > *a && paren < *b) {
                continue;
            }
            if let Some(end) = match_close(sk, paren) {
                set.insert((paren, end));
            }
        }
    }
    set.into_iter().collect()
}

/// Фикспойнт по всем файлам: какие функции пишут.
fn writing(m: &Model) -> Callees {
    let mut w = Callees {
        methods: BTreeMap::new(),
        free: BTreeSet::new(),
    };
    let mut done: BTreeSet<usize> = BTreeSet::new();
    loop {
        let mut found = Vec::new();
        let mut cache: BTreeMap<Option<String>, Matchers> = BTreeMap::new();
        for (i, f) in m.fns.iter().enumerate() {
            if done.contains(&i) {
                continue;
            }
            let matchers = cache
                .entry(f.ty.clone())
                .or_insert_with(|| matchers_for(m, f.ty.as_deref(), &w));
            if !write_points(m, f, matchers).is_empty() {
                found.push(i);
            }
        }
        if found.is_empty() {
            return w;
        }
        for i in found {
            done.insert(i);
            let f = &m.fns[i];
            match &f.ty {
                Some(t) => {
                    w.methods
                        .entry(t.clone())
                        .or_default()
                        .insert(f.name.clone());
                }
                None => {
                    w.free.insert(f.name.clone());
                }
            }
        }
    }
}

/// Диапазоны тел циклов и итераторных замыканий внутри `[lo, hi]`.
fn loop_ranges(p: &Prepared, lo: usize, hi: usize) -> Vec<(usize, usize)> {
    let sk = p.skeleton.as_bytes();
    let mut out = Vec::new();
    for m in re(r"\b(?:for|while|loop)\b").find_iter(&p.skeleton[lo..=hi]) {
        if let Some(open) = body_open(sk, lo + m.end()) {
            if let Some(close) = match_close(sk, open) {
                out.push((open, close));
            }
        }
    }
    let adapters = re(
        r"\.\s*(?:map|for_each|filter_map|flat_map|try_for_each|fold|try_fold|then|and_then|for_each_concurrent)\s*\(\s*(?:async\s+)?(?:move\s+)?\|",
    );
    for m in adapters.find_iter(&p.skeleton[lo..=hi]) {
        let found = &p.skeleton[lo + m.start()..lo + m.end()];
        let open = lo + m.start() + found.find('(').expect("paren");
        if let Some(close) = match_close(sk, open) {
            out.push((open, close));
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Анализ
// ---------------------------------------------------------------------------

const TX_RE: &str =
    r"\b(?:transaction|unchecked_transaction|transaction_with_behavior|savepoint)\s*\(";

/// Что найдено в функции.
#[derive(Debug, Default, Clone)]
struct Facts {
    /// Замыкания писателя без транзакции: число SQL-вызовов и передач `conn`.
    single: Option<(usize, usize)>,
    /// Точки записи (>= 2 или в цикле): (число, есть ли в цикле).
    multi: Option<(usize, bool)>,
    /// Обращения к `conn` в замыкании с транзакцией (то есть вне неё).
    outside: Vec<String>,
    /// SQL-вызов внутри цикла в замыкании без транзакции.
    loop_without_tx: bool,
}

struct Analysis {
    facts: BTreeMap<(String, String), Facts>,
    files: usize,
    closures: usize,
    with_tx: usize,
    aliases: Vec<String>,
}

/// Имя параметра замыкания писателя (`|conn|`, `move |c: &mut Connection|`).
fn closure_param(body: &str) -> String {
    re(r"^\(\s*(?:move\s+)?\|\s*(?:mut\s+)?([A-Za-z_]\w*)")
        .captures(body)
        .map_or_else(|| "conn".to_string(), |c| c[1].to_string())
}

/// Имя вызываемой функции, чей список аргументов содержит позицию `at`.
fn callee_of(body: &str, at: usize) -> String {
    let b = body.as_bytes();
    let mut depth = 0usize;
    let mut k = at;
    while k > 0 {
        k -= 1;
        match b[k] {
            b')' => depth += 1,
            b'(' if depth == 0 => break,
            b'(' => depth -= 1,
            _ => {}
        }
    }
    let head = body[..k].trim_end();
    let start = head
        .rfind(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .map_or(0, |i| i + 1);
    head[start..].to_string()
}

/// Обращения к параметру замыкания помимо открытия транзакции и чтений.
fn outside_tx_uses(body: &str, param: &str) -> Vec<String> {
    let mut out = Vec::new();
    let method = re(&format!(r"\b{param}\s*\.\s*(\w+)\s*(?:::<[^>]*>)?\s*\("));
    for c in method.captures_iter(body) {
        let name = &c[1];
        if !(re(TX_RE).is_match(&format!("{name}(")) || READ_METHODS.contains(&name)) {
            out.push(format!("{param}.{name}"));
        }
    }
    let arg = re(&format!(
        r"[(,]\s*(?:&\s*)?(?:mut\s+)?(?:\*\s*)?({param})\s*[,)]"
    ));
    for c in arg.captures_iter(body) {
        let at = c.get(1).expect("param").start();
        // `|conn|` и `|conn, x|` — объявление параметра, а не передача.
        let before = body[..at].trim_end();
        if before.ends_with('|') || before.ends_with("|(") {
            continue;
        }
        let callee = callee_of(body, at);
        if callee != "execute" && !READ_CALLS.contains(&callee.as_str()) {
            out.push(format!("{callee}({param})"));
        }
    }
    out
}

fn aliases(rel: &str, p: &Prepared) -> Vec<String> {
    let typed = re(r"\b([a-z_]\w*)\s*:\s*&?\s*(?:Arc\s*<\s*)?(?:[a-z_]\w*\s*::\s*)*WriterHandle\b");
    let bound = re(
        r"\blet\s+(?:mut\s+)?([a-z_]\w*)\s*=\s*(?:Arc\s*::\s*clone\s*\(\s*)?&?\s*(?:[a-z_]\w*\s*\.\s*)*writer\b\s*(?:\.\s*clone\s*\(\s*\)\s*)?\)?\s*;",
    );
    let other_call = re(r"\bWriterHandle\s*::\s*execute\b|\bwriter\b\s*\.\s*execute\s*::");
    let mut out = Vec::new();
    for rx in [typed, bound] {
        for c in rx.captures_iter(&p.skeleton) {
            if &c[1] != "writer" {
                out.push(format!("{rel}: писатель под именем `{}`", &c[1]));
            }
        }
    }
    if other_call.is_match(&p.skeleton) {
        out.push(format!("{rel}: вызов писателя в обход `writer.execute(`"));
    }
    out
}

fn analyze(sources: &[(String, String)]) -> Analysis {
    let m = build(sources);
    let w = writing(&m);
    let tx_re = re(TX_RE);
    let sql_re = re(
        r"\.\s*(?:execute|execute_batch|insert|query_row|query_map|query|prepare|prepare_cached)\s*(?:::<[^>]*>)?\s*\(",
    );
    let commit_re = re(r"\.\s*commit\s*\(");
    let mut cache: BTreeMap<Option<String>, Matchers> = BTreeMap::new();
    let mut out = Analysis {
        facts: BTreeMap::new(),
        files: sources.len(),
        closures: 0,
        with_tx: 0,
        aliases: m
            .files
            .iter()
            .flat_map(|(rel, p)| aliases(rel, p))
            .collect(),
    };
    for f in &m.fns {
        let (rel, p) = &m.files[f.file];
        let loops = loop_ranges(p, f.body.0, f.body.1);
        let mut facts = Facts::default();
        let mut extra_tx = 0usize;
        for (a, b) in &f.closures {
            out.closures += 1;
            let body = &p.skeleton[*a..=*b];
            let param = closure_param(body);
            if tx_re.is_match(body) {
                out.with_tx += 1;
                extra_tx += commit_re.find_iter(body).count().saturating_sub(1);
                facts.outside.extend(outside_tx_uses(body, &param));
            } else {
                let conn_arg = re(&format!(
                    r"[(,]\s*(?:&\s*)?(?:mut\s+)?(?:\*\s*)?{param}\s*[,)]"
                ));
                let (execs, calls) = facts.single.unwrap_or((0, 0));
                facts.single = Some((
                    execs + sql_re.find_iter(body).count(),
                    calls + conn_arg.find_iter(body).count(),
                ));
                let inner = loop_ranges(p, *a, *b);
                facts.loop_without_tx |= sql_re.find_iter(body).any(|s| {
                    let at = a + s.start();
                    inner.iter().any(|(x, y)| at > *x && at < *y)
                });
            }
        }
        let matchers = cache
            .entry(f.ty.clone())
            .or_insert_with(|| matchers_for(&m, f.ty.as_deref(), &w));
        let points = write_points(&m, f, matchers);
        let looped = points
            .iter()
            .any(|(x, _)| loops.iter().any(|(a, b)| x > a && x < b));
        let count = points.len() + extra_tx;
        if count >= 2 || looped {
            facts.multi = Some((count, looped));
        }
        if facts.single.is_none() && facts.multi.is_none() && facts.outside.is_empty() {
            continue;
        }
        let key = (rel.clone(), f.name.clone());
        // Одноимённые функции одного файла суммируются: строка реестра описывает
        // обе, а добавленная запись в любой из них меняет числа.
        let slot = out.facts.entry(key).or_default();
        if let Some((e, c)) = facts.single {
            let (e0, c0) = slot.single.unwrap_or((0, 0));
            slot.single = Some((e0 + e, c0 + c));
        }
        if let Some((n, l)) = facts.multi {
            let (n0, l0) = slot.multi.unwrap_or((0, false));
            slot.multi = Some((n0 + n, l0 || l));
        }
        slot.outside.extend(facts.outside);
        slot.loop_without_tx |= facts.loop_without_tx;
    }
    out
}

// ---------------------------------------------------------------------------
// Реестр освобождений
// ---------------------------------------------------------------------------

/// Замыкание писателя без транзакции: ровно столько SQL-вызовов и передач
/// соединения в помощники (суммарно по функции).
struct SingleWrite {
    file: &'static str,
    func: &'static str,
    sql: usize,
    conn_calls: usize,
    reason: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// Ветки взаимоисключающие: за вызов выполняется одна точка записи.
    Exclusive,
    /// Операции независимы: частичное выполнение — штатный исход (D-13).
    Independent,
}

/// Функция с несколькими точками записи или записью в цикле. Число точек и
/// признак цикла закреплены: новая запись в освобождённой функции краснит гейт.
struct MultiWrite {
    file: &'static str,
    func: &'static str,
    kind: Kind,
    points: usize,
    looped: bool,
    reason: &'static str,
}

const fn single(
    file: &'static str,
    func: &'static str,
    sql: usize,
    conn_calls: usize,
    reason: &'static str,
) -> SingleWrite {
    SingleWrite {
        file,
        func,
        sql,
        conn_calls,
        reason,
    }
}

const fn multi(
    file: &'static str,
    func: &'static str,
    kind: Kind,
    points: usize,
    looped: bool,
    reason: &'static str,
) -> MultiWrite {
    MultiWrite {
        file,
        func,
        kind,
        points,
        looped,
        reason,
    }
}

/// Причина обёрток Tauri-команд: у `resolve_tauri_identity` есть своя запись
/// (ленивое создание или починка системного администратора).
const IDENTITY_REASON: &str =
    "чтение личности (с ленивой починкой системного админа, своя tx) и затем одно действие";

/// Обёртка команды: `resolve_tauri_identity` и ровно одно действие.
const fn identity(file: &'static str, func: &'static str) -> MultiWrite {
    multi(file, func, Kind::Independent, 2, false, IDENTITY_REASON)
}

use Kind::{Exclusive, Independent};

const SINGLE_WRITES: &[SingleWrite] = &[
    single("main.rs", "main", 2, 0, "диагностика self-test: CREATE TABLE IF NOT EXISTS и одна проверочная строка, откат не нужен"),
    single("server/rusqlite_session_store.rs", "background_cleanup", 1, 0, "хранилище сессий: один SQL-оператор по одной строке (или одна чистка просроченных)"),
    single("server/rusqlite_session_store.rs", "create", 1, 0, "хранилище сессий: один SQL-оператор по одной строке (или одна чистка просроченных)"),
    single("server/rusqlite_session_store.rs", "delete", 1, 0, "хранилище сессий: один SQL-оператор по одной строке (или одна чистка просроченных)"),
    single("server/rusqlite_session_store.rs", "save", 1, 0, "хранилище сессий: один SQL-оператор по одной строке (или одна чистка просроченных)"),
    single("services/attachment_admin.rs", "drop_discarded_drafts", 1, 0, "один DELETE одной таблицы, autocommit атомарен"),
    single("services/attachment_admin.rs", "remove_orphan_candidates", 0, 1, "в БД только чтение счётчика ссылок; в цикле удаляются файлы, а не строки таблиц"),
    single("services/attachment_admin.rs", "run_integrity_scan", 0, 1, "сохраняет отчёт целостности одним upsert_setting; других записей в замыкании нет"),
    single("services/attachment_admin.rs", "set_max_bytes", 0, 1, "настройку и строку журнала пишет change_limit в своей транзакции"),
    single("services/attachment_admin.rs", "set_video_max_bytes", 0, 1, "настройку и строку журнала пишет change_limit в своей транзакции"),
    single("services/auth.rs", "change_password", 1, 0, "один UPDATE одной строки; прочие обращения замыкания только читают, autocommit атомарен"),
    single("services/auth.rs", "reset_password", 1, 0, "один UPDATE одной строки; прочие обращения замыкания только читают, autocommit атомарен"),
    single("services/auth.rs", "set_ad_auto_accept", 1, 0, "один upsert одной настройки: откатывать вместе с ним нечего, autocommit атомарен"),
    single("services/auth.rs", "set_ad_enabled", 1, 0, "один upsert одной настройки: откатывать вместе с ним нечего, autocommit атомарен"),
    single("services/auth.rs", "set_ad_sso_enabled", 1, 0, "один upsert одной настройки: откатывать вместе с ним нечего, autocommit атомарен"),
    single("services/auth.rs", "set_desktop_lock_enabled", 1, 0, "один upsert одной настройки: откатывать вместе с ним нечего, autocommit атомарен"),
    single("services/auth.rs", "sync_active_user_name", 0, 1, "sync_active_user_name_on выполняет один условный UPDATE строки users, не больше"),
    single("services/chat_service.rs", "mark_read", 0, 2, "max_ids_on только читает, upsert_read_on пишет одну отметку прочтения одним оператором"),
    single("services/chat_service.rs", "set_muted", 0, 1, "set_muted_on пишет одним upsert одну строку отметки «без уведомлений»"),
    single("services/link_build_service.rs", "clear_update_now", 1, 0, "один UPDATE одной строки; прочие обращения замыкания только читают, autocommit атомарен"),
    single("services/link_build_service.rs", "record_client_state", 1, 0, "один UPDATE одной строки; прочие обращения замыкания только читают, autocommit атомарен"),
    single("services/link_service.rs", "allow_device", 1, 0, "один UPDATE одной строки; прочие обращения замыкания только читают, autocommit атомарен"),
    single("services/link_service.rs", "create_invite", 1, 0, "один INSERT кода-приглашения; last_insert_rowid только читает его номер"),
    single("services/link_service.rs", "device_channel_opened", 2, 0, "один UPDATE одной строки; прочие обращения замыкания только читают, autocommit атомарен"),
    single("services/link_service.rs", "logout", 2, 0, "один UPDATE одной строки; прочие обращения замыкания только читают, autocommit атомарен"),
    single("services/link_service.rs", "resume_by_token", 3, 1, "проверки только читают; в конце один UPDATE last_used_utc, ранние выходы ничего не пишут"),
    single("services/link_service.rs", "revoke_invite", 2, 0, "один UPDATE одной строки; прочие обращения замыкания только читают, autocommit атомарен"),
    single("services/link_service.rs", "verify_device_from", 1, 0, "один UPDATE одной строки; прочие обращения замыкания только читают, autocommit атомарен"),
    single("services/org_db_service.rs", "remove_logo", 1, 0, "один UPDATE одной строки; прочие обращения замыкания только читают, autocommit атомарен"),
    single("services/org_db_service.rs", "save_fields", 1, 0, "один UPDATE одной строки; прочие обращения замыкания только читают, autocommit атомарен"),
    single("services/org_db_service.rs", "save_logo", 1, 0, "один UPDATE одной строки; прочие обращения замыкания только читают, autocommit атомарен"),
    single("services/repair_service.rs", "create", 1, 4, "проверки только читают; пишет try_create в своей транзакции, повтор — лишь после её отката"),
    single("services/supervisor.rs", "claim_task", 1, 0, "один UPDATE одной строки; прочие обращения замыкания только читают, autocommit атомарен"),
    single("services/supervisor.rs", "mark_task_status", 1, 0, "один UPDATE одной строки; прочие обращения замыкания только читают, autocommit атомарен"),
    single("tauri_cmds/settings_org.rs", "build_settings_set_low_stock_basis", 1, 0, "один upsert одной настройки: откатывать вместе с ним нечего, autocommit атомарен"),
    single("tauri_cmds/settings_org.rs", "build_settings_set_low_stock_threshold", 1, 0, "один upsert одной настройки: откатывать вместе с ним нечего, autocommit атомарен"),
];

const MULTI_WRITES: &[MultiWrite] = &[
    multi("context.rs", "build", Independent, 7, false, "шаги старта приложения: каждый идемпотентен и повторяется при следующем запуске"),
    multi("http/auth.rs", "build_auth_login", Independent, 2, false, "проверка пароля и открытие сессии: без сессии вход просто повторяют"),
    multi("http/link.rs", "complete_sso_login", Independent, 3, false, "SSO-вход, запись входа устройства и сессия: при сбое клиент входит заново"),
    multi("http/link.rs", "handler_login", Independent, 4, false, "отметка устройства, вход, запись входа и сессия самостоятельны; повтор безопасен"),
    multi("http/link.rs", "handler_logout", Independent, 2, false, "отзыв токена и выключение режима модерации самостоятельны; отзыв не откатывают"),
    multi("http/link.rs", "handler_resume", Independent, 3, false, "отметка устройства, отметка использования токена и открытие сессии самостоятельны"),
    multi("http/link.rs", "handler_sso", Independent, 2, false, "отметка «устройство видели» и сам вход не связаны: отметка верна и без входа"),
    multi("http/link.rs", "handler_update_check", Independent, 2, false, "отметка «устройство видели» и отметка проверки обновлений — разные факты"),
    multi("http/link.rs", "open_link_session", Independent, 2, false, "сессия и закрытие прежних режимов: сбой журнала вход не срывает (D-25)"),
    multi("http/link_device_ws.rs", "device_ws_loop", Independent, 4, true, "разные события одного долгоживущего соединения: каждый кадр — своя операция"),
    multi("http/link_device_ws.rs", "handler_device_ws", Independent, 2, false, "отметка «устройство видели» и цикл соединения не связаны между собой"),
    multi("http/mod.rs", "refresh_session_role", Exclusive, 3, false, "три вызова закрытия режима стоят в разных ветках проверки состояния сессии"),
    multi("http/sso.rs", "issue_sso_session", Independent, 2, false, "SSO-вход и открытие сессии: при сбое сессии пользователь входит заново"),
    multi("main.rs", "main", Independent, 4, true, "self-test и запуск фоновых задач приложения: не части одной операции"),
    multi("services/attachment_admin.rs", "run_integrity_scan", Independent, 3, false, "drop_discarded_drafts убирает строки брошенных черновиков и верна сама по себе; remove_orphan_candidates удаляет только файлы; отчёт пишется отдельно"),
    multi("services/attachment_service.rs", "delete", Exclusive, 2, false, "черновик чата уходит в drop_draft_file и возвращается; иначе мягкое удаление"),
    multi("services/auth.rs", "ensure_open_restore_request", Exclusive, 2, false, "два commit(): первый только в ветке раннего возврата, где ничего не записано"),
    multi("services/auth.rs", "force_admin_provisioning", Exclusive, 5, false, "ветки match по состоянию учётной записи: выполняется ровно одна из них"),
    multi("services/auth.rs", "on_ad_bind_success", Exclusive, 5, false, "ветки return и match по состоянию учётной записи: выполняется ровно одна"),
    multi("services/auth.rs", "reuse_or_create_pending_registration", Exclusive, 2, false, "два commit(): первый только в ветке раннего возврата, где ничего не записано"),
    multi("services/chat_service.rs", "send", Exclusive, 2, false, "discard_inner зовётся только в ветке Closed, где первое замыкание ничего не записало"),
    multi("services/device_service.rs", "import_csv_commit", Independent, 1, true, "построчный импорт с отчётом об ошибках по строкам (D-13), частичный результат штатен"),
    multi("services/im_moderation_service.rs", "mode_set", Exclusive, 2, false, "if/else: включение или выключение режима, выполняется ровно одно"),
    multi("services/im_service.rs", "forward", Independent, 2, false, "одна транзакция; sp.commit() освобождает savepoint адресата, сбой одного не трогает других"),
    multi("services/link_build_service.rs", "add_build", Exclusive, 2, false, "два commit() в разных ветках: замена существующей сборки или добавление новой"),
    multi("services/printer_service.rs", "poll_all", Independent, 1, true, "независимый опрос принтеров по одному: сбой одного не отменяет прочие"),
    multi("services/printer_service.rs", "poll_single", Exclusive, 2, false, "match по ответу SNMP: принтер ответил или недоступен, каждая ветка в своей tx"),
    multi("services/printer_service.rs", "run_poll_task", Independent, 3, true, "бесконечный цикл фоновой задачи: опрос, чистка истории и опрос по запросу"),
    multi("services/request_service.rs", "transition", Exclusive, 2, false, "reject_ad_register выходит ранним return, обычный переход идёт одной транзакцией"),
    multi("services/supervisor.rs", "dispatch_task", Exclusive, 3, false, "ветки match по имени задачи: выполняется ровно одна ветка"),
    multi("services/supervisor.rs", "run_log_retention", Exclusive, 3, false, "ветки match по результату очистки: выполняется ровно одна отметка статуса"),
    multi("services/supervisor.rs", "run_supervisor", Independent, 2, true, "цикл планировщика: тик задач и закрытие просроченных режимов не связаны"),
    multi("services/supervisor.rs", "tick", Independent, 2, true, "автомат задачи: захват, долгая работа и отметка статуса — отдельные шаги (D-13)"),
    multi("tauri_cmds/link.rs", "build_link_builds_device_pin", Exclusive, 2, false, "if/else: закрепить компьютер или снять закрепление, выполняется одно из двух"),
    multi("tauri_cmds/printers.rs", "admit_one", Exclusive, 2, false, "повторное создание только после Conflict первого, когда тот целиком откатан"),
    multi("tauri_cmds/printers.rs", "build_printers_admit", Independent, 1, true, "пакет по IP, частичный результат (D-13/14). Проверка «IP занят» вне tx создания: TOCTOU принят"),
    multi("tauri_cmds/users.rs", "resolve_tauri_identity", Exclusive, 2, false, "if/else: identity рабочего стола или системного админа, выполняется один путь"),
    identity("tauri_cmds/acts.rs", "acts_create"),
    identity("tauri_cmds/acts.rs", "acts_delete"),
    identity("tauri_cmds/acts.rs", "acts_return"),
    identity("tauri_cmds/acts.rs", "acts_update"),
    identity("tauri_cmds/acts.rs", "acts_update_return"),
    identity("tauri_cmds/acts.rs", "acts_update_return_group_split_preview"),
    identity("tauri_cmds/attachments.rs", "attachments_delete"),
    identity("tauri_cmds/attachments.rs", "attachments_purge"),
    identity("tauri_cmds/attachments.rs", "attachments_restore"),
    identity("tauri_cmds/attachments.rs", "attachments_set_limit"),
    identity("tauri_cmds/attachments.rs", "attachments_set_video_limit"),
    identity("tauri_cmds/attachments.rs", "attachments_upload"),
    identity("tauri_cmds/auth.rs", "build_desktop_set_lock_tauri"),
    identity("tauri_cmds/auth.rs", "build_settings_set_ad_tauri"),
    identity("tauri_cmds/auth.rs", "build_settings_set_network_tauri"),
    identity("tauri_cmds/avatars.rs", "avatar_crop_set"),
    identity("tauri_cmds/avatars.rs", "avatar_delete"),
    identity("tauri_cmds/avatars.rs", "avatar_notice_take"),
    identity("tauri_cmds/avatars.rs", "avatar_upload"),
    identity("tauri_cmds/cartridges.rs", "cartridge_models_create"),
    identity("tauri_cmds/cartridges.rs", "cartridge_models_delete"),
    identity("tauri_cmds/cartridges.rs", "cartridge_models_update"),
    identity("tauri_cmds/cartridges.rs", "cartridges_create"),
    identity("tauri_cmds/cartridges.rs", "cartridges_delete"),
    identity("tauri_cmds/cartridges.rs", "cartridges_transition"),
    identity("tauri_cmds/cartridges.rs", "cartridges_update"),
    identity("tauri_cmds/chat.rs", "chat_discard_drafts"),
    identity("tauri_cmds/chat.rs", "chat_mark_read"),
    identity("tauri_cmds/chat.rs", "chat_send"),
    identity("tauri_cmds/chat.rs", "chat_set_muted"),
    identity("tauri_cmds/chat_moderation.rs", "chatmod_author_assign"),
    identity("tauri_cmds/chat_moderation.rs", "chatmod_conversation_open"),
    identity("tauri_cmds/chat_moderation.rs", "chatmod_deleted_show"),
    identity("tauri_cmds/chat_moderation.rs", "chatmod_file_download_log"),
    identity("tauri_cmds/chat_moderation.rs", "chatmod_message_delete"),
    identity("tauri_cmds/chat_moderation.rs", "chatmod_message_purge"),
    identity("tauri_cmds/chat_moderation.rs", "chatmod_mode_set"),
    identity("tauri_cmds/chat_moderation.rs", "chatmod_revisions"),
    identity("tauri_cmds/chat_moderation.rs", "chatmod_room_archive"),
    identity("tauri_cmds/chat_moderation.rs", "chatmod_room_open_to_all"),
    identity("tauri_cmds/chat_moderation.rs", "chatmod_room_unarchive"),
    identity("tauri_cmds/devices.rs", "devices_bulk_create"),
    identity("tauri_cmds/devices.rs", "devices_create"),
    identity("tauri_cmds/devices.rs", "devices_create_single_with_number_check"),
    identity("tauri_cmds/devices.rs", "devices_delete"),
    identity("tauri_cmds/devices.rs", "devices_import_csv_commit"),
    identity("tauri_cmds/devices.rs", "devices_update"),
    identity("tauri_cmds/group_types.rs", "group_type_properties_create"),
    identity("tauri_cmds/group_types.rs", "group_type_properties_delete"),
    identity("tauri_cmds/group_types.rs", "group_type_properties_reorder"),
    identity("tauri_cmds/group_types.rs", "group_type_properties_unarchive"),
    identity("tauri_cmds/group_types.rs", "group_type_properties_update"),
    identity("tauri_cmds/group_types.rs", "group_types_create"),
    identity("tauri_cmds/group_types.rs", "group_types_delete"),
    identity("tauri_cmds/group_types.rs", "group_types_update"),
    identity("tauri_cmds/groups.rs", "groups_add_devices"),
    identity("tauri_cmds/groups.rs", "groups_create"),
    identity("tauri_cmds/groups.rs", "groups_delete"),
    identity("tauri_cmds/groups.rs", "groups_move"),
    identity("tauri_cmds/groups.rs", "groups_move_devices"),
    identity("tauri_cmds/groups.rs", "groups_remove_devices"),
    identity("tauri_cmds/groups.rs", "groups_set_parent"),
    identity("tauri_cmds/groups.rs", "groups_set_values"),
    identity("tauri_cmds/groups.rs", "groups_update"),
    identity("tauri_cmds/groups.rs", "groups_write_off_device"),
    identity("tauri_cmds/groups.rs", "groups_write_off_group"),
    identity("tauri_cmds/im.rs", "im_delete"),
    identity("tauri_cmds/im.rs", "im_draft_put"),
    identity("tauri_cmds/im.rs", "im_edit"),
    identity("tauri_cmds/im.rs", "im_emoji_use"),
    identity("tauri_cmds/im.rs", "im_mark_read"),
    identity("tauri_cmds/im.rs", "im_mention_notice_hide"),
    identity("tauri_cmds/im.rs", "im_mentions_seen"),
    identity("tauri_cmds/im.rs", "im_message_pin"),
    identity("tauri_cmds/im.rs", "im_mute"),
    identity("tauri_cmds/im.rs", "im_react"),
    identity("tauri_cmds/im.rs", "im_reactions_seen"),
    identity("tauri_cmds/im.rs", "im_send"),
    identity("tauri_cmds/link.rs", "link_builds_assign"),
    identity("tauri_cmds/link.rs", "link_builds_delete"),
    identity("tauri_cmds/link.rs", "link_builds_device_pin"),
    identity("tauri_cmds/link.rs", "link_builds_member_add"),
    identity("tauri_cmds/link.rs", "link_builds_member_remove"),
    identity("tauri_cmds/link.rs", "link_builds_upload"),
    identity("tauri_cmds/link.rs", "link_devices_allow"),
    identity("tauri_cmds/link.rs", "link_devices_ban"),
    identity("tauri_cmds/link.rs", "link_devices_delete"),
    identity("tauri_cmds/link.rs", "link_devices_hide"),
    identity("tauri_cmds/link.rs", "link_devices_show"),
    identity("tauri_cmds/link.rs", "link_devices_update_lagging"),
    identity("tauri_cmds/link.rs", "link_devices_update_now"),
    identity("tauri_cmds/link.rs", "link_invites_create"),
    identity("tauri_cmds/link.rs", "link_invites_revoke"),
    identity("tauri_cmds/link.rs", "link_logins_revoke"),
    identity("tauri_cmds/link.rs", "users_revoke_link"),
    identity("tauri_cmds/number_templates.rs", "number_template_contexts_set"),
    identity("tauri_cmds/number_templates.rs", "number_templates_create"),
    identity("tauri_cmds/number_templates.rs", "number_templates_delete"),
    identity("tauri_cmds/number_templates.rs", "number_templates_update_mask"),
    identity("tauri_cmds/places.rs", "places_archive"),
    identity("tauri_cmds/places.rs", "places_create"),
    identity("tauri_cmds/places.rs", "places_delete"),
    identity("tauri_cmds/places.rs", "places_move"),
    identity("tauri_cmds/places.rs", "places_move_subtree_contents"),
    identity("tauri_cmds/places.rs", "places_rename"),
    identity("tauri_cmds/places.rs", "places_set_path_variant"),
    identity("tauri_cmds/places.rs", "places_unarchive"),
    identity("tauri_cmds/printers.rs", "printers_acknowledge_alert"),
    identity("tauri_cmds/printers.rs", "printers_admit"),
    identity("tauri_cmds/repairs.rs", "repairs_accept"),
    identity("tauri_cmds/repairs.rs", "repairs_assign_device"),
    identity("tauri_cmds/repairs.rs", "repairs_cancel_by_author"),
    identity("tauri_cmds/repairs.rs", "repairs_cancel_repair"),
    identity("tauri_cmds/repairs.rs", "repairs_complete"),
    identity("tauri_cmds/repairs.rs", "repairs_create"),
    identity("tauri_cmds/repairs.rs", "repairs_link_scans"),
    identity("tauri_cmds/repairs.rs", "repairs_merge_into_open"),
    identity("tauri_cmds/repairs.rs", "repairs_move_to_storage"),
    identity("tauri_cmds/repairs.rs", "repairs_receive"),
    identity("tauri_cmds/repairs.rs", "repairs_reject"),
    identity("tauri_cmds/repairs.rs", "repairs_send"),
    identity("tauri_cmds/request_chat.rs", "request_chat_events_read"),
    identity("tauri_cmds/request_chat.rs", "request_chat_mute"),
    identity("tauri_cmds/requests.rs", "requests_approve_ad_register"),
    identity("tauri_cmds/requests.rs", "requests_cancel"),
    identity("tauri_cmds/requests.rs", "requests_create"),
    identity("tauri_cmds/requests.rs", "requests_delete"),
    identity("tauri_cmds/requests.rs", "requests_transition"),
    identity("tauri_cmds/settings_org.rs", "settings_remove_org_logo"),
    identity("tauri_cmds/settings_org.rs", "settings_save_backup_config"),
    identity("tauri_cmds/settings_org.rs", "settings_save_org_fields"),
    identity("tauri_cmds/settings_org.rs", "settings_save_org_logo"),
    identity("tauri_cmds/settings_org.rs", "settings_set_avatars"),
    identity("tauri_cmds/settings_org.rs", "settings_set_low_stock_basis"),
    identity("tauri_cmds/settings_org.rs", "settings_set_low_stock_threshold"),
    identity("tauri_cmds/settings_org.rs", "settings_set_place_path_defaults"),
    identity("tauri_cmds/users.rs", "build_users_change_password_tauri"),
    identity("tauri_cmds/users.rs", "build_users_create_tauri"),
    identity("tauri_cmds/users.rs", "build_users_delete_tauri"),
    identity("tauri_cmds/users.rs", "build_users_update_tauri"),
];

// ---------------------------------------------------------------------------
// Правила
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Rule {
    /// R1: замыкание без транзакции без строки `SINGLE_WRITES`.
    SingleMissing,
    /// R1: числа SQL-вызовов или передач соединения разошлись со строкой.
    SingleMismatch,
    /// R1: SQL-вызов в цикле внутри замыкания без транзакции.
    LoopWithoutTx,
    /// R2: несколько точек записи или запись в цикле без строки `MULTI_WRITES`.
    MultiMissing,
    /// R2: число точек записи или признак цикла разошлись со строкой.
    MultiMismatch,
    /// R3: строка реестра без нарушения в коде.
    Stale,
    /// R3: писатель под другим именем.
    Alias,
    /// R4: обращение к соединению вне транзакции в замыкании с транзакцией.
    OutsideTx,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Violation {
    rule: Rule,
    file: String,
    func: String,
    detail: String,
}

fn violations(a: &Analysis) -> Vec<Violation> {
    let mut out = Vec::new();
    let mut push = |rule, file: &str, func: &str, detail: String| {
        out.push(Violation {
            rule,
            file: file.to_string(),
            func: func.to_string(),
            detail,
        })
    };
    for ((file, func), f) in &a.facts {
        let (file, func) = (file.as_str(), func.as_str());
        if let Some((sql, calls)) = f.single {
            match SINGLE_WRITES
                .iter()
                .find(|r| r.file == file && r.func == func)
            {
                None => push(
                    Rule::SingleMissing,
                    file,
                    func,
                    format!("замыкание без transaction(): sql={sql}, conn_calls={calls}"),
                ),
                Some(r) if (r.sql, r.conn_calls) != (sql, calls) => push(
                    Rule::SingleMismatch,
                    file,
                    func,
                    format!(
                        "в реестре sql={}, conn_calls={}; в коде sql={sql}, conn_calls={calls}",
                        r.sql, r.conn_calls
                    ),
                ),
                Some(_) => {}
            }
        }
        if f.loop_without_tx {
            push(
                Rule::LoopWithoutTx,
                file,
                func,
                "SQL в цикле без транзакции".into(),
            );
        }
        if let Some((points, looped)) = f.multi {
            match MULTI_WRITES
                .iter()
                .find(|r| r.file == file && r.func == func)
            {
                None => push(
                    Rule::MultiMissing,
                    file,
                    func,
                    format!("точек записи {points}, в цикле: {looped}"),
                ),
                Some(r) if (r.points, r.looped) != (points, looped) => push(
                    Rule::MultiMismatch,
                    file,
                    func,
                    format!(
                        "в реестре точек {} (цикл: {}), в коде {points} (цикл: {looped})",
                        r.points, r.looped
                    ),
                ),
                Some(_) => {}
            }
        }
        if !f.outside.is_empty() {
            push(Rule::OutsideTx, file, func, f.outside.join(", "));
        }
    }
    let has = |file: &str, func: &str| a.facts.get(&(file.to_string(), func.to_string()));
    for r in SINGLE_WRITES {
        if has(r.file, r.func).is_none_or(|f| f.single.is_none()) {
            push(Rule::Stale, r.file, r.func, "строка SINGLE_WRITES".into());
        }
    }
    for r in MULTI_WRITES {
        if has(r.file, r.func).is_none_or(|f| f.multi.is_none()) {
            push(Rule::Stale, r.file, r.func, "строка MULTI_WRITES".into());
        }
    }
    for alias in &a.aliases {
        push(Rule::Alias, alias, "", "алиас писателя".into());
    }
    out
}
/// Методы параметра замыкания, допустимые вне транзакции: только чтения.
const READ_METHODS: &[&str] = &[
    "query_row",
    "query_map",
    "query",
    "prepare",
    "prepare_cached",
];
/// Помощники, которым `conn` разрешено передать вне транзакции. Список
/// проверяется тестом `tx_atomicity_read_calls_are_read_only`.
const READ_CALLS: &[&str] = &[
    "build_card",
    "find_by_client_id_on",
    "find_by_client_request_id_on",
];

// ---------------------------------------------------------------------------
// Тесты
// ---------------------------------------------------------------------------

/// Нижние границы: столько замыканий писателя и файлов было при заведении гейта.
/// Сканер, переставший находить код, обязан краснеть, а не молча проходить.
const MIN_CLOSURES: usize = 179;
const MIN_WITH_TX: usize = 145;
const MIN_FILES: usize = 150;

#[test]
fn tx_atomicity_sources_match_registry() {
    let found = violations(&analyze(&load_sources()));
    assert!(
        found.is_empty(),
        "неатомарные места или расхождение с реестром (DBT-02). Несколько записей одной \
         операции объединяйте в одну транзакцию; освобождение — только строка реестра:\n{found:#?}"
    );
}

#[test]
fn tx_atomicity_scan_is_not_empty() {
    let a = analyze(&load_sources());
    assert!(a.files >= MIN_FILES, "файлов просмотрено: {}", a.files);
    assert!(a.closures >= MIN_CLOSURES, "замыканий: {}", a.closures);
    assert!(a.with_tx >= MIN_WITH_TX, "с транзакцией: {}", a.with_tx);
}

#[test]
fn tx_atomicity_registry_shape() {
    let stub = re(r"(?i)\b(?:todo|tbd)\b|\bn/a\b");
    let check = |file: &str, func: &str, reason: &str| {
        assert!(
            reason.chars().count() >= 40,
            "{file}::{func}: причина короче 40 символов"
        );
        assert!(!stub.is_match(reason), "{file}::{func}: заглушка в причине");
    };
    let mut seen = BTreeSet::new();
    for r in SINGLE_WRITES {
        check(r.file, r.func, r.reason);
        assert!(
            seen.insert((r.file, r.func)),
            "дубль {}::{}",
            r.file,
            r.func
        );
    }
    let mut seen = BTreeSet::new();
    for r in MULTI_WRITES {
        check(r.file, r.func, r.reason);
        assert!(
            seen.insert((r.file, r.func)),
            "дубль {}::{}",
            r.file,
            r.func
        );
        assert!(
            r.points >= 2 || r.looped,
            "{}::{}: освобождать нечего",
            r.file,
            r.func
        );
        if r.kind == Kind::Exclusive {
            assert!(!r.looped, "{}::{}: цикл не бывает веткой", r.file, r.func);
        }
    }
}

#[test]
fn tx_atomicity_read_calls_are_read_only() {
    let mut sources = load_sources();
    let infra = Path::new(env!("CARGO_MANIFEST_DIR")).join("../trackly-infra/src/repos");
    for entry in std::fs::read_dir(infra).expect("read_dir repos") {
        let path = entry.expect("entry").path();
        if path.extension().is_some_and(|e| e == "rs") {
            let src = std::fs::read_to_string(&path).expect("read repo");
            sources.push((path.to_string_lossy().into_owned(), src));
        }
    }
    let write = re(r"\b(?:INSERT|UPDATE|DELETE|REPLACE)\b|\.\s*execute(?:_batch)?\s*\(");
    for name in READ_CALLS {
        let mut definitions = 0;
        for (rel, src) in &sources {
            let p = prepare(src);
            for f in parse_fns(&p).iter().filter(|f| f.name == *name) {
                definitions += 1;
                assert!(
                    !write.is_match(&p.plain[f.body.0..=f.body.1]),
                    "{rel}::{name} пишет в БД: уберите из READ_CALLS"
                );
            }
        }
        assert!(definitions > 0, "{name}: определение не найдено");
    }
}

// ---------------------------------------------------------------------------
// Мутации реального исходника (в памяти)
// ---------------------------------------------------------------------------

/// Заменить `anchor` внутри функции `func` файла `file`. Якорь обязан
/// встречаться в этой функции ровно один раз, а имя функции — один раз в файле.
fn mutate(
    sources: &mut [(String, String)],
    file: &str,
    func: &str,
    anchor: &str,
    replacement: &str,
) {
    let src = &mut sources
        .iter_mut()
        .find(|(rel, _)| rel == file)
        .unwrap_or_else(|| panic!("нет файла {file}"))
        .1;
    let p = prepare(src);
    let found: Vec<_> = parse_fns(&p)
        .into_iter()
        .filter(|f| f.name == func)
        .collect();
    assert_eq!(found.len(), 1, "{file}::{func}: функция не уникальна");
    let (open, close) = found[0].body;
    let body = &src[open..=close];
    assert_eq!(
        body.matches(anchor).count(),
        1,
        "{file}::{func}: якорь не уникален: {anchor}"
    );
    let mutated = body.replacen(anchor, replacement, 1);
    assert_ne!(body, mutated, "мутация ничего не изменила");
    src.replace_range(open..=close, &mutated);
}

/// На исходном тексте нарушения (`rule`, функция) нет, после мутаций — есть.
fn assert_caught(file: &str, func: &str, edits: &[(&str, &str)], rule: Rule) {
    let hit = |v: &Violation| v.rule == rule && v.file == file && v.func == func;
    let mut sources = load_sources();
    assert!(
        !violations(&analyze(&sources)).iter().any(hit),
        "нарушение есть ещё до мутации"
    );
    for (anchor, replacement) in edits {
        mutate(&mut sources, file, func, anchor, replacement);
    }
    let after = violations(&analyze(&sources));
    assert!(
        after.iter().any(hit),
        "гейт не заметил мутацию {file}::{func} ({rule:?}): {after:#?}"
    );
}

const BACKUP: &str = "services/backup_service.rs";
const AUTH: &str = "services/auth.rs";
const OPEN_TX: &str = "let tx = conn.transaction().map_err(map_rusqlite)?;";
const WRITER: &str = "self.writer";

#[test]
fn tx_atomicity_mutation_m1_transaction_removed() {
    assert_caught(
        BACKUP,
        "set_config",
        &[(OPEN_TX, "let tx = conn;")],
        Rule::SingleMissing,
    );
}

#[test]
fn tx_atomicity_mutation_m2_second_writer_execute() {
    assert_caught(
        AUTH,
        "change_password",
        &[(
            WRITER,
            "self.writer.execute(move |conn| drop_sessions(conn)).await?;\n        self.writer",
        )],
        Rule::MultiMissing,
    );
}

#[test]
fn tx_atomicity_mutation_m3_write_in_loop() {
    // Одной правкой: незакрытая скобка между двумя правками сдвинула бы тело функции.
    let statement = r#"        self.writer
            .execute(move |conn| {
                conn.execute(
                    "UPDATE users SET password_hash = ?1, updated_at_utc = ?2, version = version + 1 \
                     WHERE id = ?3 AND deleted_at_utc IS NULL",
                    rusqlite::params![new_hash, now, user_id],
                )
                .map(|_| ())
                .map_err(map_rusqlite)
            })
            .await"#;
    let looped = format!("for _ in 0..2 {{\n{statement}?;\n        }}");
    assert_caught(
        AUTH,
        "change_password",
        &[(statement, looped.as_str())],
        Rule::MultiMissing,
    );
}

#[test]
fn tx_atomicity_mutation_m4_write_added_to_single_write() {
    assert_caught(
        AUTH,
        "change_password",
        &[(
            ".execute(move |conn| {",
            ".execute(move |conn| {\n                conn.execute(\"DELETE FROM sessions\", [])?;",
        )],
        Rule::SingleMismatch,
    );
}

#[test]
fn tx_atomicity_mutation_m5_write_moved_after_commit() {
    assert_caught(
        BACKUP,
        "set_config",
        &[(
            "tx.commit().map_err(map_rusqlite)",
            "tx.commit().map_err(map_rusqlite)?;\n                upsert_setting(conn, \"backup_folder\", \"x\", now)",
        )],
        Rule::OutsideTx,
    );
}

#[test]
fn tx_atomicity_mutation_m6_write_through_other_service() {
    assert_caught(
        AUTH,
        "reset_password",
        &[(WRITER, "self.link.logout(1).await?;\n        self.writer")],
        Rule::MultiMissing,
    );
}

/// M7: прежняя форма `PlaceService::create` — запись до открытия транзакции.
#[test]
fn tx_atomicity_mutation_m7_write_before_transaction() {
    assert_caught(
        "services/place_service.rs",
        "create",
        &[
            (OPEN_TX, ""),
            ("repo.create_place_in_tx(&tx,", "repo.create(conn,"),
            (
                "audit_repo.insert(",
                "let tx = conn.transaction().map_err(map_rusqlite)?;\n                audit_repo.insert(",
            ),
        ],
        Rule::OutsideTx,
    );
}

#[test]
fn tx_atomicity_mutation_m8_extra_write_in_exempted_function() {
    assert_caught(
        "services/im_moderation_service.rs",
        "mode_set",
        &[(
            "self.mode_get(caller, key).await",
            "self.mode_enable(caller, key.clone()).await?;\n        self.mode_get(caller, key).await",
        )],
        Rule::MultiMismatch,
    );
}

#[test]
fn tx_atomicity_mutation_m9_transaction_split_in_two() {
    assert_caught(
        BACKUP,
        "set_config",
        &[(
            "if let Some(schedule) = patch.schedule {",
            "tx.commit().map_err(map_rusqlite)?;\n                let tx = conn.transaction().map_err(map_rusqlite)?;\n                if let Some(schedule) = patch.schedule {",
        )],
        Rule::MultiMissing,
    );
}
