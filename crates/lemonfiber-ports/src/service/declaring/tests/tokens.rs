use super::super::{TokenField, Undeclarable};
use super::with;

#[test]
fn a_declaration_names_the_headers_its_upstream_also_reads_a_token_from() {
    let plex = with(|declared| declared.token.headers = vec!["X-Plex-Token".to_owned()]);
    assert_eq!(plex.token.headers, ["X-Plex-Token"]);
    assert!(plex.checked().is_ok());
    let unnamed: serde_json::Value = serde_json::to_value(with(|_| {})).unwrap_or_default();
    assert!(unnamed.pointer("/token/headers").is_none(), "{unnamed}");
}

#[test]
fn a_token_header_named_with_anything_but_letters_digits_and_dashes_is_refused() {
    let longest = "h".repeat(64);
    assert!(
        with(|declared| declared.token.headers = vec![longest.clone()])
            .checked()
            .is_ok()
    );
    let longer = "h".repeat(65);
    for name in [
        "",
        "X_Plex_Token",
        "X-Plex-Token:",
        "X Plex",
        longer.as_str(),
    ] {
        assert_eq!(
            with(|declared| declared.token.headers = vec![name.to_owned()]).checked(),
            Err(Undeclarable::Unspelled {
                name: name.to_owned()
            }),
            "{name}"
        );
    }
}

/// A field of the `Authorization` header, changed by `change`.
fn field(change: impl FnOnce(&mut TokenField)) -> TokenField {
    let mut field = TokenField {
        header: "Authorization".to_owned(),
        schemes: vec!["MediaBrowser".to_owned()],
        field: "Token".to_owned(),
    };
    change(&mut field);
    field
}

#[test]
fn a_token_read_from_a_field_of_a_header_is_named_by_plain_names_alone() {
    let checked = |field| with(|declared| declared.token.fields = vec![field]).checked();
    assert!(checked(field(|_| {})).is_ok());
    for (named, wrong) in [
        ("X Emby", field(|one| one.header = "X Emby".to_owned())),
        ("", field(|one| one.schemes.clear())),
        (
            "Media\"",
            field(|one| one.schemes = vec!["Media\"".to_owned()]),
        ),
        ("To ken", field(|one| one.field = "To ken".to_owned())),
    ] {
        assert_eq!(
            checked(wrong),
            Err(Undeclarable::Unspelled {
                name: named.to_owned()
            }),
            "{named}"
        );
    }
}

#[test]
fn a_token_is_known_at_one_plain_path_on_the_upstream() {
    let known =
        |path: &str| with(|declared| declared.token.known_at = Some(path.to_owned())).checked();
    assert!(known("/System/Endpoint").is_ok());
    for path in [
        "",
        "/",
        "System/Endpoint",
        "//elsewhere.example",
        "http://elsewhere.example/",
        "/System/../Users",
        "/System/Endpoint?api_key=1",
        "/System/Endpoint#there",
        "/System/{item}",
        "/System/%2e%2e",
        "/System/\r\nHost: elsewhere",
    ] {
        assert_eq!(
            known(path),
            Err(Undeclarable::Unknowable {
                path: path.to_owned()
            }),
            "{path}"
        );
    }
}
