use super::*;

/// An adapter says of itself what it offers exactly as its manifest does, down to why no
/// recording shows an operation, or it is not installed.
#[tokio::test]
async fn an_adapter_offering_otherwise_than_its_manifest_says_is_not_installed() {
    let offering = |why: &str| {
        format!(
            r#""offers":{{"media.serve@1":{{"operations":["title"],"unshown":{{"title":"{why}"}}}}}}"#
        )
    };
    for (name, says, came) in [
        ("adapter-offers", offering("it needs a licence"), "passed"),
        (
            "adapter-offers-nothing",
            r#""offers":{}"#.to_owned(),
            "failed",
        ),
        ("adapter-offers-else", offering("it is too old"), "failed"),
    ] {
        let told = about(r#"["media.serve@1"]"#, UPSTREAM).replacen(
            "\"upstream\"",
            &format!("{says},\"upstream\""),
            1,
        );
        let ctx = answering_as(
            name,
            &[("komga-adapter", "127.0.0.1", 8080)],
            &told,
            lemonfiber_fixtures::http::Answer::reply(401, ""),
        );
        let manifest = speaking().replace(
            "fronts      = \"komga\"\n",
            "fronts      = \"komga\"\noffers      = { \"media.serve@1\" = { operations = \
             [\"title\"], unshown = { title = \"it needs a licence\" } } }\n",
        );

        let said = verdicts(installing(&ctx, &source(name, &manifest)).await);

        assert_eq!(
            said.iter()
                .map(|verdict| came_to(verdict.as_ref()))
                .collect::<Vec<_>>(),
            ["passed", came],
            "{name}: {said:?}"
        );
        assert!(
            came == "passed"
                || said.last().is_some_and(|verdict| matches!(
                    verdict,
                    Some(Verdict::Failed { faults }) if faults.iter().any(|one| one.contains(
                        "it does not say of \"media.serve@1\" what its manifest does"
                    ))
                )),
            "{name}: {said:?}"
        );
    }
}
