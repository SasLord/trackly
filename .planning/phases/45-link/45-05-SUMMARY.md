---
phase: 45-link
plan: 05
subsystem: link
tags: [config, gpo, registry, policy]
requires: [45-01]
provides:
  - "SourceKind::Policy, PolicyReader, PolicyConfigSource, policy_source()"
  - "machine_config_present учитывает политику HKLM"
affects: [link-app]
key-files:
  modified:
    - crates/link-app/src/config.rs
    - crates/link-app/src/enroll.rs
    - crates/link-app/src/runtime.rs
    - crates/link-app/tests/enroll_flow.rs
decisions:
  - "D-19: политика HKLM (SOFTWARE\\Policies\\Trackly\\Link, значения Server, PinSha256, Spn) читается первой и побеждает целиком; HKCU не читается"
  - "Политика считается машинной конфигурацией: сброс регистрации и первичная настройка по коду приглашения на таких ПК запрещены"
metrics:
  completed: 2026-12-02
requirements: [DST-05, DST-01]
---

# Phase 45 Plan 05: Источник конфигурации HKLM-политики Summary

Link читает адрес сервера, отпечаток и SPN из политики HKLM (GPO) как главный источник: `resolve(&[&policy, &machine, &user])`. Реестр за трейтом `PolicyReader`, тесты идут на читателе-подделке.

## Сделано

- **Task 1 (2332daca):** `SourceKind::Policy`, `PolicyReader`, `PolicyConfigSource` (политики нет, если не заданы ни Server, ни PinSha256), `RegistryPolicyReader` (cfg(windows): HKLM, `KEY_READ`, ключ не найден = Ok(None); не-Windows всегда Ok(None)), `policy_source()`. 7 тестов `policy_*`: приоритет целиком, откат к машинному при отсутствии политики, битый пин и пустой адрес = Invalid без подмены, Spn в LinkConfig, пустая политика.
- **Task 2 (fa40eaea):** подключение в runtime; `machine_config_present` учитывает политику (шов `machine_config_present_with`), тот же признак теперь блокирует `setup_with_invite` (AlreadyConfigured) и сброс. Тест `d19_policy_counts_as_machine_config`.

## Проверки

`cargo test -p link-app` (последовательно) зелёный, clippy `-D warnings` и fmt чистые, check-privacy PASS.

## Deviations from Plan

Мелкое расширение: `setup_with_invite` вместо прямой проверки файла использует `machine_config_present` (иначе на домене с политикой можно было бы записать пользовательский конфиг, который игнорируется). Rule 2.

## Ограничения

- Windows-ветка `RegistryPolicyReader` локально НЕ компилировалась: установлен только таргет aarch64-apple-darwin, Windows-таргета нет. Нужна проверка в CI/на Windows.
- DST-05 и DST-01 оставлены Pending: нужна живая проверка с GPO на Windows и инструкция/скрипт установки (другие планы фазы).

## Self-Check: PASSED

Коммиты 2332daca, fa40eaea существуют.
