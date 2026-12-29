use lemonfiber_ports::http::Response;
use lemonfiber_ports::registry::{Image, Registry, Unanswerable};

use super::MOST_REFERRERS;
use crate::registry::served::tests::{answered, named, serving};
use crate::registry::Oci;

/// The image every case asks about, which nothing a case serves is named by.
const FENCE: &str = "sha256:576d29f760265a306268de7db049e4f382b3e866c4c4553872ed0f91c563a378";

/// The artifact type and layer media type of a Sigstore bundle.
const BUNDLE: &str = "application/vnd.dev.sigstore.bundle.v0.3+json";

fn fence() -> Image {
    Image::new("ghcr.io/lemonfiber/fence", FENCE)
}

/// A referrer's manifest carrying `bundle` as its one layer of `kind`, and the routes
/// serving both.
fn referred(bundle: &str, kind: &str) -> (String, Vec<(String, Response)>) {
    let manifest = format!(
        r#"{{"schemaVersion":2,"artifactType":"{kind}","layers":[{{"mediaType":"{kind}","digest":"{}","size":{}}}],"subject":{{"digest":"{FENCE}"}}}}"#,
        named(bundle),
        bundle.len()
    );
    let routes = vec![
        (named(&manifest), answered(200, &[], &manifest)),
        (named(bundle), answered(200, &[], bundle)),
    ];
    (named(&manifest), routes)
}

/// A list of referrers naming each of `manifests` with its artifact type.
fn listing(manifests: &[(String, &str)]) -> String {
    let listed: Vec<String> = manifests
        .iter()
        .map(|(digest, kind)| format!(r#"{{"digest":"{digest}","artifactType":"{kind}"}}"#))
        .collect();
    format!(
        r#"{{"schemaVersion":2,"manifests":[{}]}}"#,
        listed.join(",")
    )
}

/// Each bundle the referrers tag schema lists is read where the referrers API is not
/// served, and a referrer carrying something else is passed over unfetched.
#[tokio::test]
async fn the_bundles_the_referrers_tag_lists_are_read_where_no_referrers_api_is_served() {
    let (bundle, mut routes) = referred("the bundle", BUNDLE);
    let (sbom, sbom_routes) = referred("an sbom", "application/spdx+json");
    routes.extend(sbom_routes);
    let tag = FENCE.replacen(':', "-", 1);
    routes.push((
        format!("manifests/{tag}"),
        answered(
            200,
            &[],
            &listing(&[(bundle, BUNDLE), (sbom, "application/spdx+json")]),
        ),
    ));
    let http = serving(routes);

    assert_eq!(
        Oci::new(http.clone()).attestations(&fence()).await,
        Ok(vec!["the bundle".to_owned()])
    );
    assert!(http.asked_for(&format!("referrers/{FENCE}")));
    assert!(!http.asked_for(&named("an sbom")));
}

/// Where the referrers API answers, the tag is never asked, and a bundle it lists by the
/// type of its empty configuration is read by what its manifest carries.
#[tokio::test]
async fn the_referrers_api_is_read_first_where_it_is_served() {
    let (bundle, mut routes) = referred("the bundle", BUNDLE);
    routes.push((
        format!("referrers/{FENCE}"),
        answered(
            200,
            &[],
            &listing(&[(bundle, "application/vnd.oci.empty.v1+json")]),
        ),
    ));
    let http = serving(routes);

    assert_eq!(
        Oci::new(http.clone()).attestations(&fence()).await,
        Ok(vec!["the bundle".to_owned()])
    );
    assert!(!http.asked_for("manifests/sha256-"));
}

/// A registry serving neither list says nothing refers to the image, which is an answer.
#[tokio::test]
async fn nothing_referring_to_an_image_is_an_empty_answer() {
    assert_eq!(
        Oci::new(serving(Vec::new())).attestations(&fence()).await,
        Ok(Vec::new())
    );
}

/// Every way a list or a bundle cannot be read is the question not having been put.
#[tokio::test]
async fn a_list_or_bundle_that_cannot_be_read_is_unanswerable() {
    let referrers = format!("referrers/{FENCE}");
    let (bundle, mut swapped) = referred("the bundle", BUNDLE);
    if let Some((fragment, _)) = swapped.get_mut(1) {
        *fragment = named("another bundle");
    }
    swapped.push((
        referrers.clone(),
        answered(200, &[], &listing(&[(bundle, BUNDLE)])),
    ));
    let many: Vec<(String, &str)> = (0..=MOST_REFERRERS)
        .map(|at| (named(&at.to_string()), BUNDLE))
        .collect();
    let cases = [
        (
            vec![(referrers.clone(), answered(500, &[], ""))],
            format!("https://ghcr.io/v2/lemonfiber/fence/referrers/{FENCE} answered 500"),
        ),
        (
            vec![(referrers.clone(), answered(200, &[], "not json"))],
            "answered no JSON".to_owned(),
        ),
        (
            vec![(referrers.clone(), answered(200, &[], "{}"))],
            "its referrers name no manifests".to_owned(),
        ),
        (
            vec![(
                referrers.clone(),
                answered(200, &[], &listing(&[("sha256:short".to_owned(), BUNDLE)])),
            )],
            "a referrer names no sha256 digest".to_owned(),
        ),
        (
            vec![(referrers.clone(), answered(200, &[], &listing(&many)))],
            format!(
                "it lists {} referrers, and a read holds {MOST_REFERRERS}",
                MOST_REFERRERS + 1
            ),
        ),
        (swapped, "answered 404".to_owned()),
    ];
    for (routes, why) in cases {
        let read: Result<Vec<String>, Unanswerable> =
            Oci::new(serving(routes)).attestations(&fence()).await;
        assert!(
            read.as_ref()
                .is_err_and(|unanswerable| unanswerable.to_string().contains(&why)),
            "{why}: {read:?}"
        );
    }
}
