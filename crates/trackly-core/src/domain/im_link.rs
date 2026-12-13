//! Грамматика разрешённых ссылок сообщения чата (D-19, RTE-09).
//!
//! Одна грамматика на Rust и JS: JS-зеркало (`ui/src/lib/chat/docSchema.ts`) сверяется
//! с тем же файлом `scripts/fixtures/chat-doc/cases.json`. Поэтому набор «запрещённых
//! пробелов» задан ЯВНЫМ списком кодовых точек, а не `char::is_whitespace` — у JS `\s`
//! другой набор (включает U+FEFF, не включает U+0085).
//!
//! Символы, ломающие HTML-атрибут (`"`, `<`, `>`, обратная кавычка, для http(s) ещё `'` и
//! `\`), отклоняются в самой ссылке (WR-05): безопасность не должна зависеть от того,
//! как будущий рендер выставит `href`. Закодированные `%22`/`%27`/`%3C`/`%3E`/`%60`
//! допустимы. Апостроф в mailto, `file://` и UNC РАЗРЕШЁН: он законен в именах файлов и
//! адресах (O'Brien). Поэтому входное условие Фазы 49 — `href` выставляется только через
//! DOM (`setAttribute`), а не интерполяцией строки.
//!
//! ОСТАТОЧНЫЙ РИСК (IN-01): UNC и `file://` на внешний хост ведут к отправке NTLM-хэша при
//! клике. Грамматика этого не закрывает (запрет loopback-хостов косметический). UI Фазы 49
//! обязан показывать полный адрес и просить подтверждение перехода.
//!
//! Чистая функция, без ввода-вывода (FOUND-01).

/// Максимальная длина ссылки в code point (не в байтах — паритет с JS).
pub const HREF_MAX_CHARS: usize = 2048;

/// Кодовая точка из явного списка запрещённых (пробельные, управляющие, bidi, BOM).
/// Обычный пробел U+0020 входит в список; где он разрешён (путь UNC/`file://`),
/// решает вызывающий.
fn is_forbidden_cp(c: char) -> bool {
    let u = c as u32;
    u <= 0x20
        || (0x7F..=0x9F).contains(&u)
        || u == 0xA0
        || u == 0x1680
        || (0x2000..=0x200F).contains(&u)
        || (0x2028..=0x202F).contains(&u)
        || (0x205F..=0x206F).contains(&u)
        || u == 0x3000
        || u == 0xFEFF
}

/// Есть ли в строке запрещённые точки; `allow_space` разрешает ровно U+0020.
fn has_forbidden(s: &str, allow_space: bool) -> bool {
    s.chars()
        .any(|c| is_forbidden_cp(c) && !(allow_space && c == ' '))
}

/// Символы, недопустимые в authority http(s).
fn is_bad_authority_char(c: char) -> bool {
    matches!(c, '@' | '\\' | '<' | '>' | '"' | '\'' | '`')
}

/// Ломает ли символ HTML-атрибут в любой схеме (`"`, `<`, `>`, обратная кавычка).
/// Апостроф и `\` сюда не входят: см. `breaks_attr_http`.
fn breaks_attr_common(c: char) -> bool {
    matches!(c, '"' | '<' | '>' | '`')
}

/// Для http(s) к общему набору добавляются `'` и `\`.
fn breaks_attr_http(c: char) -> bool {
    breaks_attr_common(c) || matches!(c, '\'' | '\\')
}

/// Числовая запись IPv4 в духе `inet_aton`: части через точку, каждая — десятичное число
/// или `0x`-hex (WR-05). Такие хосты Windows понимает как адрес (`2130706433`,
/// `0x7f000001`, `0177.0.0.1`, `0` = 127.0.0.1/0.0.0.0).
fn is_numeric_ipv4_like(h: &str) -> bool {
    !h.is_empty()
        && h.split('.').all(|p| match p.strip_prefix("0x") {
            Some(x) => x.bytes().all(|b| b.is_ascii_hexdigit()),
            None => !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()),
        })
}

/// Канонический dotted-quad: ровно 4 десятичных октета 0..=255 без ведущих нулей.
fn canonical_quad(h: &str) -> Option<[u8; 4]> {
    let mut out = [0u8; 4];
    let mut n = 0;
    for p in h.split('.') {
        if n == 4
            || p.is_empty()
            || p.len() > 3
            || !p.bytes().all(|b| b.is_ascii_digit())
            || (p.len() > 1 && p.starts_with('0'))
        {
            return None;
        }
        out[n] = p.parse().ok()?;
        n += 1;
    }
    (n == 4).then_some(out)
}

/// Хост-петля, локальное устройство или неканоническая числовая запись (WR-05):
/// `localhost*`, `127.0.0.0/8`, `0.0.0.0/8`, любые не-dotted-quad числовые формы IPv4,
/// IPv6-литералы (любой `:`, в т.ч. `::1`) и `*.ipv6-literal.net`, псевдохосты
/// `wsl$`, `wsl.localhost`, `tsclient`, а также `.`/`?`; хвостовые точки срезаются.
/// Правила совпадают у `trackly-reveal`, `im_link` и JS-зеркала `docSchema.ts`.
fn is_loopback_host(host: &str) -> bool {
    let h = host.to_ascii_lowercase();
    let h = h.trim_end_matches('.');
    if is_numeric_ipv4_like(h) {
        // Разрешена только каноническая запись вне 0.0.0.0/8 и 127.0.0.0/8.
        return !matches!(canonical_quad(h), Some([o, ..]) if o != 0 && o != 127);
    }
    // Хост из одних точек; пустой хост проверяют вызывающие отдельно.
    (!host.is_empty() && h.is_empty())
        || h == "?"
        || h.starts_with("localhost")
        || h == "wsl$"
        || h == "wsl.localhost"
        || h == "tsclient"
        || h.contains(':')
        || h == "[::1]"
        || h == "[::]"
        || h == "0.0.0.0"
        || h.starts_with("127.")
        || h.ends_with(".ipv6-literal.net")
}

/// `\\host\resource` — UNC. `rest` — строка после ведущих `\\`.
fn unc_allowed(rest: &str) -> bool {
    let Some((host, resource)) = rest.split_once('\\') else {
        return false;
    };
    if host.is_empty() || resource.is_empty() {
        return false;
    }
    if host == "." || host == "?" || is_loopback_host(host) {
        return false;
    }
    if host.contains('/') {
        return false;
    }
    // Хост — без пробела; ресурс может содержать U+0020 (папки с пробелами).
    !has_forbidden(host, false)
        && !has_forbidden(resource, true)
        && !rest.chars().any(breaks_attr_common)
}

/// `file://host/path` — хост обязателен, локальные пути запрещены.
fn file_allowed(rest: &str) -> bool {
    let Some(after) = rest.strip_prefix("//") else {
        return false;
    };
    let host = after.split('/').next().unwrap_or("");
    if host.is_empty() || is_loopback_host(host) {
        return false;
    }
    // Одиночная буква диска и `c:` — локальный путь; userinfo и `\` в хосте — отказ.
    if host.contains(':') || host.contains('@') || host.contains('\\') {
        return false;
    }
    if host.chars().count() == 1 && host.chars().all(|c| c.is_ascii_alphabetic()) {
        return false;
    }
    !has_forbidden(host, false)
        && !has_forbidden(&after[host.len()..], true)
        && !after.chars().any(breaks_attr_common)
}

/// http(s): `rest` — после `scheme:`.
fn http_allowed(rest: &str) -> bool {
    let Some(after) = rest.strip_prefix("//") else {
        return false;
    };
    let authority_end = after.find(['/', '?', '#']).unwrap_or(after.len());
    let authority = &after[..authority_end];
    if authority.is_empty() || authority.chars().any(is_bad_authority_char) {
        return false;
    }
    let host = if authority.starts_with('[') {
        // IPv6-литерал в скобках: хост — до `]`.
        match authority.find(']') {
            Some(i) if i > 1 => &authority[..=i],
            _ => return false,
        }
    } else {
        authority.split(':').next().unwrap_or("")
    };
    if host.is_empty() {
        return false;
    }
    !has_forbidden(rest, false) && !after.chars().any(breaks_attr_http)
}

/// `mailto:` — непустой адрес (до `?`).
fn mailto_allowed(rest: &str) -> bool {
    let addr = rest.split('?').next().unwrap_or("");
    !addr.is_empty() && !has_forbidden(rest, false) && !rest.chars().any(breaks_attr_common)
}

/// Разрешена ли ссылка по грамматике D-19.
#[must_use]
pub fn is_allowed_href(href: &str) -> bool {
    if href.chars().count() > HREF_MAX_CHARS {
        return false;
    }
    if let Some(rest) = href.strip_prefix("\\\\") {
        return unc_allowed(rest);
    }
    let Some(colon) = href.find(':') else {
        return false;
    };
    let scheme = href[..colon].to_ascii_lowercase();
    let rest = &href[colon + 1..];
    match scheme.as_str() {
        "http" | "https" => http_allowed(rest),
        "mailto" => mailto_allowed(rest),
        "file" => file_allowed(rest),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(serde::Deserialize)]
    struct HrefCase {
        id: String,
        href: String,
        expect: String,
    }

    #[derive(serde::Deserialize)]
    struct Fixture {
        #[serde(rename = "hrefCases")]
        href_cases: Vec<HrefCase>,
    }

    /// `include_str!` — фикстура вшита на этапе компиляции (FOUND-01).
    #[test]
    fn trailing_dot_loopback_normalised() {
        assert!(is_loopback_host("localhost."));
        assert!(is_loopback_host("LOCALHOST.."));
        assert!(is_loopback_host("127.0.0.1."));
        assert!(!is_loopback_host("srv-demo."));
    }

    #[test]
    fn golden_href_cases() {
        const RAW: &str = include_str!("../../../../scripts/fixtures/chat-doc/cases.json");
        let fixture: Fixture = serde_json::from_str(RAW).expect("фикстура — валидный JSON");
        assert!(
            fixture.href_cases.len() >= 40,
            "фикстура hrefCases похудела ({}) — урезали вместо починки грамматики?",
            fixture.href_cases.len()
        );
        for c in &fixture.href_cases {
            let got = is_allowed_href(&c.href);
            let want = match c.expect.as_str() {
                "ok" => true,
                "reject" => false,
                other => panic!("кейс {}: неизвестный expect {other}", c.id),
            };
            assert_eq!(got, want, "кейс {}: {:?}", c.id, c.href);
        }
    }
}
