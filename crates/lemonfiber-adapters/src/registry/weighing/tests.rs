use lemonfiber_ports::http::Response;
use lemonfiber_ports::registry::Image;

use super::weighed;
use crate::registry::served::tests::{answered, named, serving};

const REPOSITORY: &str = "ghcr.io/example/guard";

/// What a machine of the architecture `on` is told `body`, pinned by its digest, weighs, with
/// `others` served beside it.
async fn asked(body: &str, others: &[&str], on: &str) -> Result<u64, String> {
    let mut routes: Vec<(String, Response)> = vec![(named(body), answered(200, &[], body))];
    routes.extend(
        others
            .iter()
            .map(|other| (named(other), answered(200, &[], other))),
    );
    let registry = serving(routes);
    weighed(&*registry, &Image::new(REPOSITORY, &named(body)), on).await
}

#[tokio::test]
async fn an_image_weighs_the_layers_of_the_one_for_this_architecture() {
    let amd = r#"{"layers":[{"size":700},{"size":41}]}"#;
    let arm = r#"{"layers":[{"size":5}]}"#;
    let index = format!(
        r#"{{"manifests":[{{"digest":"{}","platform":{{"os":"unknown","architecture":"unknown"}}}},{{"digest":"{}","platform":{{"os":"linux","architecture":"amd64"}}}},{{"digest":"{}","platform":{{"os":"linux","architecture":"arm64"}}}}]}}"#,
        named("{}"),
        named(amd),
        named(arm),
    );

    assert_eq!(asked(&index, &[amd, arm], "x86_64").await, Ok(741));
    assert_eq!(asked(&index, &[amd, arm], "aarch64").await, Ok(5));
    assert!(asked(&index, &[amd, arm], "riscv64")
        .await
        .is_err_and(|why| why.contains("no image for riscv64")));
}

#[tokio::test]
async fn an_image_that_is_no_index_weighs_its_own_layers_and_one_without_sizes_is_not_known() {
    assert_eq!(
        asked(r#"{"layers":[{"size":3}]}"#, &[], "x86_64").await,
        Ok(3)
    );
    for (body, said) in [
        (r#"{"layers":[{"digest":"x"}]}"#, "declares no size"),
        (r#"{"config":{}}"#, "names no layers"),
    ] {
        assert!(asked(body, &[], "x86_64")
            .await
            .is_err_and(|why| why.contains(said)));
    }
}
