//! The images services run, told against the project on the disk.

use std::time::Duration;

use futures_util::future::OptionFuture;
use lemonfiber_ports::docker::Container;

use super::{written, Wanted};
use crate::app::Ctx;

/// What is told of the images some services run.
#[derive(Debug, Default)]
pub(crate) struct Images {
    /// Each service whose container runs another image than the project on the disk, with the
    /// operator's overlays over it, gives it.
    pub(crate) other: Vec<String>,
    /// Each service whose image could not be told.
    pub(crate) untold: Vec<String>,
}

/// How long is waited before what an engine did not tell is asked once more.
const ASKED_AGAIN: Duration = Duration::from_millis(500);

/// The images `services` run, asked once more where any could not be told.
pub(crate) async fn images_of(ctx: &Ctx, services: &[String]) -> Images {
    let read = images_read(ctx, services).await;
    if read.untold.is_empty() {
        return read;
    }
    tokio::time::sleep(ASKED_AGAIN).await;
    images_read(ctx, services).await
}

/// The images `services` run, as the engine tells them now.
async fn images_read(ctx: &Ctx, services: &[String]) -> Images {
    let mut read = Images::default();
    let Ok(listed) = ctx.seams.engine.list(&ctx.settings.project).await else {
        read.untold.extend(services.iter().cloned());
        return read;
    };
    let wanted = written(ctx).map(|(_, wanted, _)| wanted);
    let wanted = wanted.unwrap_or_default();
    for container in listed {
        if container.one_off || !services.contains(&container.service) {
            continue;
        }
        let one = wanted.get(&container.service);
        let one = one.map(|one| is_on(ctx, &container, one));
        match OptionFuture::from(one).await.flatten() {
            Some(true) => {}
            Some(false) => read.other.push(container.service),
            None => read.untold.push(container.service),
        }
    }
    read
}

/// Whether `container` runs the image `one` names; nothing where the engine does not tell
/// which image that is.
pub(super) async fn is_on(ctx: &Ctx, container: &Container, one: &Wanted) -> Option<bool> {
    let named = ctx.seams.images.identified(one.image.as_deref()?).await;
    Some(named.ok()?? == container.image_id)
}
