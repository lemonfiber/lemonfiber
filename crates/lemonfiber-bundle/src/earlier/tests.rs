use super::{Earlier, earlier};
use crate::{Pin, Refused, Stage};

const ONE: &str = "1111111111111111111111111111111111111111111111111111111111111111";
const TWO: &str = "2222222222222222222222222222222222222222222222222222222222222222";

/// A pin of `id` at `digest`, for its manifest and its tree alike.
fn pin(id: &str, digest: &str, stage: Stage) -> Pin {
    Pin {
        id: id.to_owned(),
        origin: String::new(),
        release: None,
        revision: String::new(),
        manifest: format!("sha256:{digest}"),
        tree: Some(format!("sha256:{digest}")),
        fills: Vec::new(),
        stage: Some(stage),
        profile: None,
        last_release: None,
        key: Vec::new(),
    }
}

/// The list's entry for `id` at `digest`, pinned by `releases`.
fn copy(id: &str, digest: &str, releases: &str) -> String {
    format!(
        "[[copy]]\nid = \"{id}\"\nmanifest = \"sha256:{digest}\"\ntree = \"sha256:{digest}\"\n\
         releases = [{releases}]\n"
    )
}

/// The withdrawal of `id` as `release` pinned it, for `reason`.
fn withdrawal(id: &str, release: &str, reason: &str) -> String {
    format!("[[withdrawn]]\nid = \"{id}\"\nrelease = \"{release}\"\nreason = \"{reason}\"\n")
}

/// What reading `listed` and `withdrawn` against a pin of seerr at [`TWO`] is refused with.
fn refused(listed: &str, withdrawn: &str) -> String {
    match earlier(listed, withdrawn, &[pin("seerr", TWO, Stage::Installed)]) {
        Err(Refused::Earlier(said)) => said.join("\n"),
        other => unreachable!("it is refused: {other:?}"),
    }
}

#[test]
fn a_copy_an_earlier_release_pinned_is_named_with_the_newest_release_that_did() {
    let listed = copy("seerr", ONE, "\"0.18.0\", \"0.19.2\"");
    let pins = [pin("seerr", TWO, Stage::Installed)];

    assert_eq!(
        earlier(&listed, "", &pins).ok(),
        Some(vec![Earlier {
            id: "seerr".to_owned(),
            manifest: ONE.to_owned(),
            tree: format!("sha256:{ONE}"),
            release: "0.19.2".to_owned(),
            withdrawn: None,
        }])
    );
}

#[test]
fn the_copy_this_build_pins_and_a_plugin_it_does_not_install_are_no_earlier_copies() {
    let listed = [
        copy("seerr", TWO, "\"0.19.2\""),
        copy("gone", ONE, "\"0.18.0\""),
        copy("assembled", ONE, "\"0.18.0\""),
    ]
    .concat();
    let pins = [
        pin("seerr", TWO, Stage::Installed),
        pin("assembled", TWO, Stage::Assembled),
    ];

    assert_eq!(earlier(&listed, "", &pins).ok(), Some(Vec::new()));
}

#[test]
fn a_withdrawn_copy_keeps_its_reason_and_every_other_copy_none() {
    let listed = [
        copy("seerr", ONE, "\"0.18.0\""),
        copy("dashy", ONE, "\"0.18.0\""),
    ]
    .concat();
    let pins = [
        pin("seerr", TWO, Stage::Installed),
        pin("dashy", TWO, Stage::Offered),
    ];
    let withdrawn = withdrawal("seerr", "0.18.0", " it handed out its key ");

    let reasons: Option<Vec<Option<String>>> = earlier(&listed, &withdrawn, &pins)
        .ok()
        .map(|copies| copies.into_iter().map(|one| one.withdrawn).collect());

    assert_eq!(
        reasons,
        Some(vec![Some("it handed out its key".to_owned()), None])
    );
}

#[test]
fn a_withdrawal_naming_no_copy_giving_no_reason_or_naming_this_builds_copy_is_refused() {
    let listed = [
        copy("seerr", ONE, "\"0.18.0\""),
        copy("seerr", TWO, "\"0.19.2\""),
    ]
    .concat();

    assert!(refused(&listed, &withdrawal("seerr", "0.17.0", "why")).contains("no copy"));
    assert!(refused(&listed, &withdrawal("seerr", "0.18.0", " ")).contains("no reason"));
    assert!(refused(&listed, &withdrawal("seerr", "0.19.2", "why")).contains("this build pins"));
}

#[test]
fn a_list_that_is_malformed_names_each_fault() {
    let listed = [
        copy("short", "abc", "\"0.18.0\""),
        copy("upper", &ONE.replace('1', "A"), "\"0.18.0\""),
        copy("unreleased", ONE, ""),
        copy("twice", ONE, "\"0.18.0\""),
        copy("twice", ONE, "\"0.19.2\""),
    ]
    .concat();
    let said = refused(&listed, "");

    assert!(
        said.contains("short is named by what is no digest"),
        "{said}"
    );
    assert!(
        said.contains("upper is named by what is no digest"),
        "{said}"
    );
    assert!(said.contains("unreleased is named by no release"), "{said}");
    assert!(said.contains("one copy of twice is named twice"), "{said}");
}

#[test]
fn a_file_that_is_not_of_its_shape_is_refused() {
    assert!(!refused("copy = 1", "").is_empty());
    assert!(!refused("", "[[withdrawn]]\nid = \"seerr\"\n").is_empty());
}
