use crate::refusing::tests::{names, said, INSTALLABLE};

/// The fixture with `asks` appended as its `[[ask]]` tables.
fn asking(asks: &str) -> Vec<String> {
    said(&format!("{INSTALLABLE}\n{asks}"))
}

/// The fixture with a second service, `komga-sync`, and `asks` appended.
fn two_asking(asks: &str) -> Vec<String> {
    let second = r#"[[service]]
id          = "komga-sync"
name        = "Komga's reading history"
image       = "example.invalid/komga-sync"
digest      = "sha256:4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945"
tag         = "1.0.0"
criticality = "optional"

[[claim]]
"#;
    said(&format!(
        "{}\n{asks}",
        INSTALLABLE
            .replacen("[[claim]]\n", second, 1)
            .replace("[[wiring]]\n", "[[wiring]]\nservice         = \"komga\"\n")
            .replace(
                "why     = \"The path the health probe",
                "service = \"komga\"\nwhy     = \"The path the health probe"
            )
    ))
}

#[test]
fn an_ask_for_a_core_capability_by_the_plugins_one_service_is_refused_nothing() {
    let said = asking("[[ask]]\ncapability = \"library.curate\"\neach = true\n");
    assert_eq!(said, Vec::<String>::new());
}

#[test]
fn an_ask_naming_its_own_service_is_refused_nothing() {
    let said = asking("[[ask]]\nservice = \"komga\"\ncapability = \"download.usenet\"\n");
    assert_eq!(said, Vec::<String>::new());
}

#[test]
fn an_ask_naming_another_service_is_refused_naming_the_services_declared() {
    let said = asking("[[ask]]\nservice = \"sonarr\"\ncapability = \"download.usenet\"\n");
    assert!(
        names(
            &said,
            &["ask sonarr.service", "sonarr is no service", "komga"]
        ),
        "got: {said:?}"
    );
}

#[test]
fn an_ask_naming_no_service_where_the_plugin_declares_two_is_refused() {
    let said = two_asking("[[ask]]\ncapability = \"download.usenet\"\n");
    assert!(
        names(&said, &["ask #1.service", "komga, komga-sync"]),
        "got: {said:?}"
    );
}

#[test]
fn an_ask_for_a_namespaced_capability_is_refused_as_naming_a_plugin() {
    let said = asking("[[ask]]\ncapability = \"plex:direct-play\"\n");
    assert!(
        names(
            &said,
            &[
                "ask #1.capability",
                "plex:direct-play",
                "would name that plugin"
            ]
        ),
        "got: {said:?}"
    );
}

#[test]
fn an_ask_for_a_core_shaped_name_nothing_carries_is_refused_with_what_is_carried() {
    let said = asking("[[ask]]\ncapability = \"media.stream\"\n");
    assert!(
        names(
            &said,
            &[
                "ask #1.capability",
                "media.stream",
                "names no capability",
                "library.curate"
            ]
        ),
        "got: {said:?}"
    );
}

#[test]
fn an_ask_for_a_capability_awaiting_its_bundled_declarer_is_refused_nothing_here() {
    let said =
        asking("[[ask]]\ncapability = \"indexer.source\"\nnative = \"torznab\"\neach = true\n");
    assert!(!names(&said, &["indexer.source"]), "got: {said:?}");
}

#[test]
fn an_ask_for_a_capability_awaiting_its_bundled_declarer_is_named_for_the_caller_to_refuse() {
    let read = crate::Manifest::from_toml(&format!(
        "{INSTALLABLE}\n[[ask]]\ncapability = \"indexer.source\"\neach = true\n"
    ));
    assert!(read.is_ok(), "{read:?}");
    let named: Vec<String> = read
        .map(|manifest| crate::claiming::awaited(&manifest))
        .unwrap_or_default()
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(
        named,
        [
            "ask #1.capability: indexer.source awaits its bundled declarer, and until one is \
             bundled only a first-party plugin may ask for it"
        ]
    );
}

#[test]
fn a_service_asking_for_one_capability_twice_is_refused() {
    let said = asking(
        "[[ask]]\ncapability = \"library.curate\"\n\n[[ask]]\nservice = \"komga\"\ncapability = \"library.curate\"\neach = true\n",
    );
    assert!(
        names(&said, &["ask komga", "komga asks for library.curate twice"]),
        "got: {said:?}"
    );
}

#[test]
fn a_service_asking_for_what_it_provides_is_refused() {
    let said = asking("[[ask]]\ncapability = \"media.serve\"\n");
    assert!(
        names(&said, &["ask #1", "which it provides itself"]),
        "got: {said:?}"
    );
}

#[test]
fn an_ask_carrying_a_service_to_reach_is_refused_by_the_schema() {
    for field in ["filled_by", "to", "why"] {
        let said = asking(&format!(
            "[[ask]]\ncapability = \"download.usenet\"\n{field} = \"sabnzbd\"\n"
        ));
        assert!(names(&said, &[field]), "{field} refused: {said:?}");
    }
}

#[test]
fn a_variable_holding_the_address_of_a_capability_asked_each_of_is_refused() {
    let with_url = |each: bool| {
        said(&format!(
            "{}\n[[ask]]\ncapability = \"library.curate\"\neach = {each}\n",
            INSTALLABLE.replace(
                "config_path = \"/config\"\n",
                "config_path = \"/config\"\n\n[service.env]\nCURATOR = { url_of = \"library.curate\" }\nKEPT = \"x\"\n",
            )
        ))
    };
    let said = with_url(true);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(
        names(
            &said,
            &[
                "service komga.env.CURATOR",
                "library.curate",
                "asks each of"
            ]
        ),
        "{said:?}"
    );
    assert_eq!(with_url(false), Vec::<String>::new());
}

#[test]
fn a_variable_asking_the_address_of_anything_but_a_core_capability_is_refused() {
    let addressing = |url_of: &str| {
        said(&INSTALLABLE.replace(
            "config_path = \"/config\"\n",
            &format!(
                "config_path = \"/config\"\n\n[service.env]\nREACHED = {{ url_of = \"{url_of}\" }}\n"
            ),
        ))
    };
    let by_name = addressing("jellyfin");
    assert_eq!(by_name.len(), 1, "{by_name:?}");
    assert!(
        names(
            &by_name,
            &[
                "service komga.env.REACHED",
                "jellyfin",
                "not a core capability"
            ]
        ),
        "{by_name:?}"
    );
    let namespaced = addressing("kavita.reader");
    assert_eq!(namespaced.len(), 1, "{namespaced:?}");
    assert!(
        names(&namespaced, &["service komga.env.REACHED", "kavita.reader"]),
        "{namespaced:?}"
    );
    assert_eq!(addressing("library.curate"), Vec::<String>::new());
}

#[test]
fn an_ask_names_the_upstreams_own_api_as_one_lowercase_word() {
    let plain = asking("[[ask]]\ncapability = \"library.curate\"\nnative = \"servarr\"\n");
    let spaced = asking("[[ask]]\ncapability = \"library.curate\"\nnative = \"Servarr API\"\n");

    assert!(!plain.iter().any(|one| one.contains("native")), "{plain:?}");
    assert!(
        names(
            &spaced,
            &["ask #1.native", "Servarr API is not one lowercase word"]
        ),
        "{spaced:?}"
    );
}

#[test]
fn an_ask_narrowed_to_media_in_the_vocabulary_is_refused_nothing() {
    let said = asking(
        "[[ask]]\ncapability = \"library.curate\"\neach = true\nmedia_types = [\"tv\", \"movies\"]\n",
    );
    assert_eq!(said, Vec::<String>::new());
}

#[test]
fn an_ask_naming_no_medium_an_unknown_one_or_one_twice_is_refused_naming_each() {
    let empty = asking("[[ask]]\ncapability = \"library.curate\"\nmedia_types = []\n");
    assert!(
        names(&empty, &["ask #1.media_types", "names no medium"]),
        "got: {empty:?}"
    );
    let wrong = asking(
        "[[ask]]\ncapability = \"library.curate\"\nmedia_types = [\"tv\", \"films\", \"tv\"]\n",
    );
    assert!(
        names(
            &wrong,
            &["ask #1.media_types", "\"films\"", "not one of", "movies"]
        ),
        "got: {wrong:?}"
    );
    assert!(
        names(&wrong, &["ask #1.media_types", "names tv twice"]),
        "got: {wrong:?}"
    );
    assert_eq!(wrong.len(), 2, "got: {wrong:?}");
}
