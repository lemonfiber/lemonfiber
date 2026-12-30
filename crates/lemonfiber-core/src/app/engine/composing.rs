//! Resolving the named forms into the Compose invocation an action runs, with the stack
//! materialised and the project written as the action writes it.

use super::super::project::picturing;
use super::super::Ctx;
use crate::error::{Diagnose, Problem};
use crate::model::StackEdit;
use crate::stack::closure::Plan;
use crate::stack::compose::{build, Action};

/// What resolving the forms into a runnable Compose command produced.
///
/// Named fields rather than a tuple because callers want different parts of it: a
/// pull takes the command alone, a lifecycle command takes four of the five, and a
/// switch is the one that needs the stack directory — building a second invocation
/// means telling Compose again where the project is.
pub(super) struct Composed {
    /// The stack's manifest, already read and validated.
    pub(super) manifest: lemonfiber_manifest::Manifest,
    /// What the named forms came to.
    pub(super) plan: Plan,
    /// The argument vector for the action that was asked for.
    pub(super) command: Vec<String>,
    /// The action the argument vector is for: the one asked for, less each service a start
    /// lemonfiber chose itself leaves out because the project holds it back.
    pub(super) action: Action,
    /// Where the materialised stack lives, which is where Compose reads it from.
    pub(super) stack: std::path::PathBuf,
    /// Stack files the operator had edited, preserved rather than overwritten.
    pub(super) stack_edits: Vec<StackEdit>,
    /// Each service the command runs, stops or takes away.
    pub(super) addressed: Vec<String>,
    /// The project the command runs.
    pub(super) project: crate::project::Project,
    /// The networks a start created and created again before writing the project.
    pub(super) networking: super::super::project::Networking,
    /// What a start takes away before it runs.
    pub(super) renewal: Renewal,
}

/// What a start takes away before it runs: the container of each service it reaches that
/// it creates again.
pub(crate) struct Renewal {
    /// Whether the action starts anything.
    starting: bool,
    /// The services it is aimed at.
    scope: Vec<String>,
    /// Each service whose container was on a network created again.
    displaced: Vec<String>,
    /// What the named forms came to.
    plan: Plan,
    /// Where the materialised stack lives.
    stack: std::path::PathBuf,
}

impl Renewal {
    /// Read each service's container, then, where this starts anything and is no
    /// rehearsal, give each dashboard it reaches the pictures its page shows, bring every
    /// container onto its networks and take away each one the start creates again; each
    /// service's container as it stood before.
    ///
    /// # Errors
    ///
    /// Where a picture could not be written, or a container the start creates again could not
    /// be taken away.
    pub(crate) async fn carried_out(
        &self,
        ctx: &Ctx,
    ) -> Result<super::recreated::Containers, Box<Problem>> {
        if !self.starting {
            return Ok(super::recreated::Containers::default());
        }
        let before = super::recreated::Containers::read(ctx).await;
        if !ctx.dry_run {
            let register = super::super::plugins::read(ctx)?;
            let showing = (register.installed(), None);
            picturing::renewed(ctx, showing, &self.scope, &self.displaced, |gone| {
                build(
                    &self.plan,
                    &ctx.settings,
                    &self.stack,
                    &Action::Remove(gone),
                    ctx.environment,
                )
            })
            .await?;
        }
        Ok(before)
    }
}

/// What `refused` says in one line, with the engine's words where it carries them.
pub(crate) fn worded(refused: &Problem) -> String {
    std::iter::once(refused.summary.as_str())
        .chain(refused.detail.as_deref())
        .collect::<Vec<_>>()
        .join(": ")
}

/// Each service `action` over the document of `project` keeps running, stops or takes away:
/// each it names, or everything the profiles of `plan` start, what `plan` holds first, less
/// each service that runs only on a schedule and each lemonfiber writes itself: a fence, an
/// egress and the pass service. What the project holds back is in none of them but where
/// `plan` activates the profile a stop reaches it by.
pub(super) fn touched(
    action: &Action,
    plan: &Plan,
    project: &crate::project::Project,
) -> Vec<String> {
    if let Some(named) = super::named(action) {
        return named;
    }
    let mut active = crate::project::document::active(&project.text, &plan.profiles);
    let mut left = crate::project::document::unkept(&project.text);
    left.extend(project.beside());
    active.retain(|service| !left.contains(service));
    let (mut held, brought): (Vec<String>, Vec<String>) = active
        .into_iter()
        .partition(|service| plan.services.contains(service));
    held.sort_by_key(|service| plan.services.iter().position(|one| one == service));
    held.extend(brought);
    held
}

/// `plan` as `action` runs it over `project`: one that stops or takes away everything the
/// plan holds activates what the project holds back from it too, since a container may
/// still run from before it was held back, and any other activates none of that.
pub(super) fn reached_by(action: &Action, plan: &Plan, project: &crate::project::Project) -> Plan {
    let mut acting = plan.clone();
    if super::named(action).is_none() && matches!(action, Action::Down | Action::Stop(_)) {
        acting.profiles = project.stopped_with(&plan.profiles);
    }
    acting
}

/// Each service `action` reaches: each it names, or everything `plan` holds with every other
/// service of the document `text` in a profile the plan activates, which the engine starts
/// with them.
pub(super) fn reaching(action: &Action, plan: &Plan, text: &str) -> Vec<String> {
    let mut reaching = super::addressed(action, plan);
    if super::named(action).is_none() {
        reaching.extend(
            crate::project::document::active(text, &plan.profiles)
                .into_iter()
                .filter(|service| !plan.services.contains(service)),
        );
    }
    reaching
}

/// Resolve the named forms to their plan and the `docker compose` argument vector
/// for `action`, materialising the stack so Compose can read it.
///
/// The shared prelude of every lifecycle command and of a streamed pull, so the two
/// build the exact same invocation for the same forms and their setup failures — an
/// unreadable manifest, a form that resolves to nothing, a stack that cannot be
/// written — read the same wherever they surface.
pub(super) async fn compose(
    ctx: &Ctx,
    forms: &[String],
    action: &Action,
    chooser: super::gate::Chooser,
) -> Result<Composed, Box<Problem>> {
    // First, because it is the one refusal that has to reach every path that builds
    // an invocation. An engine the reads cannot use must not become one the writes
    // do, and an invocation is exactly what a write is made of.
    super::remote::usable(ctx)?;
    if super::fetching::refused(ctx, action) {
        return Err(Box::new(super::fetching::refusal()));
    }
    let (manifest, mut plan) = super::resolved(ctx, forms)?;
    let record = ctx
        .settings
        .env_file
        .as_deref()
        .map(|env| env.with_file_name(crate::config::paths::MATERIALISED));
    // The one write on this path, and one a rehearsal must not make. Every lifecycle
    // command materialises the stack before it can build an invocation over it, and the
    // gate against running Compose sits below this — so without this a rehearsal that
    // ran nothing would already have written the whole stack out and rewritten the
    // record of what it wrote. The walk is the same walk either way; a rehearsal takes it
    // without the writing, which is where the edits it reports come from.
    let written = if ctx.dry_run {
        super::super::materialise::would_materialise
    } else {
        super::super::materialise::materialise
    };
    let (stack, mut edits) = written(
        ctx.seams.confined.as_ref(),
        ctx.stack,
        ctx.settings.stack_dir.as_deref(),
        record.as_deref(),
        &ctx.settings.unmanaged,
    )
    .map_err(|err| Box::new(err.problem()))?;
    let prepared =
        super::super::project::prepared(ctx, &manifest, &plan, super::starts(action)).await?;
    edits.extend(prepared.edits);
    plan.profiles.extend(prepared.hosting);
    let project = prepared.project;
    let installed = super::super::plugins::read(ctx)
        .map(|register| register.installed().to_vec())
        .unwrap_or_default();
    let accompanied = super::accompanied::carried(action, &installed, &|service| {
        super::holding::held(&project, service)
    });
    let left = (chooser == super::gate::Chooser::Leaving)
        .then(|| super::holding::leaving_held(&accompanied, &project));
    let joined = super::accompanied::joined(ctx, left.unwrap_or(accompanied), &project).await;
    let carried = super::egressed::carried(&joined, &project);
    let action = &carried;
    super::gate::gated(action, &project, chooser, &ctx.given_up, || {
        super::holding::wanting(ctx, &manifest)
    })?;
    super::unmet::refused(ctx, action, &project, &plan).await?;
    super::super::project::overlaid(ctx)?;
    let renewal = Renewal {
        starting: super::starts(action),
        scope: reaching(action, &plan, &project.text),
        displaced: prepared.networking.displaced.clone(),
        plan: plan.clone(),
        stack: stack.clone(),
    };
    let acting = reached_by(action, &plan, &project);
    let command = build(&acting, &ctx.settings, &stack, action, ctx.environment);
    Ok(Composed {
        manifest,
        plan,
        command,
        addressed: touched(action, &acting, &project),
        action: action.clone(),
        stack,
        stack_edits: edits,
        project,
        networking: prepared.networking,
        renewal,
    })
}
