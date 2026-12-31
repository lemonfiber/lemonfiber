//! A stream guard a plugin brings, handed what it enforces as it is installed and updated.

use super::*;

/// Every operation of `stream.guard`, refused without the key.
fn unkeyed() -> Vec<(&'static str, lemonfiber_fixtures::http::Answer)> {
    ["guard", "guarding", "certificate", "tried"]
        .into_iter()
        .map(|operation| {
            let path = lemonfiber_contract::path("stream.guard", 1, operation);
            (
                &*Box::leak(path.into_boxed_str()),
                lemonfiber_fixtures::http::Answer::reply(401, ""),
            )
        })
        .collect()
}

/// A guard whose envelope could not be made, the media server speaking no contract, is
/// installed and updated, and each act names that and the seed that hands it over.
#[tokio::test]
async fn an_install_and_an_update_say_a_guard_was_not_handed_what_it_enforces() {
    let name = "guard-unhanded";
    let manifest = speaking().replace("media.serve", "stream.guard");
    let mut answers = unkeyed();
    answers.extend([
        (
            "/api/v1/libraries",
            lemonfiber_fixtures::http::Answer::reply(200, "[]"),
        ),
        (
            "/lemonfiber/adapter/v1/about",
            lemonfiber_fixtures::http::Answer::reply(200, about(r#"["stream.guard@1"]"#, UPSTREAM)),
        ),
    ]);
    let mut ctx = proving(
        name,
        Arc::new(Recording::answering(Ok(spoke("")))),
        Fake::by_path(answers),
    );
    ctx.seams.engine = Arc::new(
        Reporting::holding(&["komga-adapter"], Lifecycle::Running, Health::Healthy)
            .publishing(&[("komga-adapter", "127.0.0.1", 8080)]),
    );
    let newer = manifest.replace(r#"version     = "1.0.0""#, r#"version     = "1.0.1""#);

    let installed = installing(&ctx, &source(name, &manifest)).await;
    let updated = updating(&ctx, &source("guard-unhanded-next", &newer)).await;

    for came in [report(installed), report(updated)] {
        let unsettled = came.map(|came| came.unsettled).unwrap_or_default();
        assert!(
            unsettled
                .iter()
                .any(|one| one.step == "The stream guard's envelope"
                    && one.why.contains("media.serve")
                    && one.remedy.detail.as_deref() == Some("lemonfiber seed")),
            "{unsettled:?}"
        );
    }
    assert_eq!(on(&ctx).await.as_deref(), Some("1.0.1"));
}
