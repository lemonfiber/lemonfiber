use super::{lettered, Drawn, CODE_LETTERS, FAIR, LETTERS, NONCE_BYTES};
use crate::instant::Instant;

#[test]
fn a_code_is_ten_letters_none_of_them_a_vowel_or_easily_mistaken() {
    let every: Vec<u8> = (0..=u8::MAX).collect();
    for from in every.windows(32) {
        let code = lettered(from).unwrap_or_default();
        assert_eq!(code.len(), CODE_LETTERS);
        assert!(
            !code.contains(['a', 'e', 'i', 'o', 'u', 'l', 'y']),
            "{code}"
        );
    }
}

/// Each letter stands for as many values of a byte, so none is likelier than another.
#[test]
fn every_letter_is_as_likely_as_any_other() {
    assert_eq!(usize::from(FAIR) % LETTERS.len(), 0);
    let mut distinct = LETTERS.to_vec();
    distinct.sort_unstable();
    distinct.dedup();
    assert_eq!(distinct.len(), LETTERS.len());
}

#[test]
fn bytes_that_stand_for_no_letter_make_no_code() {
    assert_eq!(lettered(&[u8::MAX; 64]), None);
    assert_eq!(lettered(&[0; CODE_LETTERS - 1]), None);
}

/// A secret nothing can be sealed under seals nothing, and is refused as one that was not drawn.
#[test]
fn a_secret_that_seals_nothing_is_refused() {
    let drawn = |secret: &str| Drawn {
        secret: secret.to_owned(),
        password: lemonfiber_fixtures::passwords::a_password(),
        nonce: [7; NONCE_BYTES],
        code: false,
    };
    let refused = drawn("no hexadecimal").sealed("9", Instant::EPOCH).err();
    assert_eq!(
        refused.map(|problem| problem.code),
        Some(crate::error::codes::invite::UNDRAWN)
    );
    assert!(drawn("0f").sealed("9", Instant::EPOCH).is_ok());
}
