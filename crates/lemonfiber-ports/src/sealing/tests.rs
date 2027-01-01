use ring::aead::NONCE_LEN;

use super::{Bound, open, seal};
use passwords::{a_password, another_password};

#[path = "../../../lemonfiber-fixtures/src/passwords.rs"]
mod passwords;

const BOUND: Bound<'static> = Bound {
    account: "a7f3",
    issued: 1_799_000_000,
};

/// [`another_password`] sealed under [`a_password`], its nonce the first bytes of `of`.
fn sealed_with(of: &str) -> Option<String> {
    let nonce = *of.as_bytes().first_chunk::<NONCE_LEN>()?;
    seal(&a_password(), BOUND, nonce, &another_password())
}

fn sealed() -> String {
    sealed_with(&a_password()).unwrap_or_default()
}

#[test]
fn a_sealed_password_opens_with_its_own_secret_and_shows_nothing_of_itself() {
    let sealed = sealed();

    let opened = open(&a_password(), BOUND, &sealed);
    assert!(opened.is_some_and(|opened| opened == another_password()));
    assert!(!sealed.contains(&another_password()));
    let again = sealed_with(&another_password());
    assert!(again.is_some_and(|again| again != sealed));
}

#[test]
fn a_sealed_password_opens_for_no_other_secret_account_or_moment() {
    let sealed = sealed();
    for (at, (secret, bound)) in [
        (another_password(), BOUND),
        (String::new(), BOUND),
        (
            a_password(),
            Bound {
                account: "b8e4",
                ..BOUND
            },
        ),
        (
            a_password(),
            Bound {
                issued: BOUND.issued + 1,
                ..BOUND
            },
        ),
    ]
    .into_iter()
    .enumerate()
    {
        assert!(open(&secret, bound, &sealed).is_none(), "{at}: {bound:?}");
    }
}

#[test]
fn a_sealed_password_that_was_changed_or_cut_short_opens_nothing() {
    use base64::Engine as _;
    let base64 = base64::engine::general_purpose::STANDARD;
    let whole = base64.decode(sealed()).unwrap_or_default();
    for at in 0..whole.len() {
        let mut changed = whole.clone();
        if let Some(byte) = changed.get_mut(at) {
            *byte ^= 1;
        }
        let opened = open(&a_password(), BOUND, &base64.encode(changed));
        assert!(opened.is_none(), "{at}");
        let short = whole.get(..at).unwrap_or_default();
        let opened = open(&a_password(), BOUND, &base64.encode(short));
        assert!(opened.is_none(), "{at}");
    }
    assert!(open(&a_password(), BOUND, "not base64").is_none());
}
