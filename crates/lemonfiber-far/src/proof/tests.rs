use super::{number, proved, Key};

const ONE: [u8; 32] = [1; 32];

#[test]
fn a_proof_holds_for_its_own_key_and_its_own_connection_alone() {
    let (key, other) = (Key::of(&"07".repeat(32)), Key::of(&"08".repeat(32)));
    let made = |key: &Option<Key>| {
        let key = key.as_ref()?;
        Some((key.public(), key.proof(&ONE)))
    };
    let (public, proof) = made(&key).unwrap_or_default();
    let (another, _) = made(&other).unwrap_or_default();
    assert_eq!((public.len(), proof.len()), (64, 128));
    assert!(proved(&public, &proof, &ONE));
    assert!(!proved(&public, &proof, &[2; 32]));
    assert!(!proved(&another, &proof, &ONE));
    for text in ["", "zz", "abc"] {
        assert!(!proved(text, &proof, &ONE) && !proved(&public, text, &ONE));
        assert!(Key::of(text).is_none());
    }
}

#[test]
fn each_part_of_the_number_changes_it() {
    let made = number("key", "certificate", "secret", "nonce");
    assert_eq!(made, number("key", "certificate", "secret", "nonce"));
    assert_eq!(made.len(), 7);
    assert!(made
        .split(' ')
        .all(|half| half.len() == 3 && half.bytes().all(|digit| digit.is_ascii_digit())));
    for other in [
        number("other", "certificate", "secret", "nonce"),
        number("key", "other", "secret", "nonce"),
        number("key", "certificate", "other", "nonce"),
        number("key", "certificate", "secret", "other"),
    ] {
        assert_ne!(made, other);
    }
}
