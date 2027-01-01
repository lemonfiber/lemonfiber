use std::sync::Arc;

use lemonfiber_fixtures::phones::{a_phone_key, a_phone_secret};
use lemonfiber_fixtures::ports::Chance;

use super::{sealable, subscribed};

/// A machine with too few random bytes encrypts nothing under what it did give.
#[test]
fn too_few_random_bytes_encrypt_nothing() {
    for given in [None, Some(vec![7; 4])] {
        let ctx = crate::test_support::a_context()
            .build()
            .with_random(Arc::new(Chance::exactly(given.clone())));
        let phone = subscribed("https://push.example/a", &a_phone_key(), &a_phone_secret());

        assert!(
            phone.is_ok_and(|phone| !sealable(&ctx, &phone)),
            "{given:?}"
        );
    }
}

/// An address kept with a fragment is posted to without it, as no fragment is ever sent,
/// and one holding letters a URL escapes is posted to with them escaped.
#[test]
fn an_address_is_read_as_the_transport_sends_it() {
    for (kept, sent) in [
        ("https://push.example/a#phone", "https://push.example/a"),
        ("https://push.example/\u{e9}", "https://push.example/%C3%A9"),
        ("https://push.example/a?up=1", "https://push.example/a?up=1"),
    ] {
        let read = subscribed(kept, &a_phone_key(), &a_phone_secret());
        assert_eq!(
            read.ok().map(|read| read.endpoint().expose().to_owned()),
            Some(sent.to_owned())
        );
    }
}
