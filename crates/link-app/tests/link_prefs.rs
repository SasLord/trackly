//! Команда link_get_prefs: нормализация по белому списку и устойчивость к ошибкам (D-09).

mod common;

use common::{api_err, ident, json, pin_of, spawn, Handler};
use link_app::commands::{fetch_prefs, normalize_prefs, LinkPrefs};
use link_app::http_client::LinkHttp;
use serde_json::json as j;
use std::sync::Arc;

fn d() -> LinkPrefs {
    LinkPrefs::default()
}

#[test]
fn normalize_accepts_whitelist() {
    for (dir, icon) in [("A", 1), ("B", 2), ("V", 3)] {
        let p = normalize_prefs(&j!(dir), &j!(icon));
        assert_eq!(
            p,
            LinkPrefs {
                direction: dir.into(),
                icon
            }
        );
    }
}

#[test]
fn normalize_replaces_garbage_with_defaults() {
    assert_eq!(
        d(),
        LinkPrefs {
            direction: "A".into(),
            icon: 3
        }
    );
    assert_eq!(normalize_prefs(&j!("Z"), &j!(0)), d());
    assert_eq!(normalize_prefs(&j!("a"), &j!(4)), d());
    assert_eq!(normalize_prefs(&j!(null), &j!("2")), d());
    assert_eq!(normalize_prefs(&j!(1), &j!(-1)), d());
    // независимость: плохое направление не отбрасывает хороший значок
    assert_eq!(
        normalize_prefs(&j!("Z"), &j!(1)),
        LinkPrefs {
            direction: "A".into(),
            icon: 1
        }
    );
    assert_eq!(
        normalize_prefs(&j!("B"), &j!(9)),
        LinkPrefs {
            direction: "B".into(),
            icon: 3
        }
    );
}

async fn http_for(handler: Handler) -> LinkHttp {
    let id = ident("srv.example.local");
    let srv = spawn(&id, handler).await;
    let http = LinkHttp::new("127.0.0.1", srv.port, pin_of(&id), None).unwrap();
    std::mem::forget(id);
    std::mem::forget(srv);
    http
}

#[tokio::test]
async fn fetch_reads_server_value() {
    let http = http_for(Arc::new(|r| {
        assert_eq!(r.path, "/api/v1/link_prefs_get");
        json(200, r#"{"direction":"V","icon":2}"#)
    }))
    .await;
    assert_eq!(
        fetch_prefs(&http).await,
        LinkPrefs {
            direction: "V".into(),
            icon: 2
        }
    );
}

#[tokio::test]
async fn fetch_normalizes_bad_server_value() {
    let http = http_for(Arc::new(|_| json(200, r#"{"direction":"Q","icon":7}"#))).await;
    assert_eq!(fetch_prefs(&http).await, d());
}

#[tokio::test]
async fn fetch_falls_back_on_401_and_bad_body() {
    let http = http_for(Arc::new(|_| api_err(401, "unauthorized"))).await;
    assert_eq!(fetch_prefs(&http).await, d());
    let http = http_for(Arc::new(|_| json(200, "не json"))).await;
    assert_eq!(fetch_prefs(&http).await, d());
}

#[tokio::test]
async fn fetch_falls_back_when_network_down() {
    let id = ident("srv.example.local");
    let http = LinkHttp::new("127.0.0.1", 1, pin_of(&id), None).unwrap();
    assert_eq!(fetch_prefs(&http).await, d());
}
