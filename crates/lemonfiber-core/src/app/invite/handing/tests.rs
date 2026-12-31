use super::{lettered, CODE_LETTERS, FAIR, LETTERS};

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
