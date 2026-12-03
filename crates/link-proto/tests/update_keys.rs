//! Боевой список открытых ключей обновлений: разбор и отличие от тестовых фикстур.

use base64::{engine::general_purpose::STANDARD, Engine as _};
use link_proto::{verify_descriptor, VerifyError, UPDATE_PUBLIC_KEYS};
use minisign_verify::PublicKey;

const PUB_A: &str = include_str!("fixtures/update/pub-a.txt");
const PUB_B: &str = include_str!("fixtures/update/pub-b.txt");
const D2: &[u8] = include_bytes!("fixtures/update/v0.0.2.json");
const SIG2: &str = include_str!("fixtures/update/v0.0.2.json.sig");

#[test]
fn list_has_current_and_next_key() {
    assert_eq!(UPDATE_PUBLIC_KEYS.len(), 2);
    assert_ne!(UPDATE_PUBLIC_KEYS[0], UPDATE_PUBLIC_KEYS[1]);
}

#[test]
fn both_keys_decode() {
    for k in UPDATE_PUBLIC_KEYS {
        let bytes = STANDARD.decode(k.trim()).expect("base64");
        let text = String::from_utf8(bytes).expect("utf8");
        PublicKey::decode(&text).expect("minisign public key");
    }
}

#[test]
fn production_keys_are_not_fixture_keys() {
    for k in UPDATE_PUBLIC_KEYS {
        assert_ne!(k.trim(), PUB_A.trim());
        assert_ne!(k.trim(), PUB_B.trim());
    }
}

#[test]
fn foreign_signature_is_rejected_by_production_list() {
    // Список разобран целиком (не Format), но подпись чужого ключа не проходит.
    assert_eq!(
        verify_descriptor(UPDATE_PUBLIC_KEYS, D2, SIG2),
        Err(VerifyError::BadSignature)
    );
}
