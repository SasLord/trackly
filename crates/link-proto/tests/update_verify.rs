//! Проверка подписи дескриптора на фикстурах tauri signer (одноразовые ключи).

use link_proto::{
    check_target_consistency, is_valid_version, parse_descriptor, verify_descriptor, UpdateTarget,
    VerifyError, UPDATE_PUBLIC_KEYS,
};
use sha2::{Digest, Sha256};

const PUB_A: &str = include_str!("fixtures/update/pub-a.txt");
const PUB_B: &str = include_str!("fixtures/update/pub-b.txt");
const D1: &[u8] = include_bytes!("fixtures/update/v0.0.1.json");
const D2: &[u8] = include_bytes!("fixtures/update/v0.0.2.json");
const SIG1: &str = include_str!("fixtures/update/v0.0.1.json.sig");
const SIG2: &str = include_str!("fixtures/update/v0.0.2.json.sig");
const SIG2_FOREIGN: &str = include_str!("fixtures/update/v0.0.2.foreign.json.sig");
const EXE1: &[u8] = include_bytes!("fixtures/update/v0.0.1.exe");

fn target2() -> UpdateTarget {
    let d = parse_descriptor(D2).unwrap();
    UpdateTarget {
        version: d.version,
        sha256: d.sha256,
        size: d.size,
        descriptor: String::from_utf8(D2.to_vec()).unwrap(),
        signature: SIG2.to_string(),
    }
}

#[test]
fn key_a_accepts_own_signature() {
    assert_eq!(verify_descriptor(&[PUB_A.trim()], D1, SIG1), Ok(()));
    assert_eq!(verify_descriptor(&[PUB_A.trim()], D2, SIG2), Ok(()));
}

#[test]
fn rotation_accepts_key_from_middle_of_list() {
    assert_eq!(
        verify_descriptor(&[PUB_B.trim(), PUB_A.trim()], D2, SIG2),
        Ok(())
    );
}

#[test]
fn foreign_key_signature_rejected() {
    assert!(verify_descriptor(&[PUB_A.trim()], D2, SIG2_FOREIGN).is_err());
}

#[test]
fn tampered_descriptor_rejected() {
    let mut bad = D2.to_vec();
    bad[12] ^= 1;
    assert_eq!(
        verify_descriptor(&[PUB_A.trim()], &bad, SIG2),
        Err(VerifyError::BadSignature)
    );
}

#[test]
fn broken_base64_is_format_error() {
    assert_eq!(
        verify_descriptor(&[PUB_A.trim()], D2, "!!!not base64!!!"),
        Err(VerifyError::Format)
    );
    assert_eq!(
        verify_descriptor(&["!!!not base64!!!"], D2, SIG2),
        Err(VerifyError::Format)
    );
}

#[test]
fn empty_key_list_rejects() {
    assert_eq!(
        verify_descriptor(&[], D2, SIG2),
        Err(VerifyError::BadSignature)
    );
    assert!(verify_descriptor(UPDATE_PUBLIC_KEYS, D2, SIG2).is_err());
}

#[test]
fn consistency_ok_and_mismatches_rejected() {
    let keys = [PUB_A.trim()];
    assert!(check_target_consistency(&target2(), &keys).is_ok());

    let mut t = target2();
    t.version = "0.0.3".into();
    assert_eq!(
        check_target_consistency(&t, &keys),
        Err(VerifyError::BadDescriptor)
    );

    let mut t = target2();
    t.sha256 = hex(&Sha256::digest(EXE1));
    assert_eq!(
        check_target_consistency(&t, &keys),
        Err(VerifyError::BadDescriptor)
    );
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

#[test]
fn fixture_descriptor_matches_installer_hash() {
    let d = parse_descriptor(D1).unwrap();
    assert_eq!(d.sha256, hex(&Sha256::digest(EXE1)));
    assert_eq!(d.size, EXE1.len() as u64);
}

#[test]
fn version_format() {
    assert!(is_valid_version("0.0.2"));
    for bad in ["1.2", "0.0.2-test", "v0.0.2", "0.0.2.1", "", "01.a.2"] {
        assert!(!is_valid_version(bad), "{bad}");
    }
}

#[test]
fn update_target_json_has_no_channel_words() {
    let json = serde_json::to_string(&target2()).unwrap().to_lowercase();
    for w in ["channel", "канал", "test"] {
        assert!(!json.contains(w), "{w}");
    }
}
