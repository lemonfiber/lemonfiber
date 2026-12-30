//! Whether the operator's own media server sees the folders the stack keeps its media in.

use std::sync::Arc;

use async_trait::async_trait;

use super::{Category, Check, Finding, Verdict};
use crate::error::codes::connect::FOLDER_NOT_SEEN;
use crate::error::{Problem, Remedy};
use crate::model::{ConnectionFolder, FolderSight};

/// The name this check's summary carries, and the family each folder's finding sits in.
pub(crate) const CHECK: &str = "services.own-folders";

/// The heading the summary is read under.
const TITLE: &str = "Your own media server sees lemonfiber's media folders";

/// The operator's own server, asked about the stack's media folders.
#[async_trait]
pub trait Seeing: Send + Sync {
    /// Each media folder of the stack, and whether that server sees it.
    async fn folders(&self) -> Vec<ConnectionFolder>;
}

/// Asks the operator's own server whether it sees each media folder of the stack.
pub struct OwnFoldersCheck {
    /// The service that server stands in the place of and the server, where one is connected.
    server: Option<(String, Arc<dyn Seeing>)>,
}

impl OwnFoldersCheck {
    /// A check over `server`, by the service it stands in the place of.
    #[must_use]
    pub const fn new(server: Option<(String, Arc<dyn Seeing>)>) -> Self {
        Self { server }
    }
}

#[async_trait]
impl Check for OwnFoldersCheck {
    fn category(&self) -> Category {
        Category::Services
    }

    async fn run(&self) -> Vec<Finding> {
        ran(self).await
    }
}

/// What the server says of each folder.
async fn ran(check: &OwnFoldersCheck) -> Vec<Finding> {
    let Some((service, server)) = &check.server else {
        return vec![skipped("no media server of your own is connected")];
    };
    let folders = server.folders().await;
    if folders.is_empty() {
        return vec![skipped("the stack keeps no media folder").about(service)];
    }
    folders
        .iter()
        .map(|folder| found(folder).about(service))
        .collect()
}

/// That there is nothing to ask, for `reason`.
fn skipped(reason: &str) -> Finding {
    Finding::in_category(
        Category::Services,
        CHECK,
        TITLE,
        Verdict::Skipped {
            reason: reason.to_owned(),
        },
    )
}

/// What `folder` comes to.
fn found(folder: &ConnectionFolder) -> Finding {
    let named = folder.path.rsplit(['/', '\\']).next().unwrap_or_default();
    let verdict = match folder.seen {
        FolderSight::Seen if folder.libraries.is_empty() => Verdict::Pass {
            note: Some(format!(
                "it sees {}, and no library there reads it{}",
                folder.there,
                as_written(folder.compared_exactly)
            )),
        },
        FolderSight::Seen => Verdict::Pass {
            note: Some(format!(
                "{} is read there by {}",
                folder.there,
                folder.libraries.join(", ")
            )),
        },
        FolderSight::NotSeen => Verdict::Warn(not_seen(folder)),
        FolderSight::Empty => Verdict::Skipped {
            reason: format!(
                "{} holds no file yet, so it can't be told whether that server sees it",
                folder.path
            ),
        },
        FolderSight::NotAsked => Verdict::Unverified {
            reason: format!(
                "your server was not asked about {}, or did not answer",
                folder.there
            ),
            remedy: Remedy::new("Check that your own media server is on and let lemonfiber in")
                .with_detail("lemonfiber media-server"),
        },
    };
    Finding::in_category(
        Category::Services,
        &format!("services.own-folders.{named}"),
        &format!("Your own media server sees {}", folder.path),
        verdict,
    )
}

/// What is added where no library was told to read a folder and paths were compared `exactly`.
const fn as_written(exactly: bool) -> &'static str {
    if exactly {
        ". Your server doesn't say which system it runs on, so paths were compared exactly: capital \
         letters and slashes count"
    } else {
        ""
    }
}

/// A folder that server does not see.
fn not_seen(folder: &ConnectionFolder) -> Problem {
    Problem::new(
        FOLDER_NOT_SEEN,
        format!(
            "your own media server does not see what is in {}",
            folder.path
        ),
        format!(
            "It was asked at {}. What lemonfiber puts in that folder does not show up there",
            folder.there
        ),
        Remedy::new("Say which path your server knows lemonfiber's media folder under")
            .with_detail("lemonfiber media-server folder <path>"),
    )
}

#[cfg(test)]
mod tests;
