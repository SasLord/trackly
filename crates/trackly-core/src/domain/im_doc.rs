//! Серверная схема документа сообщения чата (RTE-09, D-17..D-21).
//!
//! Принцип D-17: документ либо целиком соответствует разрешённой схеме, либо
//! отклоняется целиком — ничего не «вычищается». Валидатор возвращает КАНОНИЧЕСКИЙ
//! JSON, собранный из уже проверенного `Value` (дубли ключей схлопнуты, последнее
//! значение побеждает — как в JS `JSON.parse`), и серверную проекцию `plain_text`.
//! Клиентской строке и клиентскому `body_text` не доверяем.
//!
//! JS-зеркало (`ui/src/lib/chat/docSchema.ts`) сверяется с той же фикстурой
//! `scripts/fixtures/chat-doc/cases.json`.
//!
//! Чистая функция, без ввода-вывода (FOUND-01).

use serde_json::{Map, Value};

use super::im::IM_MAX_TEXT_CHARS;
use super::im_link::is_allowed_href;
use crate::error::AppError;

/// Потолок сырого JSON в байтах; проверяется ДО парсинга (D-21).
pub const MAX_RAW_BYTES: usize = 262_144;
/// Глубина дерева: `doc` = 1 (D-21).
pub const MAX_DEPTH: usize = 12;
/// Число узлов (включая `doc` и text-узлы; метки не считаются) (D-21).
pub const MAX_NODES: usize = 5_000;
/// Меток на одном text-узле.
pub const MAX_MARKS_PER_TEXT: usize = 8;
/// Упоминаний в документе.
pub const MAX_MENTIONS: usize = 100;
/// Уникальных вложений (image + attachment) в документе (D-02).
pub const MAX_MEDIA: usize = 10;
/// Потолок медиа-узлов (с учётом повторов image одного вложения): повтор
/// разрешён, но каждый узел — запрос превью у каждого читателя (защита от DoS).
pub const MAX_MEDIA_NODES: usize = 50;
/// Знаков в подписи упоминания.
pub const MAX_LABEL_CHARS: usize = 100;
/// Знаков в эмодзи-последовательности.
pub const MAX_EMOJI_CHARS: usize = 16;
/// Максимальный отступ.
pub const MAX_INDENT: i64 = 4;
/// Столбцов в таблице (D-06, D-24).
pub const MAX_TABLE_COLS: usize = 20;
/// Строк в таблице (D-06, D-24).
pub const MAX_TABLE_ROWS: usize = 100;
/// Ячеек на сообщение: площадь сеток (строки на столбцы после раскладки), а не число
/// узлов ячеек (D-06, D-24).
pub const MAX_TABLE_CELLS: usize = 500;
/// Таблиц в сообщении (D-06, D-24).
pub const MAX_TABLES: usize = 5;
/// Знаков в названии языка блока кода.
const MAX_LANG_CHARS: usize = 20;
/// Предел безопасного целого JS (`Number.MAX_SAFE_INTEGER`).
const MAX_SAFE_INT: i64 = 9_007_199_254_740_991;

/// Тип упоминания.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MentionKind {
    /// Конкретный пользователь.
    User(i64),
    /// «@все».
    All,
}

/// Упоминание, извлечённое из документа.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mention {
    /// Кого упомянули.
    pub kind: MentionKind,
    /// Подпись как в документе.
    pub label: String,
}

/// Проверенный документ.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidDoc {
    /// Канонический JSON (из проверенного `Value`).
    pub canonical_json: String,
    /// Серверная проекция в обычный текст (для `body_text` и поиска).
    pub plain_text: String,
    /// Упоминания в порядке появления.
    pub mentions: Vec<Mention>,
    /// `attachmentId` медиа-узлов в порядке появления (для привязки вложений, WR-03).
    pub attachment_ids: Vec<i64>,
}

/// Отказ валидации документа.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocError {
    /// Короткий машинный код причины.
    pub code: &'static str,
    /// Сообщение для разработчика/журнала.
    pub message: String,
}

impl std::fmt::Display for DocError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for DocError {}

impl From<DocError> for AppError {
    fn from(e: DocError) -> Self {
        AppError::Validation {
            field: "doc".to_owned(),
            message: e.to_string(),
        }
    }
}

fn err<T>(code: &'static str, message: impl Into<String>) -> Result<T, DocError> {
    Err(DocError {
        code,
        message: message.into(),
    })
}

/// Есть ли в каноническом документе таблица. Таблица допустима только прямым ребёнком `doc`
/// (это держит [`validate_doc`]), поэтому глубже не ищем. Нечитаемый документ — `false`.
pub fn has_table(body_json: &str) -> bool {
    serde_json::from_str::<Value>(body_json)
        .ok()
        .and_then(|v| {
            let nodes = v.get("doc")?.get("content")?.as_array()?;
            Some(
                nodes
                    .iter()
                    .any(|n| n.get("type").and_then(Value::as_str) == Some("table")),
            )
        })
        .unwrap_or(false)
}

/// Целое по правилам JS `Number.isSafeInteger`: 1, 1.0 и 1e0 — целые.
fn as_int(v: &Value) -> Option<i64> {
    let n = v.as_number()?;
    let i = if let Some(i) = n.as_i64() {
        i
    } else {
        let f = n.as_f64()?;
        if f.fract() != 0.0 || f.abs() > MAX_SAFE_INT as f64 {
            return None;
        }
        f as i64
    };
    (i.abs() <= MAX_SAFE_INT).then_some(i)
}

/// Управляющий символ, недопустимый в тексте (табуляция и перевод строки разрешены).
fn is_bad_text_ctrl(c: char) -> bool {
    let u = c as u32;
    (u <= 0x1F && u != 0x09 && u != 0x0A) || u == 0x7F
}

/// Невидимые и bidi-управляющие символы, позволяющие подменить видимое имя (WR-04).
///
/// U+200D (ZWJ) НЕ входит: он нужен составным эмодзи (семья, профессии); его контекстно
/// проверяет [`contains_spoofing`]. JS-зеркало `isSpoofingCp` обязано держать тот же перечень.
pub fn is_spoofing_char(c: char) -> bool {
    matches!(
        c as u32,
        0x061C
            | 0x200B
            | 0x200C
            | 0x200E
            | 0x200F
            | 0x202A..=0x202E
            | 0x2060..=0x2064
            | 0x2066..=0x2069
            | 0xFEFF
    )
}

/// Невидимые «пустые» символы, не входящие в [`is_spoofing_char`] (GWR-04): хангыль-филлеры,
/// монгольский разделитель гласных, устаревшие форматирующие U+206A..U+206F, мягкий перенос.
/// Набор для названия комнаты (`im.rs`) намеренно отдельный и не меняется.
#[must_use]
pub fn is_hidden_text_char(c: char) -> bool {
    matches!(
        c as u32,
        0x3164 | 0x115F | 0x1160 | 0xFFA0 | 0x180E | 0x206A..=0x206F | 0x00AD
    )
}

/// Пиктограмма для контекстной проверки ZWJ. Таблица общая для Rust, JS-зеркала
/// (`isPictographicCp`) и фикстуры.
fn is_pictographic(c: char) -> bool {
    matches!(
        c as u32,
        0x1F000..=0x1FAFF
            | 0x2190..=0x2BFF
            | 0x00A9
            | 0x00AE
            | 0x203C
            | 0x2049
            | 0x2122
            | 0x2139
            | 0x3030
            | 0x303D
            | 0x3297
            | 0x3299
    )
}

const ZWJ: char = '\u{200D}';
const VS16: char = '\u{FE0F}';

/// Индексы ZWJ, которые НЕ стоят между двумя пиктограммами (U+FE0F пропускается).
fn bad_zwj_flags(chars: &[char]) -> Vec<bool> {
    chars
        .iter()
        .enumerate()
        .map(|(i, &c)| {
            if c != ZWJ {
                return false;
            }
            let prev = chars[..i].iter().rev().find(|&&x| x != VS16);
            let next = chars[i + 1..].iter().find(|&&x| x != VS16);
            !(prev.is_some_and(|&p| is_pictographic(p))
                && next.is_some_and(|&n| is_pictographic(n)))
        })
        .collect()
}

/// Есть ли в тексте невидимые/bidi-символы или ZWJ вне пары пиктограмм (GWR-04).
#[must_use]
pub fn contains_spoofing(s: &str) -> bool {
    let chars: Vec<char> = s.chars().collect();
    if chars
        .iter()
        .any(|&c| is_spoofing_char(c) || is_hidden_text_char(c))
    {
        return true;
    }
    bad_zwj_flags(&chars).into_iter().any(|b| b)
}

/// Удалить из текста всё, что [`contains_spoofing`] считает подменой.
#[must_use]
pub fn strip_spoofing(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    let bad = bad_zwj_flags(&chars);
    chars
        .iter()
        .zip(bad)
        .filter(|&(&c, b)| !b && !is_spoofing_char(c) && !is_hidden_text_char(c))
        .map(|(&c, _)| c)
        .collect()
}

fn check_text(s: &str, what: &str) -> Result<(), DocError> {
    if s.chars().any(is_bad_text_ctrl) || contains_spoofing(s) {
        return err(
            "control_char",
            format!("{what}: управляющий или невидимый символ"),
        );
    }
    Ok(())
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Doc,
    Paragraph,
    Heading,
    Blockquote,
    BulletList,
    OrderedList,
    ListItem,
    CodeBlock,
    HardBreak,
    Text,
    Mention,
    Emoji,
    Image,
    Attachment,
    Table,
    TableRow,
    TableCell,
    TableHeader,
}

impl Kind {
    fn parse(t: &str) -> Option<Kind> {
        Some(match t {
            "doc" => Kind::Doc,
            "paragraph" => Kind::Paragraph,
            "heading" => Kind::Heading,
            "blockquote" => Kind::Blockquote,
            "bulletList" => Kind::BulletList,
            "orderedList" => Kind::OrderedList,
            "listItem" => Kind::ListItem,
            "codeBlock" => Kind::CodeBlock,
            "hardBreak" => Kind::HardBreak,
            "text" => Kind::Text,
            "mention" => Kind::Mention,
            "emoji" => Kind::Emoji,
            "image" => Kind::Image,
            "attachment" => Kind::Attachment,
            "table" => Kind::Table,
            "tableRow" => Kind::TableRow,
            "tableCell" => Kind::TableCell,
            "tableHeader" => Kind::TableHeader,
            _ => return None,
        })
    }

    /// Допустим ли узел как блок (ребёнок doc/blockquote/listItem).
    fn is_block(self) -> bool {
        matches!(
            self,
            Kind::Paragraph
                | Kind::Heading
                | Kind::Blockquote
                | Kind::BulletList
                | Kind::OrderedList
                | Kind::CodeBlock
                | Kind::Image
                | Kind::Attachment
        )
    }

    /// Допустим ли узел как inline (ребёнок paragraph/heading).
    fn is_inline(self) -> bool {
        matches!(
            self,
            Kind::Text
                | Kind::HardBreak
                | Kind::Mention
                | Kind::Emoji
                | Kind::Image
                | Kind::Attachment
        )
    }
}

struct Ctx {
    nodes: usize,
    mentions: Vec<Mention>,
    has_media: bool,
    attachment_ids: Vec<i64>,
    /// Вид первого появления каждого id (параллельно `attachment_ids`).
    attachment_kinds: Vec<Kind>,
    media_nodes: usize,
    tables: usize,
    /// Суммарная площадь сеток всех таблиц.
    table_cells: usize,
}

/// Ключи узла: только эти.
const NODE_KEYS: [&str; 5] = ["type", "attrs", "content", "marks", "text"];

/// Проверить `attrs`: объект (или отсутствует), только разрешённые ключи.
/// Возвращает карту без `null`-значений (null трактуется как отсутствие).
fn attrs_of<'a>(
    obj: &'a Map<String, Value>,
    allowed: &[&str],
) -> Result<Vec<(&'a str, &'a Value)>, DocError> {
    let Some(a) = obj.get("attrs") else {
        return Ok(Vec::new());
    };
    let Some(map) = a.as_object() else {
        return err("attrs_type", "attrs должен быть объектом");
    };
    let mut out = Vec::new();
    for (k, v) in map {
        if !allowed.contains(&k.as_str()) {
            return err("unknown_attr", format!("неизвестный атрибут {k}"));
        }
        if !v.is_null() {
            out.push((k.as_str(), v));
        }
    }
    Ok(out)
}

fn attr<'a>(list: &[(&str, &'a Value)], name: &str) -> Option<&'a Value> {
    list.iter().find(|(k, _)| *k == name).map(|(_, v)| *v)
}

fn check_align_indent(list: &[(&str, &Value)]) -> Result<(), DocError> {
    if let Some(v) = attr(list, "textAlign") {
        match v.as_str() {
            Some("left" | "center" | "right") => {}
            _ => return err("bad_align", "textAlign вне left/center/right"),
        }
    }
    if let Some(v) = attr(list, "indent") {
        match as_int(v) {
            Some(i) if (0..=MAX_INDENT).contains(&i) => {}
            _ => return err("bad_indent", "indent вне 0..4"),
        }
    }
    Ok(())
}

fn positive_id(v: &Value, what: &str) -> Result<i64, DocError> {
    match as_int(v) {
        Some(i) if i > 0 => Ok(i),
        _ => err("bad_id", format!("{what}: нужно целое > 0")),
    }
}

fn validate_marks(obj: &Map<String, Value>) -> Result<(), DocError> {
    let Some(marks) = obj.get("marks") else {
        return Ok(());
    };
    let Some(arr) = marks.as_array() else {
        return err("marks_type", "marks должен быть массивом");
    };
    if arr.len() > MAX_MARKS_PER_TEXT {
        return err("too_many_marks", "слишком много меток");
    }
    let mut seen: Vec<&str> = Vec::new();
    for m in arr {
        let Some(mo) = m.as_object() else {
            return err("mark_type", "метка должна быть объектом");
        };
        if mo.keys().any(|k| k != "type" && k != "attrs") {
            return err("mark_key", "лишний ключ метки");
        }
        let Some(t) = mo.get("type").and_then(Value::as_str) else {
            return err("mark_type", "у метки нет type");
        };
        if seen.contains(&t) {
            return err("mark_dup", format!("повтор метки {t}"));
        }
        match t {
            "bold" | "italic" | "underline" | "strike" | "subscript" | "superscript" | "code" => {
                // Атрибутов нет: attrs отсутствует либо пустой объект.
                if let Some(a) = mo.get("attrs") {
                    match a.as_object() {
                        Some(o) if o.is_empty() => {}
                        _ => return err("mark_attrs", format!("метка {t} без атрибутов")),
                    }
                }
            }
            "link" => {
                let Some(a) = mo.get("attrs").and_then(Value::as_object) else {
                    return err("link_attrs", "у link нет attrs");
                };
                if a.len() != 1 {
                    return err("link_attrs", "у link единственный атрибут href");
                }
                match a.get("href").and_then(Value::as_str) {
                    Some(h) if is_allowed_href(h) => {}
                    _ => return err("bad_href", "ссылка не по грамматике D-19"),
                }
            }
            other => return err("unknown_mark", format!("неизвестная метка {other}")),
        }
        seen.push(t);
    }
    if seen.contains(&"subscript") && seen.contains(&"superscript") {
        return err("mark_conflict", "subscript и superscript вместе");
    }
    Ok(())
}

fn is_valid_language(s: &str) -> bool {
    s.chars().count() <= MAX_LANG_CHARS
        && s.chars()
            .all(|c| matches!(c, 'a'..='z' | '0'..='9' | '+' | '#' | '.' | '-'))
}

/// `colspan`/`rowspan` уже проверенной ячейки; отсутствие и `null` = 1.
fn span_of(cell: &Value, key: &str) -> usize {
    cell.get("attrs")
        .and_then(|a| a.get(key))
        .and_then(as_int)
        .and_then(|i| usize::try_from(i).ok())
        .unwrap_or(1)
}

/// Проверить, что строки таблицы складываются в полный прямоугольник без наложений, и
/// учесть его площадь в `ctx.table_cells`. Занятость — битовые маски фиксированного
/// размера: память не зависит от присланных `colspan`/`rowspan` (T-54-01).
///
/// Вызывается после обхода детей: число строк (1..=[`MAX_TABLE_ROWS`]) и диапазоны span
/// уже проверены.
fn check_grid(rows: &[Value], ctx: &mut Ctx) -> Result<(), DocError> {
    let mut occupied = [0u32; MAX_TABLE_ROWS];
    for (r, row) in rows.iter().enumerate() {
        let cells = row.get("content").and_then(Value::as_array);
        let mut c = 0usize;
        for cell in cells.into_iter().flatten() {
            let (cs, rs) = (span_of(cell, "colspan"), span_of(cell, "rowspan"));
            while c < MAX_TABLE_COLS && occupied[r] & (1 << c) != 0 {
                c += 1;
            }
            if c + cs > MAX_TABLE_COLS {
                return err("table_too_wide", "в таблице больше 20 столбцов");
            }
            if r + rs > rows.len() {
                return err("table_rowspan", "rowspan выходит за последнюю строку");
            }
            let mask = ((1u32 << cs) - 1) << c;
            for slot in &mut occupied[r..r + rs] {
                if *slot & mask != 0 {
                    return err("table_overlap", "ячейки таблицы накладываются");
                }
                *slot |= mask;
            }
            c += cs;
        }
    }
    let full = occupied[0];
    if full == 0 || full & (full + 1) != 0 || occupied[..rows.len()].iter().any(|&m| m != full) {
        return err("table_ragged", "таблица не прямоугольная");
    }
    let area = (full.count_ones() as usize).checked_mul(rows.len());
    ctx.table_cells = match area.and_then(|a| ctx.table_cells.checked_add(a)) {
        Some(total) if total <= MAX_TABLE_CELLS => total,
        _ => return err("table_too_many_cells", "больше 500 ячеек в сообщении"),
    };
    Ok(())
}

/// Обойти узел; вернуть проекцию в обычный текст. `in_cell` — узел внутри ячейки таблицы.
fn walk(v: &Value, depth: usize, in_cell: bool, ctx: &mut Ctx) -> Result<(Kind, String), DocError> {
    if depth > MAX_DEPTH {
        return err("too_deep", "превышена глубина документа");
    }
    ctx.nodes += 1;
    if ctx.nodes > MAX_NODES {
        return err("too_many_nodes", "превышено число узлов");
    }
    let Some(obj) = v.as_object() else {
        return err("node_type", "узел должен быть объектом");
    };
    if obj.keys().any(|k| !NODE_KEYS.contains(&k.as_str())) {
        return err("node_key", "лишний ключ узла");
    }
    let Some(type_name) = obj.get("type").and_then(Value::as_str) else {
        return err("node_type", "у узла нет type");
    };
    let Some(kind) = Kind::parse(type_name) else {
        return err("unknown_node", format!("неизвестный узел {type_name}"));
    };
    if kind != Kind::Text && (obj.contains_key("text") || obj.contains_key("marks")) {
        return err("node_key", "text/marks только у text-узла");
    }
    // Запрет действует на всё поддерево ячейки, а не только на её прямых детей.
    if in_cell
        && matches!(
            kind,
            Kind::Heading | Kind::Blockquote | Kind::CodeBlock | Kind::Table | Kind::Attachment
        )
    {
        return err("bad_child", format!("узел {type_name} недопустим в ячейке"));
    }

    let allowed_attrs: &[&str] = match kind {
        Kind::Paragraph => &["textAlign", "indent"],
        Kind::Heading => &["level", "textAlign", "indent"],
        Kind::OrderedList => &["start"],
        Kind::CodeBlock => &["language"],
        Kind::Mention => &["kind", "userId", "label"],
        Kind::Emoji => &["char"],
        Kind::Image | Kind::Attachment => &["attachmentId"],
        Kind::TableCell | Kind::TableHeader => &["colspan", "rowspan"],
        _ => &[],
    };
    let attrs = attrs_of(obj, allowed_attrs)?;

    // Дети: контейнеры берут массив, листья `content` иметь не могут.
    let is_leaf = matches!(
        kind,
        Kind::HardBreak | Kind::Text | Kind::Mention | Kind::Emoji | Kind::Image | Kind::Attachment
    );
    if is_leaf && obj.contains_key("content") {
        return err("leaf_content", "у листового узла нет content");
    }
    let children: &[Value] = if is_leaf {
        &[]
    } else {
        match obj.get("content") {
            None => &[],
            Some(Value::Array(a)) => a.as_slice(),
            Some(_) => return err("content_type", "content должен быть массивом"),
        }
    };

    match kind {
        Kind::Doc => {
            if depth != 1 {
                return err("doc_nested", "doc только в корне");
            }
        }
        Kind::Paragraph => check_align_indent(&attrs)?,
        Kind::Heading => {
            check_align_indent(&attrs)?;
            match attr(&attrs, "level").and_then(as_int) {
                Some(l) if (1..=6).contains(&l) => {}
                _ => return err("bad_level", "level вне 1..6"),
            }
        }
        Kind::OrderedList => {
            if let Some(v) = attr(&attrs, "start") {
                match as_int(v) {
                    Some(s) if s >= 1 => {}
                    _ => return err("bad_start", "start должен быть >= 1"),
                }
            }
        }
        Kind::CodeBlock => {
            if let Some(v) = attr(&attrs, "language") {
                match v.as_str() {
                    Some(s) if is_valid_language(s) => {}
                    _ => return err("bad_language", "language вне допустимого набора"),
                }
            }
        }
        Kind::Mention => {
            let label = match attr(&attrs, "label").and_then(Value::as_str) {
                Some(l) if l.chars().count() <= MAX_LABEL_CHARS => l,
                _ => return err("bad_label", "label обязателен, до 100 знаков"),
            };
            check_text(label, "label")?;
            let mk = match attr(&attrs, "kind").and_then(Value::as_str) {
                Some("all") => {
                    if attr(&attrs, "userId").is_some() {
                        return err("mention_all_id", "у @все нет userId");
                    }
                    MentionKind::All
                }
                Some("user") => match attr(&attrs, "userId") {
                    Some(id) => MentionKind::User(positive_id(id, "userId")?),
                    None => return err("mention_user_id", "у user нужен userId"),
                },
                _ => return err("bad_mention_kind", "kind: user или all"),
            };
            if ctx.mentions.len() >= MAX_MENTIONS {
                return err("too_many_mentions", "слишком много упоминаний");
            }
            ctx.mentions.push(Mention {
                kind: mk,
                label: label.to_owned(),
            });
            return Ok((kind, format!("@{label}")));
        }
        Kind::Emoji => {
            let ch = match attr(&attrs, "char").and_then(Value::as_str) {
                Some(c) if !c.is_empty() && c.chars().count() <= MAX_EMOJI_CHARS => c,
                _ => return err("bad_emoji", "char обязателен, до 16 знаков"),
            };
            if ch.chars().any(|c| {
                matches!(c, '<' | '>' | '&' | '"' | '\'') || (c as u32) < 0x20 || c as u32 == 0x7F
            }) || contains_spoofing(ch)
            {
                return err("bad_emoji", "недопустимый символ в эмодзи");
            }
            return Ok((kind, ch.to_owned()));
        }
        Kind::Image | Kind::Attachment => {
            match attr(&attrs, "attachmentId") {
                Some(id) => {
                    let id = positive_id(id, "attachmentId")?;
                    let seen = ctx.attachment_ids.iter().position(|x| *x == id);
                    if let Some(pos) = seen {
                        if !(kind == Kind::Image && ctx.attachment_kinds[pos] == Kind::Image) {
                            return err("dup_attachment", "повтор attachmentId в документе");
                        }
                    }
                    if ctx.media_nodes >= MAX_MEDIA_NODES {
                        return err(
                            "too_many_media",
                            "не больше 50 картинок и файлов в сообщении",
                        );
                    }
                    if seen.is_none() {
                        if ctx.attachment_ids.len() >= MAX_MEDIA {
                            return err("too_many_media", "не больше 10 медиа в документе");
                        }
                        ctx.attachment_ids.push(id);
                        ctx.attachment_kinds.push(kind);
                    }
                    ctx.media_nodes += 1;
                }
                None => return err("bad_id", "attachmentId обязателен"),
            }
            ctx.has_media = true;
            return Ok((kind, String::new()));
        }
        Kind::HardBreak => return Ok((kind, "\n".to_owned())),
        Kind::Text => {
            let Some(t) = obj.get("text").and_then(Value::as_str) else {
                return err("bad_text", "text должен быть строкой");
            };
            if t.is_empty() {
                return err("empty_text", "пустой text-узел");
            }
            check_text(t, "text")?;
            validate_marks(obj)?;
            return Ok((kind, t.to_owned()));
        }
        Kind::Table => {
            // Всё дешёвое — до обхода строк.
            if children.is_empty() {
                return err("empty_content", "table: пустой content");
            }
            if children.len() > MAX_TABLE_ROWS {
                return err("table_too_many_rows", "в таблице больше 100 строк");
            }
            if ctx.tables >= MAX_TABLES {
                return err("too_many_tables", "не больше 5 таблиц в сообщении");
            }
            ctx.tables += 1;
        }
        Kind::TableCell | Kind::TableHeader => {
            if let Some(v) = attr(&attrs, "colspan") {
                match as_int(v) {
                    Some(i) if (1..=MAX_TABLE_COLS as i64).contains(&i) => {}
                    _ => return err("bad_colspan", "colspan вне 1..20"),
                }
            }
            if let Some(v) = attr(&attrs, "rowspan") {
                match as_int(v) {
                    Some(i) if (1..=MAX_TABLE_ROWS as i64).contains(&i) => {}
                    _ => return err("bad_rowspan", "rowspan вне 1..100"),
                }
            }
        }
        Kind::Blockquote | Kind::BulletList | Kind::ListItem | Kind::TableRow => {}
    }

    // Контейнеры: проверить состав детей и собрать проекцию.
    let mut parts: Vec<String> = Vec::with_capacity(children.len());
    let child_in_cell = in_cell || matches!(kind, Kind::TableCell | Kind::TableHeader);
    for child in children {
        let (ck, text) = walk(child, depth + 1, child_in_cell, ctx)?;
        let allowed = match kind {
            // Таблица — только прямой ребёнок doc, поэтому в `is_block` её нет.
            Kind::Doc => ck.is_block() || ck == Kind::Table,
            Kind::Blockquote | Kind::ListItem => ck.is_block(),
            Kind::Table => ck == Kind::TableRow,
            Kind::TableRow => matches!(ck, Kind::TableCell | Kind::TableHeader),
            Kind::TableCell | Kind::TableHeader => {
                matches!(ck, Kind::Paragraph | Kind::BulletList | Kind::OrderedList)
            }
            Kind::Paragraph | Kind::Heading => ck.is_inline(),
            Kind::BulletList | Kind::OrderedList => ck == Kind::ListItem,
            Kind::CodeBlock => ck == Kind::Text,
            _ => false,
        };
        if !allowed {
            return err(
                "bad_child",
                format!("узел {type_name}: недопустимый ребёнок"),
            );
        }
        parts.push(text);
    }
    match kind {
        Kind::Doc
        | Kind::Blockquote
        | Kind::BulletList
        | Kind::OrderedList
        | Kind::ListItem
        | Kind::TableCell
        | Kind::TableHeader => {
            if children.is_empty() {
                return err("empty_content", format!("{type_name}: пустой content"));
            }
        }
        Kind::CodeBlock => {
            if children.len() > 1 {
                return err("bad_child", "codeBlock: не более одного text");
            }
            if let Some(Value::Object(o)) = children.first() {
                if o.get("marks")
                    .and_then(Value::as_array)
                    .is_some_and(|a| !a.is_empty())
                {
                    return err("bad_child", "text в codeBlock без меток");
                }
            }
        }
        Kind::Table => check_grid(children, ctx)?,
        _ => {}
    }
    let joined = match kind {
        Kind::Paragraph | Kind::Heading | Kind::CodeBlock => parts.concat(),
        Kind::TableRow => parts.join("\t"),
        // Одна ячейка — одно поле строки: свои разделители внутри неё не нужны.
        Kind::TableCell | Kind::TableHeader => parts.join("\n").replace(['\n', '\t'], " "),
        _ => parts.join("\n"),
    };
    Ok((kind, joined))
}

/// Проверить документ сообщения. `raw` — JSON-строка обёртки `{"v":1,"doc":{…}}`.
///
/// # Errors
/// [`DocError`], если документ не соответствует схеме или превышает лимиты (D-17, D-21).
pub fn validate_doc(raw: &str) -> Result<ValidDoc, DocError> {
    if raw.len() > MAX_RAW_BYTES {
        return err("too_large", "документ больше 262144 байт");
    }
    let value: Value = match serde_json::from_str(raw) {
        Ok(v) => v,
        Err(_) => return err("bad_json", "документ не является корректным JSON"),
    };
    let Some(wrapper) = value.as_object() else {
        return err("wrapper", "обёртка должна быть объектом");
    };
    if wrapper.len() != 2 || !wrapper.contains_key("v") || !wrapper.contains_key("doc") {
        return err("wrapper", "обёртка: ровно ключи v и doc");
    }
    if wrapper.get("v").and_then(as_int) != Some(1) {
        return err("wrapper", "v должен быть 1");
    }
    let doc = &wrapper["doc"];
    if doc.get("type").and_then(Value::as_str) != Some("doc") {
        return err("wrapper", "корень должен быть doc");
    }
    let mut ctx = Ctx {
        nodes: 0,
        mentions: Vec::new(),
        has_media: false,
        attachment_ids: Vec::new(),
        attachment_kinds: Vec::new(),
        media_nodes: 0,
        tables: 0,
        table_cells: 0,
    };
    let (_, plain_text) = walk(doc, 1, false, &mut ctx)?;
    if plain_text.chars().count() > IM_MAX_TEXT_CHARS {
        return err("too_long", "текст длиннее 20000 знаков");
    }
    let blank = plain_text.chars().all(|c| matches!(c, ' ' | '\n' | '\t'));
    // Пустая таблица — содержимое: у неё есть видимая сетка.
    if blank && !ctx.has_media && ctx.tables == 0 {
        return err("empty_doc", "пустое сообщение");
    }
    Ok(ValidDoc {
        canonical_json: value.to_string(),
        plain_text,
        mentions: ctx.mentions,
        attachment_ids: ctx.attachment_ids,
    })
}

/// Подпись упоминания по умолчанию, если имя после очистки пусто.
const FALLBACK_MENTION_LABEL: &str = "пользователь";

/// Очистить имя для подписи: без управляющих и spoofing-символов, до `MAX_LABEL_CHARS`.
fn sanitize_label(name: &str) -> String {
    let cleaned: String = strip_spoofing(name)
        .chars()
        .map(|c| if matches!(c, '\t' | '\n') { ' ' } else { c })
        .filter(|c| !is_bad_text_ctrl(*c))
        .collect();
    let trimmed: String = cleaned.trim().chars().take(MAX_LABEL_CHARS).collect();
    let trimmed = trimmed.trim_end().to_owned();
    if trimmed.is_empty() {
        FALLBACK_MENTION_LABEL.to_owned()
    } else {
        trimmed
    }
}

fn relabel_walk(node: &mut Value, name_of: &dyn Fn(i64) -> Option<String>) -> Result<(), DocError> {
    let Some(obj) = node.as_object_mut() else {
        return Ok(());
    };
    if obj.get("type").and_then(Value::as_str) == Some("mention") {
        let label = {
            let attrs = obj.get("attrs").and_then(Value::as_object);
            match attrs.and_then(|a| a.get("kind")).and_then(Value::as_str) {
                Some("all") => "все".to_owned(),
                Some("user") => {
                    let uid = attrs.and_then(|a| a.get("userId")).and_then(as_int);
                    match uid.and_then(name_of) {
                        Some(n) => sanitize_label(&n),
                        None => {
                            return err("mention_user_unknown", "упомянутый пользователь не найден")
                        }
                    }
                }
                _ => return err("bad_mention_kind", "kind: user или all"),
            }
        };
        if let Some(a) = obj.get_mut("attrs").and_then(Value::as_object_mut) {
            a.insert("label".to_owned(), Value::String(label));
        }
    }
    if let Some(content) = obj.get_mut("content").and_then(Value::as_array_mut) {
        for child in content {
            relabel_walk(child, name_of)?;
        }
    }
    Ok(())
}

/// Подставить серверные подписи упоминаний (WR-04, D-17): для `user` — имя из справочника
/// (`name_of`), для `all` — «все». Результат заново проходит [`validate_doc`].
///
/// # Errors
/// [`DocError`], если упомянутого нет в справочнике или результат не проходит валидацию.
pub fn relabel_mentions(
    canonical_json: &str,
    name_of: &dyn Fn(i64) -> Option<String>,
) -> Result<ValidDoc, DocError> {
    let mut value: Value = match serde_json::from_str(canonical_json) {
        Ok(v) => v,
        Err(_) => return err("bad_json", "документ не является корректным JSON"),
    };
    if let Some(doc) = value.get_mut("doc") {
        relabel_walk(doc, name_of)?;
    }
    validate_doc(&value.to_string())
}

fn remap_walk(node: &mut Value, map: &dyn Fn(i64) -> Option<i64>) -> Result<(), DocError> {
    let Some(obj) = node.as_object_mut() else {
        return Ok(());
    };
    if let Some(attrs) = obj.get_mut("attrs").and_then(Value::as_object_mut) {
        if let Some(old) = attrs.get("attachmentId").and_then(as_int) {
            match map(old) {
                Some(new) => {
                    attrs.insert("attachmentId".to_owned(), Value::from(new));
                }
                None => {
                    return err(
                        "attachment_unmapped",
                        "вложение не входит в карту копирования",
                    )
                }
            }
        }
    }
    if let Some(content) = obj.get_mut("content").and_then(Value::as_array_mut) {
        for child in content {
            remap_walk(child, map)?;
        }
    }
    Ok(())
}

/// Заменить `attachmentId` в документе по карте «старый -> новый» (D-21, пересылка).
/// Id без записи в карте — ошибка: копия не должна ссылаться на чужой файл. Результат
/// заново проходит [`validate_doc`].
///
/// # Errors
/// [`DocError`], если id отсутствует в карте или результат не проходит валидацию.
pub fn remap_attachment_ids(
    canonical_json: &str,
    map: &dyn Fn(i64) -> Option<i64>,
) -> Result<ValidDoc, DocError> {
    let mut value: Value = match serde_json::from_str(canonical_json) {
        Ok(v) => v,
        Err(_) => return err("bad_json", "документ не является корректным JSON"),
    };
    if let Some(doc) = value.get_mut("doc") {
        remap_walk(doc, map)?;
    }
    validate_doc(&value.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[derive(serde::Deserialize)]
    struct Case {
        id: String,
        doc: Option<String>,
        generate: Option<Value>,
        expect: String,
        reason: Option<String>,
        #[serde(rename = "plainText")]
        plain_text: Option<String>,
        #[serde(rename = "plainLength")]
        plain_length: Option<usize>,
        #[serde(rename = "attachmentIds")]
        attachment_ids: Option<Vec<i64>>,
    }

    #[derive(serde::Deserialize)]
    struct Fixture {
        cases: Vec<Case>,
        #[serde(rename = "hrefCases")]
        href_cases: Vec<Value>,
    }

    /// Развернуть `gen` фикстуры в строку обёртки (формат описан в `_about`).
    fn expand(g: &Value) -> String {
        if let Some(tables) = g.get("tables").and_then(Value::as_array) {
            let cell = json!({"type": "tableCell", "content": [{"type": "paragraph"}]});
            let nodes: Vec<Value> = tables
                .iter()
                .map(|t| {
                    let dim = |i: usize| usize::try_from(t[i].as_u64().unwrap()).unwrap();
                    let row = json!({"type": "tableRow", "content": vec![cell.clone(); dim(1)]});
                    json!({"type": "table", "content": vec![row; dim(0)]})
                })
                .collect();
            return json!({"v": 1, "doc": {"type": "doc", "content": nodes}}).to_string();
        }
        if let Some(d) = g.get("nestBlockquote").and_then(Value::as_u64) {
            let mut node = json!({"type": "paragraph", "content": [{"type": "text", "text": "x"}]});
            for _ in 0..d {
                node = json!({"type": "blockquote", "content": [node]});
            }
            return json!({"v": 1, "doc": {"type": "doc", "content": [node]}}).to_string();
        }
        let n = usize::try_from(g["times"].as_u64().unwrap_or(0)).unwrap_or(0);
        let para = if let Some(ch) = g.get("repeatChar").and_then(Value::as_str) {
            json!({"type": "paragraph", "content": [{"type": "text", "text": ch.repeat(n)}]})
        } else if let Some(node) = g.get("repeatNode") {
            json!({"type": "paragraph", "content": vec![node.clone(); n]})
        } else {
            panic!("неизвестный gen: {g}");
        };
        json!({"v": 1, "doc": {"type": "doc", "content": [para]}}).to_string()
    }

    #[test]
    fn contains_and_strip_spoofing_table() {
        let fam = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
        let heart = "\u{2764}\u{FE0F}\u{200D}\u{1F525}";
        for u in [
            0x3164u32, 0x115F, 0x1160, 0xFFA0, 0x180E, 0x206A, 0x206F, 0x00AD, 0x200B,
        ] {
            let s = format!("а{}б", char::from_u32(u).unwrap());
            assert!(contains_spoofing(&s), "U+{u:04X}");
            assert_eq!(strip_spoofing(&s), "аб", "U+{u:04X}");
        }
        for s in [
            "а\u{200D}б",
            "\u{200D}а",
            "а\u{200D}",
            "\u{1F468}\u{200D}",
            "\u{200D}\u{1F468}",
        ] {
            assert!(contains_spoofing(s), "{s:?}");
            assert!(!strip_spoofing(s).contains('\u{200D}'), "{s:?}");
        }
        for s in [fam, heart, "обычный текст"] {
            assert!(!contains_spoofing(s), "{s:?}");
            assert_eq!(strip_spoofing(s), s);
        }
    }

    fn media_doc(ids: &[i64]) -> String {
        let nodes: Vec<Value> = ids
            .iter()
            .map(|i| json!({"type": "image", "attrs": {"attachmentId": i}}))
            .collect();
        json!({"v": 1, "doc": {"type": "doc", "content": nodes}}).to_string()
    }

    #[test]
    fn remap_attachment_ids_maps_and_rejects_unknown() {
        let src = media_doc(&[3, 5]);
        let out = remap_attachment_ids(&src, &|id| match id {
            3 => Some(30),
            5 => Some(50),
            _ => None,
        })
        .expect("ремап");
        assert_eq!(out.attachment_ids, vec![30, 50]);
        let again = validate_doc(&out.canonical_json).expect("валидно");
        assert_eq!(again.attachment_ids, vec![30, 50]);
        let e = remap_attachment_ids(&src, &|id| (id == 3).then_some(30)).unwrap_err();
        assert_eq!(e.code, "attachment_unmapped");
    }

    #[test]
    fn empty_doc_json_is_server_only() {
        // Каноническая пустая обёртка (D-06) - серверная: от клиента её не принимаем.
        assert!(validate_doc(crate::domain::im::EMPTY_DOC_JSON).is_err());
    }

    #[test]
    fn media_limit_dup_and_order() {
        assert_eq!(MAX_MEDIA, 10);
        let ok = validate_doc(&media_doc(&[9, 3, 5, 1, 2, 4, 6, 7, 8, 10])).expect("10 медиа");
        assert_eq!(ok.attachment_ids, vec![9, 3, 5, 1, 2, 4, 6, 7, 8, 10]);
        let many: Vec<i64> = (1..=11).collect();
        assert_eq!(
            validate_doc(&media_doc(&many)).unwrap_err().code,
            "too_many_media"
        );
        // Повтор image того же id разрешён, список уникален.
        let rep = validate_doc(&media_doc(&[4, 4])).expect("повтор image");
        assert_eq!(rep.attachment_ids, vec![4]);
        assert_eq!(
            validate_doc(&media_doc(&[9, 3, 9, 5]))
                .unwrap()
                .attachment_ids,
            vec![9, 3, 5]
        );
        // Смесь видов и повтор attachment-блока — dup_attachment.
        let kinds = |a: &str, b: &str| {
            json!({"v": 1, "doc": {"type": "doc", "content": [
                {"type": a, "attrs": {"attachmentId": 7}},
                {"type": b, "attrs": {"attachmentId": 7}}]}})
            .to_string()
        };
        for (a, b) in [
            ("image", "attachment"),
            ("attachment", "image"),
            ("attachment", "attachment"),
        ] {
            assert_eq!(
                validate_doc(&kinds(a, b)).unwrap_err().code,
                "dup_attachment",
                "{a}+{b}"
            );
        }
        // 10 разных id по два узла — ок; 11 разных — отказ.
        let twice: Vec<i64> = (1..=10).flat_map(|i| [i, i]).collect();
        assert_eq!(
            validate_doc(&media_doc(&twice)).unwrap().attachment_ids,
            (1..=10).collect::<Vec<i64>>()
        );
        // Потолок узлов: 50 ок, 51 — too_many_media.
        assert_eq!(MAX_MEDIA_NODES, 50);
        assert!(validate_doc(&media_doc(&[3; 50])).is_ok());
        assert_eq!(
            validate_doc(&media_doc(&[3; 51])).unwrap_err().code,
            "too_many_media"
        );
    }

    #[test]
    fn golden_chat_doc_fixture() {
        const RAW: &str = include_str!("../../../../scripts/fixtures/chat-doc/cases.json");
        let mut v: Value = serde_json::from_str(RAW).expect("фикстура — валидный JSON");
        // В файле поле называется `gen`; здесь переименовываем для serde-структуры.
        for c in v["cases"].as_array_mut().expect("cases") {
            if let Some(g) = c.as_object_mut().and_then(|o| o.remove("gen")) {
                c["generate"] = g;
            }
        }
        let fixture: Fixture = serde_json::from_value(v).expect("форма фикстуры");
        let ok_n = fixture.cases.iter().filter(|c| c.expect == "ok").count();
        let rj_n = fixture
            .cases
            .iter()
            .filter(|c| c.expect == "reject")
            .count();
        assert!(ok_n >= 45, "валидных кейсов {ok_n} < 45 — фикстуру урезали");
        assert!(
            rj_n >= 150,
            "отказных кейсов {rj_n} < 150 — фикстуру урезали"
        );
        assert!(fixture.href_cases.len() >= 40, "hrefCases урезали");

        for c in &fixture.cases {
            let raw = match (&c.doc, &c.generate) {
                (Some(d), None) => d.clone(),
                (None, Some(g)) => expand(g),
                _ => panic!("кейс {}: нужен ровно один из doc/gen", c.id),
            };
            let res = validate_doc(&raw);
            match c.expect.as_str() {
                "ok" => {
                    let ok = res.unwrap_or_else(|e| panic!("кейс {}: ожидали ok, отказ {e}", c.id));
                    if let Some(p) = &c.plain_text {
                        assert_eq!(&ok.plain_text, p, "кейс {}: plainText", c.id);
                    }
                    if let Some(ids) = &c.attachment_ids {
                        assert_eq!(&ok.attachment_ids, ids, "кейс {}: attachmentIds", c.id);
                    }
                    if let Some(l) = c.plain_length {
                        assert_eq!(
                            ok.plain_text.chars().count(),
                            l,
                            "кейс {}: plainLength",
                            c.id
                        );
                    }
                }
                "reject" => {
                    let Err(e) = res else {
                        panic!("кейс {}: ожидали reject, документ принят", c.id);
                    };
                    if let Some(reason) = &c.reason {
                        assert_eq!(e.code, reason, "кейс {}: код отказа", c.id);
                    }
                }
                other => panic!("кейс {}: неизвестный expect {other}", c.id),
            }
        }
    }

    /// Выход настоящих команд таблиц редактора (`check-chat-table.mjs --write`): всё, что
    /// редактор умеет собрать из строк, столбцов и объединений, сервер принимает.
    #[test]
    fn golden_table_corpus() {
        const RAW: &str = include_str!("../../../../scripts/fixtures/chat-doc/table-corpus.json");
        let v: Value = serde_json::from_str(RAW).expect("корпус — валидный JSON");
        let docs = v["docs"].as_array().expect("docs");
        assert!(
            docs.len() >= 40,
            "документов {} < 40 — корпус урезали",
            docs.len()
        );
        for (i, doc) in docs.iter().enumerate() {
            validate_doc(&doc.to_string())
                .unwrap_or_else(|e| panic!("документ корпуса {i}: отказ {e}"));
        }
    }

    #[test]
    fn canonical_json_collapses_duplicate_keys() {
        let raw = r#"{"v":1,"doc":{"type":"doc","content":[{"type":"script","type":"paragraph","content":[{"type":"text","text":"x"}]}]}}"#;
        let ok = validate_doc(raw).expect("последнее значение type — paragraph");
        assert!(!ok.canonical_json.contains("script"));
    }

    fn mention_doc(kind: &str, uid: Option<i64>, label: &str) -> String {
        let mut attrs = json!({"kind": kind, "label": label});
        if let Some(u) = uid {
            attrs["userId"] = json!(u);
        }
        json!({"v": 1, "doc": {"type": "doc", "content": [{"type": "paragraph", "content": [
            {"type": "text", "text": "привет "},
            {"type": "mention", "attrs": attrs}
        ]}]}})
        .to_string()
    }

    #[test]
    fn relabel_takes_label_from_directory_and_all() {
        let names = |id: i64| (id == 7).then(|| "Иванов И.И.".to_owned());
        let raw = mention_doc("user", Some(7), "Администратор Системы");
        let v = relabel_mentions(&validate_doc(&raw).unwrap().canonical_json, &names).unwrap();
        assert_eq!(v.mentions[0].label, "Иванов И.И.");
        assert!(v.plain_text.contains("@Иванов И.И."), "{}", v.plain_text);
        assert!(!v.canonical_json.contains("Администратор"));

        let raw = mention_doc("all", None, "любая");
        let v = relabel_mentions(&validate_doc(&raw).unwrap().canonical_json, &names).unwrap();
        assert_eq!(v.mentions[0].label, "все");
        assert_eq!(v.mentions.len(), 1);
    }

    #[test]
    fn relabel_sanitizes_and_truncates_names() {
        let long = "Я".repeat(150);
        let raw = mention_doc("user", Some(1), "x");
        let canon = validate_doc(&raw).unwrap().canonical_json;
        let v = relabel_mentions(&canon, &|_| Some("Пет\u{202E}ров\u{1} П.П.".into())).unwrap();
        assert_eq!(v.mentions[0].label, "Петров П.П.");
        let v = relabel_mentions(&canon, &|_| Some(long.clone())).unwrap();
        assert_eq!(v.mentions[0].label.chars().count(), 100);
        let v = relabel_mentions(&canon, &|_| Some("\u{202E}\u{200B}".into())).unwrap();
        assert_eq!(v.mentions[0].label, "пользователь");
        let e = relabel_mentions(&canon, &|_| None).unwrap_err();
        assert_eq!(e.code, "mention_user_unknown");
    }

    #[test]
    fn relabel_leaves_doc_without_mentions_unchanged() {
        let raw = json!({"v": 1, "doc": {"type": "doc", "content": [
            {"type": "paragraph", "content": [{"type": "text", "text": "просто"}]}]}})
        .to_string();
        let before = validate_doc(&raw).unwrap();
        let after = relabel_mentions(&before.canonical_json, &|_| None).unwrap();
        assert_eq!(before, after);
    }

    #[test]
    fn mentions_are_extracted_in_order() {
        let raw =
            json!({"v": 1, "doc": {"type": "doc", "content": [{"type": "paragraph", "content": [
                {"type": "mention", "attrs": {"kind": "user", "userId": 7, "label": "Иванов И.И."}},
                {"type": "mention", "attrs": {"kind": "all", "label": "все"}}
            ]}]}})
            .to_string();
        let ok = validate_doc(&raw).expect("ok");
        assert_eq!(
            ok.mentions,
            vec![
                Mention {
                    kind: MentionKind::User(7),
                    label: "Иванов И.И.".into()
                },
                Mention {
                    kind: MentionKind::All,
                    label: "все".into()
                },
            ]
        );
    }

    #[test]
    fn oversized_raw_rejected_before_parse() {
        // Заведомо невалидный JSON больше лимита: отказ по размеру, не по парсингу.
        let raw = "x".repeat(MAX_RAW_BYTES + 1);
        assert_eq!(validate_doc(&raw).unwrap_err().code, "too_large");
    }

    #[test]
    fn body_doc_json_of_im_is_accepted() {
        let ok = validate_doc(&crate::domain::im::body_doc_json("привет")).expect("ok");
        assert_eq!(ok.plain_text, "привет");
    }
}
