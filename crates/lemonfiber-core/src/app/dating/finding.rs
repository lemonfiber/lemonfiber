//! Finding the version that wrote the data in one directory.

use std::path::Path;
use std::time::Duration;

use lemonfiber_manifest::container::{Asked, Data};
use lemonfiber_manifest::version::{against, Standing};

use super::{noting, Found};
use crate::app::Ctx;
use crate::migration::image::{repository, standing_on};
use crate::plugin::Placed;
use crate::ports::docker::{Container, Image, Lifecycle, Published};
use crate::ports::http::{Method, Request};

/// How long a server is given to say its version.
const ANSWERED_WITHIN: Duration = Duration::from_secs(5);

/// A version nothing was released as, which every version is ordered against.
const UNRELEASED: &str = "0";

/// Where Docker Desktop shows the machine's own files inside its virtual machine.
const DESKTOP: &str = "/host_mnt";

/// The version that wrote the data at `directory`, which `placed` would start on, where
/// `was` is the service of the version of its plugin it replaces.
pub(super) async fn found(
    ctx: &Ctx,
    (placed, data): (&Placed, &Data),
    was: Option<&Placed>,
    directory: &Path,
) -> Found {
    let images = ctx.seams.images.images().await.unwrap_or_default();
    let containers = on(ctx, &images, &placed.image, directory).await;
    if let Some(version) = answered(ctx, &containers, placed, data.asked.as_ref()).await {
        return Found::Wrote(version);
    }
    let Ok(mut noted) = noting::noted(ctx) else {
        return Found::Unsaid;
    };
    let noted = noted
        .remove(&placed.service)
        .map(|started| started.called)
        .or_else(|| was.map(|was| was.tag.clone()))
        .filter(|version| is_one(version));
    let standing = containers
        .iter()
        .find_map(|one| standing_on(&images, &one.project, &placed.image))
        .filter(|version| is_one(version));
    match (noted, standing) {
        (Some(noted), Some(standing)) if against(&noted, &standing) != Standing::Same => {
            Found::Contradicted { noted, standing }
        }
        (Some(version), _) | (None, Some(version)) => Found::Wrote(version),
        (None, None) => Found::Unsaid,
    }
}

/// Whether `text` is a version, which `latest` is not.
pub(super) fn is_one(text: &str) -> bool {
    against(text, UNRELEASED) != Standing::Untellable
}

/// Every container of `image` with `directory` mounted into it, whichever project it is of.
async fn on(ctx: &Ctx, images: &[Image], image: &str, directory: &Path) -> Vec<Container> {
    let mut projects: Vec<&str> = images
        .iter()
        .filter(|one| one.tags.iter().any(|tag| repository(tag) == image))
        .flat_map(|one| one.projects.iter().map(String::as_str))
        .chain(std::iter::once(ctx.settings.project.as_str()))
        .collect();
    projects.sort_unstable();
    projects.dedup();
    let directory = directory
        .canonicalize()
        .unwrap_or_else(|_| directory.to_path_buf());
    let mut found = Vec::new();
    for project in projects {
        let containers = ctx.seams.engine.list(project).await.unwrap_or_default();
        found.extend(containers.into_iter().filter(|one| {
            !one.one_off
                && one
                    .mounts
                    .iter()
                    .any(|mounted| same(&mounted.source, &directory))
        }));
    }
    found
}

/// Whether `source`, as the engine names a mount, is `directory`.
fn same(source: &Path, directory: &Path) -> bool {
    source == directory
        || source
            .strip_prefix(DESKTOP)
            .is_ok_and(|within| Path::new("/").join(within) == *directory)
}

/// The version the one of `containers` that runs says it is, where it is asked and says one.
pub(super) async fn answered(
    ctx: &Ctx,
    containers: &[Container],
    placed: &Placed,
    asked: Option<&Asked>,
) -> Option<String> {
    let asked = asked?;
    let private = placed
        .listens
        .or_else(|| placed.reached.as_ref().map(crate::plugin::Reached::port))?;
    for published in containers
        .iter()
        .filter(|one| one.lifecycle == Lifecycle::Running)
        .filter_map(|one| one.published.iter().find(|port| port.private == private))
    {
        if let Some(version) = said(ctx, published, asked).await {
            return Some(version);
        }
    }
    None
}

/// The version the server answering at `published` says it is.
async fn said(ctx: &Ctx, published: &Published, asked: &Asked) -> Option<String> {
    let address = if published.address.is_unspecified() {
        std::net::IpAddr::from(std::net::Ipv4Addr::LOCALHOST)
    } else {
        published.address
    };
    let at = std::net::SocketAddr::new(address, published.port);
    let request = Request {
        method: Method::Get,
        url: format!("http://{at}{}", asked.path),
        headers: Vec::new(),
        body: None,
        pinned: None,
        deadline: Some(ANSWERED_WITHIN),
    };
    let response = ctx.seams.http.send(&request).await.ok()?;
    if !response.is_success() {
        return None;
    }
    let answer: serde_json::Value = serde_json::from_str(&response.body).ok()?;
    let version = answer.get(&asked.field)?.as_str()?;
    is_one(version).then(|| version.to_owned())
}
