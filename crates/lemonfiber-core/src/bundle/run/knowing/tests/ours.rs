use std::path::Path;
use std::sync::Arc;

use lemonfiber_fixtures::ports::{Chance, Renamed};
use lemonfiber_fixtures::remembering::Remembering;

use super::super::checks_of;
use super::{answering, asking, known, said};
use crate::app::Ctx;
use crate::bundle::run::{collect, Wanted};
use crate::doctor::{Category, Finding, Verdict};

/// A machine called `name` that runs Ubuntu and has an account of somebody called Joop.
fn called(name: &'static str) -> Ctx {
    let (ctx, _) = asking(&format!("ours-{name}"), answering());
    let files = Remembering::default();
    files.put(
        Path::new("/etc/os-release"),
        "PRETTY_NAME=\"Ubuntu 24.04.1 LTS\"\nNAME=\"Ubuntu\"\nID=ubuntu\nID_LIKE=debian\n",
    );
    files.put(
        Path::new("/etc/passwd"),
        "root:x:0:0:root:/root:/bin/bash\njoop:x:1000:1000::/home/joop:/bin/bash\nodd\n",
    );
    ctx.with_site(Renamed::called(Some(name)))
        .with_filesystem(Arc::new(files))
        .with_random(Arc::new(Chance::cycling()))
}

#[tokio::test]
async fn a_machine_named_after_a_word_of_its_system_or_of_lemonfiber_leaves_that_word_readable() {
    for (name, sentence) in [
        ("docker", "Docker is not installed"),
        ("compose", "the compose plugin is too old"),
        ("ubuntu", "built on ubuntu 24.04"),
        ("debian", "a package of debian"),
        ("root", "it runs as root"),
        ("sonarr", "sonarr did not answer"),
        ("plex", "a sign-in with Plex"),
        ("bindings", "the bindings could not be read"),
    ] {
        let known = known(&called(name)).await;
        assert_eq!(said(&known, sentence), sentence, "{name}");
        let linked = format!("http://{name}:8096 did not answer");
        assert_eq!(
            said(&known, &linked),
            "http://<address-1>:8096 did not answer",
            "{name}"
        );
    }
}

#[tokio::test]
async fn a_machine_named_after_somebody_with_an_account_on_it_is_replaced_everywhere() {
    let known = known(&called("joop")).await;
    assert_eq!(
        said(&known, "joop did not answer"),
        "<address-1> did not answer"
    );
}

#[tokio::test]
async fn a_bundle_of_a_machine_called_docker_still_says_what_was_checked() {
    let bundle = collect(&called("docker"), "0.20.0", &Wanted::default()).await;
    let pieces = bundle.iter().flat_map(|bundle| &bundle.pieces);
    let diagnosis: String = pieces
        .filter(|piece| piece.name == "diagnosis.txt")
        .map(|piece| piece.body.clone())
        .collect();
    assert!(diagnosis.contains("Docker engine"), "{diagnosis}");
}

/// What the check `check` found, under `title`.
fn found(check: &str, title: &str) -> Finding {
    Finding::in_category(
        Category::Environment,
        check,
        title,
        Verdict::Pass { note: None },
    )
}

#[test]
fn only_a_check_there_is_one_of_gives_the_words_of_its_title() {
    let findings = [
        found("environment.engine", "Docker engine"),
        found("providers.usenet.anna", "The account of Anna"),
        found("a-plugin:check", "The attic"),
    ];
    assert_eq!(checks_of(&findings), ["Docker engine"]);
}

#[tokio::test]
async fn a_title_of_one_ordinary_word_with_a_sign_is_found_as_it_is_written_and_not_in_a_sentence()
{
    let names = crate::bundle::names::Names::of(
        &[(crate::bundle::names::Kind::Title, "Don't".to_owned())],
        &[],
    );
    let read = |text| names.replaced(text, crate::bundle::Filenames::Replaced);
    assert_eq!(read("Don't was added"), "<title-1> was added");
    let sentence = "services that don't answer";
    assert_eq!(read(sentence), sentence);
}
