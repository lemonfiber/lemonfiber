//! How much a machine downloads for one image: the layers of the image for its architecture, as
//! its manifest declares them.

use lemonfiber_ports::http::Http;
use lemonfiber_ports::registry::Image;
use serde_json::Value;

use super::served::json_by_digest;
use super::{addressed, INDEXES, MANIFESTS};

/// The bytes a machine of the architecture `on`, as Rust names it, downloads for `image`.
///
/// # Errors
///
/// Why it is not known.
pub(super) async fn weighed(reaching: &dyn Http, image: &Image, on: &str) -> Result<u64, String> {
    let (host, path) = addressed(&image.repository);
    let manifests = format!("https://{host}/v2/{path}/manifests");
    let mut held = None;
    let named = json_by_digest(
        reaching,
        (&host, &format!("{manifests}/{}", image.digest), INDEXES),
        (&image.digest, None),
        &mut held,
    )
    .await?;
    let Some(listed) = named.get("manifests").and_then(Value::as_array) else {
        return layers(&named);
    };
    let digest = listed
        .iter()
        .find(|entry| {
            entry.pointer("/platform/os").and_then(Value::as_str) == Some("linux")
                && entry
                    .pointer("/platform/architecture")
                    .and_then(Value::as_str)
                    == Some(architecture(on))
        })
        .and_then(|entry| entry.get("digest"))
        .and_then(Value::as_str)
        .ok_or_else(|| format!("its index lists no image for {}", architecture(on)))?;
    let manifest = json_by_digest(
        reaching,
        (&host, &format!("{manifests}/{digest}"), MANIFESTS),
        (digest, None),
        &mut held,
    )
    .await?;
    layers(&manifest)
}

/// The bytes of every layer `manifest` declares.
fn layers(manifest: &Value) -> Result<u64, String> {
    let layers = manifest
        .get("layers")
        .and_then(Value::as_array)
        .ok_or("its manifest names no layers")?;
    layers
        .iter()
        .map(|layer| layer.get("size").and_then(Value::as_u64))
        .try_fold(0_u64, |sum, size| sum.checked_add(size?))
        .ok_or_else(|| "a layer its manifest lists declares no size".to_owned())
}

/// The architecture `on`, as an image index names it.
fn architecture(on: &str) -> &str {
    match on {
        "x86_64" => "amd64",
        "aarch64" => "arm64",
        other => other,
    }
}

#[cfg(test)]
mod tests;
