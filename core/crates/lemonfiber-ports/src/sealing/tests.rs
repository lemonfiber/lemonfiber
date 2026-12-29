use super::{open, seal, Bound};

const BOUND: Bound<'static> = Bound {
    account: "a7f3",
    issued: 1_799_000_000,
};

const NONCE: [u8; 12] = [7; 12];

fn sealed() -> String {
    seal("the-secret", BOUND, NONCE, "interim").unwrap_or_default()
}

#[test]
fn a_sealed_password_opens_with_its_own_secret_and_shows_nothing_of_itself() {
    let sealed = sealed();

    assert_eq!(
        open("the-secret", BOUND, &sealed).as_deref(),
        Some("interim")
    );
    assert!(!sealed.contains("interim"));
    assert_ne!(Some(sealed), seal("the-secret", BOUND, [8; 12], "interim"));
}

#[test]
fn a_sealed_password_opens_for_no_other_secret_account_or_moment() {
    let sealed = sealed();
    for (secret, bound) in [
        ("another", BOUND),
        ("", BOUND),
        (
            "the-secret",
            Bound {
                account: "b8e4",
                ..BOUND
            },
        ),
        (
            "the-secret",
            Bound {
                issued: BOUND.issued + 1,
                ..BOUND
            },
        ),
    ] {
        assert_eq!(open(secret, bound, &sealed), None, "{secret} {bound:?}");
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
        assert_eq!(
            open("the-secret", BOUND, &base64.encode(changed)),
            None,
            "{at}"
        );
        let short = whole.get(..at).unwrap_or_default();
        assert_eq!(
            open("the-secret", BOUND, &base64.encode(short)),
            None,
            "{at}"
        );
    }
    assert_eq!(open("the-secret", BOUND, "not base64"), None);
}
