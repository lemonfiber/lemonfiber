use std::sync::Arc;

use lemonfiber_fixtures::pulled::Pulled;
use lemonfiber_fixtures::registered::Registered;

use super::said;
use crate::app::Ctx;
use crate::test_support::a_context;

const GUARD: &str = "example.invalid/guard:1@sha256:4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945";

/// A machine holding no image, whose registry answers each to weigh `weight`.
fn machine(weight: Result<u64, String>) -> Ctx {
    a_context()
        .build()
        .with_images(Pulled::holding(Vec::new()))
        .with_registry(Arc::new(Registered::weighing(weight)))
}

#[tokio::test]
async fn each_image_a_try_downloads_is_named_with_its_size() {
    let told = said(&machine(Ok(15_000_000)), GUARD).await;

    assert!(
        told.as_ref().is_some_and(|told| {
            told.contains("downloads example.invalid/guard:1 (15 MB) and ghcr.io/")
                && !told.contains("sha256")
        }),
        "{told:?}"
    );
}

#[tokio::test]
async fn an_image_whose_size_no_registry_gives_is_named_all_the_same() {
    let told = said(&machine(Err("no answer".to_owned())), GUARD).await;

    assert!(
        told.as_ref().is_some_and(|told| {
            told.contains("example.invalid/guard:1 (its size is not known: no answer)")
        }),
        "{told:?}"
    );
}
