//! The Sigstore bundles a registry lists as referring to an image: the OCI referrers it
//! answers for the image's digest, or, where it serves no referrers API, the image index
//! the referrers tag schema publishes under `sha256-<hex>`.
//!
//! Each referrer's manifest is read, since a list may name a bundle by the media type of
//! its empty configuration rather than by its own artifact type, and the layer of each
//! that carries a Sigstore bundle is fetched: the manifest and the layer each held to the
//! digest it is named by, to [`LARGEST_MANIFEST`] and to [`LARGEST_BUNDLE`]. A list of
//! referrers longer than [`LARGEST_MANIFEST`], or naming more than [`MOST_REFERRERS`], is
//! unanswerable rather than read in part.

use lemonfiber_ports::http::Http;
use lemonfiber_ports::registry::{is_digest, Image, Unanswerable};

use super::building::LARGEST_MANIFEST;
use super::served::{by_digest, json_by_digest};
use super::{addressed, authorised_within, ANYTHING, MANIFESTS};

/// The most referrers read for one image.
pub(crate) const MOST_REFERRERS: usize = 16;

/// The largest Sigstore bundle read, in bytes.
pub(crate) const LARGEST_BUNDLE: usize = 256 * 1024;

/// What every Sigstore bundle's media type starts with.
const BUNDLE: &str = "application/vnd.dev.sigstore.bundle";

/// What a registry is told this build will accept for a list of referrers.
const INDEX: &str = "application/vnd.oci.image.index.v1+json";

/// Every Sigstore bundle the registry lists as referring to `image`, as served.
pub(super) async fn attestations(
    reaching: &dyn Http,
    image: &Image,
) -> Result<Vec<String>, Unanswerable> {
    read(reaching, image)
        .await
        .map_err(|why| Unanswerable::about(image, &why))
}

/// The same, with why it stopped where it did.
async fn read(reaching: &dyn Http, image: &Image) -> Result<Vec<String>, String> {
    let (host, path) = addressed(&image.repository);
    let mut held = None;
    let Some(listed) = referrers(reaching, (&host, &path), &image.digest, &mut held).await? else {
        return Ok(Vec::new());
    };
    let referring = listed
        .get("manifests")
        .and_then(serde_json::Value::as_array)
        .ok_or("its referrers name no manifests")?;
    if referring.len() > MOST_REFERRERS {
        return Err(format!(
            "it lists {} referrers, and a read holds {MOST_REFERRERS}",
            referring.len()
        ));
    }
    let mut read = Vec::new();
    for referrer in referring {
        let digest = named(referrer).ok_or("a referrer names no sha256 digest")?;
        let manifest = json_by_digest(
            reaching,
            (
                &host,
                &format!("https://{host}/v2/{path}/manifests/{digest}"),
                MANIFESTS,
            ),
            (digest, Some(LARGEST_MANIFEST)),
            &mut held,
        )
        .await?;
        let Some(layer) = manifest
            .get("layers")
            .and_then(serde_json::Value::as_array)
            .and_then(|layers| layers.iter().find(|layer| is_bundle(layer)))
        else {
            continue;
        };
        let layer = named(layer).ok_or("a bundle's layer names no sha256 digest")?;
        read.push(
            by_digest(
                reaching,
                (
                    &host,
                    &format!("https://{host}/v2/{path}/blobs/{layer}"),
                    ANYTHING,
                ),
                (layer, Some(LARGEST_BUNDLE)),
                &mut held,
            )
            .await?,
        );
    }
    Ok(read)
}

/// The list of what refers to `digest` in the repository at `path` on `host`: the
/// referrers API's, else the referrers tag schema's, and nothing where neither is served.
async fn referrers(
    reaching: &dyn Http,
    (host, path): (&str, &str),
    digest: &str,
    held: &mut Option<String>,
) -> Result<Option<serde_json::Value>, String> {
    let asked = [
        format!("https://{host}/v2/{path}/referrers/{digest}"),
        format!(
            "https://{host}/v2/{path}/manifests/{}",
            digest.replacen(':', "-", 1)
        ),
    ];
    for url in asked {
        let answer =
            authorised_within(reaching, (host, &url, INDEX), Some(LARGEST_MANIFEST), held).await?;
        if answer.status == 404 {
            continue;
        }
        if !answer.is_success() {
            return Err(format!("{url} answered {}", answer.status));
        }
        return serde_json::from_str(&answer.body)
            .map(Some)
            .map_err(|why| format!("{url} answered no JSON: {why}"));
    }
    Ok(None)
}

/// Whether `layer` is a Sigstore bundle.
fn is_bundle(layer: &serde_json::Value) -> bool {
    layer
        .get("mediaType")
        .and_then(serde_json::Value::as_str)
        .is_some_and(|kind| kind.starts_with(BUNDLE))
}

/// The sha256 digest `descriptor` names.
fn named(descriptor: &serde_json::Value) -> Option<&str> {
    descriptor
        .get("digest")
        .and_then(serde_json::Value::as_str)
        .filter(|digest| is_digest(digest))
}

#[cfg(test)]
mod tests;
