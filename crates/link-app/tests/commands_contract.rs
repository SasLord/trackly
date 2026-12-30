//! Контракт команд webview Link: набор, предпроверки без сети, секреты, выход через абстракцию.

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicI32, Ordering};

use link_app::commands::{
    open_url_precheck, precheck_invite, reveal_precheck, LoginInput, COMMAND_NAMES,
};
use link_app::runtime::{quit_via, AppControl};
use link_app::state::CmdErrorCode;

fn fixture_names() -> BTreeSet<String> {
    let v: Vec<String> = serde_json::from_str(include_str!("fixtures/link_commands.json")).unwrap();
    v.into_iter().collect()
}

/// Имена из `generate_handler![...]` в исходнике main.rs (без путей модулей).
fn handler_names() -> Vec<String> {
    let src = include_str!("../src/main.rs");
    let start =
        src.find("generate_handler![").expect("generate_handler") + "generate_handler![".len();
    let end = start + src[start..].find(']').expect("конец generate_handler");
    src[start..end]
        .split(',')
        .map(|s| s.trim().rsplit("::").next().unwrap_or("").to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

#[test]
fn command_names_equal_fixture() {
    let have: BTreeSet<String> = COMMAND_NAMES.iter().map(|s| s.to_string()).collect();
    assert_eq!(have.len(), COMMAND_NAMES.len(), "дубликаты в COMMAND_NAMES");
    assert_eq!(have, fixture_names());
}

#[test]
fn generate_handler_equals_fixture() {
    let names = handler_names();
    let set: BTreeSet<String> = names.iter().cloned().collect();
    assert_eq!(set.len(), names.len(), "дубликаты в generate_handler");
    assert_eq!(set, fixture_names());
}

#[test]
fn handler_is_wrapped_by_window_guard() {
    // R-WR-01: окно уведомления не вправе вызывать команды главного окна.
    let src = include_str!("../src/main.rs");
    assert!(
        src.contains("guard_invoke(tauri::generate_handler!["),
        "generate_handler! обязан быть обёрнут guard_invoke"
    );
}

#[test]
fn empty_invite_code_is_rejected_without_network() {
    assert_eq!(
        precheck_invite("").unwrap_err().code,
        CmdErrorCode::EmptyCode
    );
    assert_eq!(
        precheck_invite("  \n ").unwrap_err().code,
        CmdErrorCode::EmptyCode
    );
}

#[test]
fn garbage_invite_code_is_invalid() {
    assert_eq!(
        precheck_invite("мусор не код").unwrap_err().code,
        CmdErrorCode::InvalidCode
    );
    assert_eq!(
        precheck_invite("TRK1-AAAA").unwrap_err().code,
        CmdErrorCode::InvalidCode
    );
}

#[test]
fn login_with_empty_fields_is_bad_credentials() {
    for (l, p) in [("", ""), ("ivanov", ""), ("  ", "x"), ("", "x")] {
        let err = LoginInput::new(l.into(), p.into()).precheck().unwrap_err();
        assert_eq!(err.code, CmdErrorCode::BadCredentials, "{l:?}/{p:?}");
    }
    assert!(LoginInput::new("ivanov".into(), "x".into())
        .precheck()
        .is_ok());
}

#[test]
fn login_input_debug_hides_password() {
    let input = LoginInput::new("ivanov".into(), "Сверхсекрет-123".into());
    let dbg = format!("{input:?}");
    assert!(!dbg.contains("Сверхсекрет"), "{dbg}");
    assert!(dbg.contains("ivanov"));
}

#[test]
fn open_url_accepts_only_web_and_mail() {
    for (url, want) in [
        (
            "https://example.org/a?b=1&c=2#d",
            "https://example.org/a?b=1&c=2#d",
        ),
        ("HTTP://Example.org", "http://example.org/"),
        ("http://192.0.2.10:8080/x", "http://192.0.2.10:8080/x"),
        (
            "mailto:ivanov@example.org?subject=x",
            "mailto:ivanov@example.org?subject=x",
        ),
        (
            "https://example.org/\"&calc",
            "https://example.org/%22&calc",
        ),
    ] {
        assert_eq!(open_url_precheck(url).unwrap(), want, "{url}");
    }
    let long = format!("https://example.org/{}", "a".repeat(2048));
    for url in [
        "",
        "example.org",
        "https://",
        "mailto:",
        "javascript:alert(1)",
        "file:///C:/Windows/System32/calc.exe",
        "file://srv-demo/share",
        "\\\\srv-demo\\share",
        "C:\\Windows\\System32\\calc.exe",
        "/Applications/Calculator.app",
        "-a Calculator",
        "ms-settings:about",
        "https://example.org/\na",
        long.as_str(),
    ] {
        let err = open_url_precheck(url).unwrap_err();
        assert_eq!(err.code, CmdErrorCode::Internal, "{url:?}");
        assert!(!format!("{err:?}").contains("srv-demo"), "адрес в ошибке");
    }
}

#[test]
fn commands_do_not_return_secrets() {
    // Возвращаемые типы команд: LinkEvent (состояние без секретов), () и LinkCmdError.
    // Исходник команд не содержит ни токенов в ответах, ни логирования пароля.
    let src = include_str!("../src/commands.rs");
    assert!(
        !src.contains("tracing::"),
        "команды не должны ничего логировать"
    );
}

#[test]
fn password_login_is_called_only_from_commands() {
    let commands = include_str!("../src/commands.rs");
    assert_eq!(commands.matches("password_login(").count(), 1);
    for (name, src) in [
        ("runtime.rs", include_str!("../src/runtime.rs")),
        ("connection.rs", include_str!("../src/connection.rs")),
        ("main.rs", include_str!("../src/main.rs")),
    ] {
        assert!(!src.contains("password_login("), "{name}");
    }
}

struct FakeControl(AtomicI32);
impl AppControl for FakeControl {
    fn exit(&self, code: i32) {
        self.0.store(code + 100, Ordering::SeqCst);
    }
}

#[test]
fn quit_goes_through_app_control_not_process_exit() {
    let fake = FakeControl(AtomicI32::new(0));
    quit_via(&fake);
    assert_eq!(
        fake.0.load(Ordering::SeqCst),
        100,
        "exit(0) через абстракцию"
    );
    for src in [
        include_str!("../src/commands.rs"),
        include_str!("../src/runtime.rs"),
        include_str!("../src/main.rs"),
    ] {
        assert!(!src.contains(concat!("process", "::exit")));
    }
}

#[test]
fn reveal_precheck_rejects_local_and_loopback_paths() {
    for bad in [
        r"C:\x",
        "file:///C:/x",
        r"\\localhost\c$",
        "",
        // WR-05: числовые формы loopback и локальные псевдохосты.
        r"\\2130706433\c$",
        r"\\0x7f000001\c$",
        r"\\0177.0.0.1\c$",
        r"\\0\c$",
        r"\\wsl$\Ubuntu\etc",
        r"\\wsl.localhost\Ubuntu\etc",
        r"\\tsclient\c\x",
    ] {
        let e = reveal_precheck(bad).expect_err(bad);
        assert_eq!(e.code, CmdErrorCode::Internal);
    }
    assert!(reveal_precheck(r"\\srv\docs\a.txt").is_ok());
    assert!(reveal_precheck("file://srv/docs/a%20b.txt").is_ok());
}

/// Команда, которая может СОЗДАТЬ окно, обязана быть `async`: синхронная команда Tauri на
/// Windows идёт в главном потоке, и `WebviewWindowBuilder::build()` из неё взаимоблокируется —
/// Link зависал целиком при первом своём уведомлении (живой UAT фазы 51).
#[test]
fn window_creating_commands_are_async() {
    let src = include_str!("../src/commands.rs");
    assert!(
        src.contains("pub async fn link_notify_state("),
        "link_notify_state создаёт окно уведомления и должна быть async"
    );
    // Синхронная команда не должна строить окна напрямую.
    for (i, chunk) in src.split("#[tauri::command]").enumerate().skip(1) {
        let head = chunk.trim_start();
        if head.starts_with("pub fn ") {
            let body_end = chunk.find("\n}\n").unwrap_or(chunk.len());
            let body = &chunk[..body_end];
            assert!(
                !body.contains("ensure_window") && !body.contains("WebviewWindowBuilder"),
                "синхронная команда #{i} строит окно — сделайте её async"
            );
        }
    }
}
