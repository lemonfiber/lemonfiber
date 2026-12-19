use std::collections::BTreeMap;

use super::{broken, written};
use crate::container::choices::Reading;
use crate::container::values::{SecretOf, Value};

#[test]
fn a_secret_is_written_at_its_place_with_every_byte_but_the_unreserved_encoded() {
    assert_eq!(
        written(
            "postgres://trackarr:{secret}@trackarr-postgres:5432/trackarr",
            "a-Z_9.~"
        ),
        "postgres://trackarr:a-Z_9.~@trackarr-postgres:5432/trackarr"
    );
    assert_eq!(
        written("redis://:{secret}@redis:6379", "p@ss:w/rd #%?"),
        "redis://:p%40ss%3Aw%2Frd%20%23%25%3F@redis:6379"
    );
}

fn env_within(within: &str) -> BTreeMap<String, Value> {
    [(
        "DATABASE_URL".to_owned(),
        Value::Secret(SecretOf {
            secret: "db-password".to_owned(),
            within: Some(within.to_owned()),
        }),
    )]
    .into()
}

fn refused(within: &str) -> Vec<(String, String)> {
    let env = env_within(within);
    broken(&[Reading {
        service: "trackarr-app",
        env: &env,
        namespace: "trackarr",
        secrets: &[],
    }])
}

#[test]
fn a_url_holding_its_secret_once_in_its_user_or_password_is_taken() {
    assert!(refused("postgres://trackarr:{secret}@db:5432/trackarr").is_empty());
    assert!(refused("redis://{secret}@redis:6379").is_empty());
}

#[test]
fn a_secret_anywhere_but_the_user_or_password_is_refused_naming_the_variable() {
    for within in [
        "postgres://trackarr:pw@{secret}:5432/trackarr",
        "postgres://trackarr:pw@db:{secret}/trackarr",
        "postgres://db:5432/{secret}",
        "postgres://db:5432/trackarr?password={secret}",
        "postgres://db:5432/trackarr#{secret}",
    ] {
        let found = refused(within);
        assert!(
            matches!(found.as_slice(), [(at, message)]
                if at == "service trackarr-app.env.DATABASE_URL.within"
                    && message.contains("user and password")),
            "{within}: {found:?}"
        );
    }
}

#[test]
fn a_within_that_is_no_url_or_holds_its_secret_other_than_once_is_refused() {
    for (within, says) in [
        ("trackarr:{secret}@db", "not a URL with a scheme"),
        ("1x://u:{secret}@db", "not a URL with a scheme"),
        ("postgres://u:pw@db", "0 times"),
        ("postgres://{secret}:{secret}@db", "2 times"),
    ] {
        let found = refused(within);
        assert!(
            matches!(found.as_slice(), [(_, message)] if message.contains(says)),
            "{within}: {found:?}"
        );
    }
}
