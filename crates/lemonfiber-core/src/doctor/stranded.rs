//! Whether each service that runs as the operator's ids owns its own files, and whether
//! lemonfiber still reads what it keeps beside them.

use async_trait::async_trait;

use super::storage::{writable, MAPPED_AWAY};
use super::{Category, Check, Finding, Reported, Verdict};
use crate::app::project::Stranded;
use crate::app::Ctx;
use crate::error::codes::storage::FILES_OUT_OF_REACH;
use crate::error::{Problem, Remedy};

/// The name this check and anything answering it share.
const CHECK: &str = "storage.service-files";

/// The heading an operator reads this under.
const TITLE: &str = "The services' own files";

/// Compares the owner of each such service's directories with the user it runs as.
pub(crate) struct StrandedCheck {
    /// The machine asked.
    ctx: Ctx,
}

impl StrandedCheck {
    /// A check of the machine `ctx` is.
    #[must_use]
    pub(crate) const fn new(ctx: Ctx) -> Self {
        Self { ctx }
    }

    /// Each service one of whose own directories it cannot write, or whose owner could not be
    /// read.
    async fn stranded(&self) -> Vec<Stranded> {
        let mut found = Vec::new();
        for mut one in crate::app::project::stranded(&self.ctx, &[], None).await {
            let mut kept = Vec::new();
            for directory in std::mem::take(&mut one.directories) {
                let path = std::path::Path::new(&directory);
                let owner = self.ctx.seams.filesystem.ownership(path).await;
                if !owner.is_some_and(|owner| writable(owner, one.uid, one.gid)) {
                    kept.push(directory);
                }
            }
            one.directories = kept;
            if !(one.directories.is_empty() && one.unread.is_empty()) {
                found.push(one);
            }
        }
        found
    }

    /// What reading the owners came to.
    async fn verdict(&self) -> Verdict {
        if !self.ctx.environment.ownership_is_real() {
            return Verdict::Skipped {
                reason: MAPPED_AWAY.to_owned(),
            };
        }
        let stranded = self.stranded().await;
        let typed = crate::app::project::giving_back(&self.ctx, &stranded).await;
        let theirs: Vec<&str> = stranded
            .iter()
            .filter(|one| !one.directories.is_empty())
            .map(|one| one.service.as_str())
            .collect();
        let services = (!theirs.is_empty()).then(|| {
            format!(
                "These services cannot write their own files, which another user owns: {}",
                theirs.join(", ")
            )
        });
        let said: Vec<String> = services
            .into_iter()
            .chain(crate::app::project::locked_out(&self.ctx, None))
            .collect();
        if !said.is_empty() {
            let problem = Problem::declared(FILES_OUT_OF_REACH, said.join(". "));
            return Verdict::Fail(if typed.is_empty() {
                problem
            } else {
                problem.or_try(
                    Remedy::new("Or give the services their files, typing these in order")
                        .with_detail(typed.join("; ")),
                )
            });
        }
        if stranded.is_empty() {
            return Verdict::Pass { note: None };
        }
        let unread: Vec<&str> = stranded
            .iter()
            .flat_map(|one| &one.unread)
            .map(String::as_str)
            .collect();
        Verdict::Unverified {
            reason: format!("who owns these could not be read: {}", unread.join(", ")),
            remedy: Remedy::new("Check that lemonfiber may read them, then check again"),
        }
    }
}

#[async_trait]
impl Check for StrandedCheck {
    fn category(&self) -> Category {
        Category::Storage
    }

    async fn run(&self) -> Vec<Finding> {
        vec![Finding::in_category(
            Category::Storage,
            CHECK,
            TITLE,
            self.verdict().await,
        )]
    }

    fn reports(&self) -> Option<Reported> {
        Some(Reported {
            check: CHECK.to_owned(),
            service: None,
            origin: crate::origin::Origin::Bundled,
        })
    }
}
