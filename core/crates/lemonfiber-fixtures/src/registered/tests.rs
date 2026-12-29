use lemonfiber_ports::registry::{Built, Image, Registry as _, Tagged};

use super::{Registered, REVISION};

const REPOSITORY: &str = "ghcr.io/lemonfiber/lemonfiber";
const DIGEST: &str = "sha256:4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945";

#[tokio::test]
async fn a_registry_offers_no_signature_for_any_image() {
    let offered = Registered::publishing(DIGEST)
        .signatures(&Image::new(REPOSITORY, DIGEST))
        .await;

    assert_eq!(offered, Ok(Vec::new()));
}

#[tokio::test]
async fn a_registry_answers_its_digest_and_records_each_tag_asked() {
    let registry = Registered::publishing(DIGEST);
    let first = Tagged::new(REPOSITORY, "1.0.0");
    let second = Tagged::new(REPOSITORY, "1.0.1");

    assert_eq!(registry.digest(&first).await, Ok(Some(DIGEST.to_owned())));
    assert_eq!(registry.digest(&second).await, Ok(Some(DIGEST.to_owned())));

    assert_eq!(registry.asked(), vec![first, second]);
}

#[tokio::test]
async fn an_unpublished_registry_answers_nothing() {
    let tagged = Tagged::new(REPOSITORY, "1.0.0");

    assert_eq!(Registered::unpublished().digest(&tagged).await, Ok(None));
}

#[tokio::test]
async fn an_unreachable_registry_keeps_its_reason_about_the_tag() {
    let tagged = Tagged::new(REPOSITORY, "1.0.0");

    let refused = Registered::unreachable("connection refused")
        .digest(&tagged)
        .await;

    assert!(refused.is_err_and(|why| why.asked == "1.0.0" && why.reason == "connection refused"));
}

#[tokio::test]
async fn a_registry_says_each_image_it_publishes_was_built_from_one_commit_and_records_each_asked()
{
    let registry = Registered::publishing(DIGEST);
    let image = Image::new(REPOSITORY, DIGEST);

    assert_eq!(
        registry.revision(&image).await,
        Ok(Some(REVISION.to_owned()))
    );

    assert_eq!(registry.inspected(), vec![image]);
}

#[tokio::test]
async fn a_registry_answers_the_revision_it_was_given_or_keeps_its_reason_about_the_image() {
    let image = Image::new(REPOSITORY, DIGEST);

    assert_eq!(
        Registered::revised(DIGEST, Ok(None)).revision(&image).await,
        Ok(None)
    );
    let refused = Registered::revised(DIGEST, Err("connection refused"))
        .revision(&image)
        .await;
    assert!(refused.is_err_and(|why| why.asked == DIGEST && why.reason == "connection refused"));
}

#[tokio::test]
async fn a_registry_answers_the_build_provenance_it_was_given_or_keeps_its_reason_about_the_image()
{
    let image = Image::new(REPOSITORY, DIGEST);
    let built = Built {
        images: vec![DIGEST.to_owned()],
        statements: Vec::new(),
        beyond: None,
    };

    assert_eq!(
        Registered::attesting(Ok(built.clone())).built(&image).await,
        Ok(built)
    );
    let refused = Registered::attesting(Err("connection refused"))
        .built(&image)
        .await;
    assert!(refused.is_err_and(|why| why.asked == DIGEST && why.reason == "connection refused"));
    assert_eq!(
        Registered::publishing(DIGEST).built(&image).await,
        Ok(Built::default())
    );
}

#[tokio::test]
async fn a_registry_answers_the_sigstore_bundles_it_was_given() {
    let image = Image::new(REPOSITORY, DIGEST);
    let bundling = Registered::bundling(Ok(Vec::new()), Ok(vec!["a bundle".to_owned()]));
    let unreachable = Registered::bundling(Ok(Vec::new()), Err("connection refused"));

    assert_eq!(
        bundling.attestations(&image).await,
        Ok(vec!["a bundle".to_owned()])
    );
    assert_eq!(bundling.signatures(&image).await, Ok(Vec::new()));
    assert!(unreachable.attestations(&image).await.is_err());
    assert_eq!(
        Registered::publishing(DIGEST).attestations(&image).await,
        Ok(Vec::new())
    );
}
