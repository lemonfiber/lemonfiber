use super::{Presented, PresentedSecret, Request, Together, Tried};

/// `written` as the `tried` of a secret, or why it is none.
fn read(written: &str) -> Result<Tried, String> {
    #[derive(serde::Deserialize)]
    struct Declared {
        tried: Tried,
    }
    toml::from_str::<Declared>(&format!("tried = {written}"))
        .map(|declared| declared.tried)
        .map_err(|why| why.to_string())
}

/// A secret presented as `within` says.
fn presented(secret: &str, within: Option<&str>) -> PresentedSecret {
    PresentedSecret {
        secret: secret.to_owned(),
        within: within.map(str::to_owned),
    }
}

#[test]
fn a_secret_is_tried_by_a_request_of_its_own_or_with_another() {
    let asked = read(
        r#"{ url = "https://api.example.org/login", headers = { Authorization = { secret = "key", within = "Bearer {secret}" } }, json = { app = "stack", pin = { secret = "pin" }, again = { secret = "key" } }, taken = [200], refused = [401, 403] }"#,
    );
    let json = [
        ("app", Presented::Text("stack".to_owned())),
        ("pin", Presented::Secret(presented("pin", None))),
        ("again", Presented::Secret(presented("key", None))),
    ];
    let expected = Request {
        url: "https://api.example.org/login".to_owned(),
        headers: [(
            "Authorization".to_owned(),
            Presented::Secret(presented("key", Some("Bearer {secret}"))),
        )]
        .into(),
        json: Some(
            json.into_iter()
                .map(|(name, value)| (name.to_owned(), value))
                .collect(),
        ),
        taken: vec![200],
        refused: vec![401, 403],
    };
    assert_eq!(
        expected.secrets().into_iter().collect::<Vec<_>>(),
        ["key", "pin"]
    );
    assert_eq!(asked, Ok(Tried::Asked(expected)));
    assert_eq!(
        read(r#"{ with = "key" }"#),
        Ok(Tried::With(Together {
            with: "key".to_owned()
        }))
    );
}

#[test]
fn what_is_neither_a_whole_request_nor_with_alone_does_not_read() {
    for written in [
        r#"{ with = "key", taken = [200] }"#,
        r#"{ url = "https://api.example.org/", taken = [200] }"#,
        r#"{ url = "https://api.example.org/", taken = [200], refused = [401], query = { key = "a" } }"#,
        r#"{ url = "https://api.example.org/", headers = { Key = { setting = "komga:key" } }, taken = [200], refused = [401] }"#,
        r#"{ url = "https://api.example.org/", json = { n = 4 }, taken = [200], refused = [401] }"#,
    ] {
        assert!(read(written).is_err(), "{written}");
    }
}

#[test]
fn a_secret_is_sent_as_it_is_alone_or_in_its_place() {
    let odd = "a+b/c=";
    assert_eq!(presented("key", None).written(odd), odd);
    assert_eq!(
        presented("key", Some("Bearer {secret}")).written(odd),
        "Bearer a+b/c="
    );
    assert_eq!(
        presented("key", Some("Bearer {secret}")).written("{secret}"),
        "Bearer {secret}"
    );
}
