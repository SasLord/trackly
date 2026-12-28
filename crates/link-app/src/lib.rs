//! Trackly Link: библиотека клиента. Все модули объявлены здесь заранее (интерфейс-первым):
//! планы-владельцы заполняют свои файлы и lib.rs не правят.

pub mod api_proxy;
pub mod app_icon;
pub mod att_protocol;
pub mod authflow;
pub mod autostart;
pub mod backoff;
pub mod badge_icons;
pub mod commands;
pub mod config;
pub mod connection;
pub mod device_channel;
pub mod enroll;
pub mod http_client;
pub mod idle_os;
pub mod notify;
pub mod os_state;
pub mod overlay;
pub mod pin;
pub mod runtime;
pub mod secrets;
pub mod sound;
pub mod sso;
pub mod state;
pub mod system_notify;
pub mod tray;
pub mod update;
pub mod window_policy;
pub mod ws_client;
