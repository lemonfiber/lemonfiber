//! Setup's questions, put one step at a time through the dispatcher.
//!
//! The same steps a browser takes: where the walk stands, one answer, back one,
//! apply. The core proves each answer as it is recorded and says what it found; the
//! operator is asked what to do about a finding, and whatever they choose is another
//! step.

use lemonfiber_core::app::{dispatch, Command, Ctx, Outcome, SetupAction};
use lemonfiber_core::model::{BackgroundJob, SetupOutcome, StorageFinding, WizardReport};
use lemonfiber_core::prerequisites::PrerequisiteMap;
use lemonfiber_core::validate::{Validation, REFUSALS};
use lemonfiber_core::wizard::{Answer, Guarded, Indexer, Provider, Step, Vpn};
use lemonfiber_error::Problem;

use super::{CredentialChoice, Prompt};

/// How a walk through setup ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Walked {
    /// The reviewed answers were applied, with how each job this machine was asked to keep
    /// running then stands.
    Applied(Vec<BackgroundJob>),
    /// The operator saw the plan and chose not to apply it.
    Abandoned,
}

impl Walked {
    /// How the run ended as it is reported, with how each job stands.
    #[must_use]
    pub fn came_to(self) -> (SetupOutcome, Vec<BackgroundJob>) {
        match self {
            Self::Applied(jobs) => (SetupOutcome::Applied, jobs),
            Self::Abandoned => (SetupOutcome::Abandoned, Vec::new()),
        }
    }
}

/// Where setup stands on the machine `ctx` sets up, as the walk's first step reads it:
/// nothing where the dispatcher answered with something other than the walk.
///
/// # Errors
///
/// What the dispatcher refused the step with.
pub async fn standing(ctx: &Ctx) -> Result<Option<WizardReport>, Box<Problem>> {
    let answered = Box::pin(dispatch(Command::Setup(SetupAction::Where), ctx)).await?;
    Ok(walked_to(answered).ok())
}

/// Why a walk stopped short of its end.
#[derive(Debug)]
enum Ended {
    /// A step was refused.
    Refused(Box<Problem>),
    /// The dispatcher answered with something other than the walk, which ends it with
    /// nothing applied.
    Elsewhere,
}

impl From<Box<Problem>> for Ended {
    fn from(problem: Box<Problem>) -> Self {
        Self::Refused(problem)
    }
}

/// Where an answer leaves setup, where it is the walk's.
fn walked_to(answered: Outcome) -> Result<WizardReport, Ended> {
    match answered {
        Outcome::Wizard(report) => Ok(report),
        _ => Err(Ended::Elsewhere),
    }
}

/// How a walk that stopped short ended, as its caller is told.
fn ended(walked: Result<Walked, Ended>) -> Result<Walked, Box<Problem>> {
    match walked {
        Ok(walked) => Ok(walked),
        Err(Ended::Refused(problem)) => Err(problem),
        Err(Ended::Elsewhere) => Ok(Walked::Abandoned),
    }
}

/// One step of the walk, and where it leaves setup.
async fn step(ctx: &Ctx, action: SetupAction) -> Result<WizardReport, Ended> {
    walked_to(Box::pin(dispatch(Command::Setup(action), ctx)).await?)
}

/// Put every question still unanswered to `prompt`, from where `report` stands, and
/// apply the answers once the operator confirms what they come to.
///
/// # Errors
///
/// The refusal a step meets: an answer that does not apply here, an egress guard left
/// short, or an apply that failed and left its marker for recovery.
pub async fn walk(
    ctx: &Ctx,
    prompt: &dyn Prompt,
    report: WizardReport,
) -> Result<Walked, Box<Problem>> {
    ended(walking(ctx, prompt, report).await)
}

/// Each step from where `report` stands to the review, and the review.
async fn walking(
    ctx: &Ctx,
    prompt: &dyn Prompt,
    mut report: WizardReport,
) -> Result<Walked, Ended> {
    loop {
        let asked = report.asks && report.unanswered.contains(&report.at);
        report = match report.at {
            Step::Review => {
                located(ctx, &report).await;
                cautioned(ctx, &report).await;
                if !prompt.confirm(&report.plan) {
                    return Ok(Walked::Abandoned);
                }
                let applied = step(ctx, SetupAction::Apply).await?;
                return Ok(Walked::Applied(applied.background));
            }
            Step::Preflight if report.asks => {
                answer(ctx, Answer::House(prompt.house(&report.house))).await?
            }
            Step::Protocols if asked => {
                let protocols = prompt.protocols();
                prompt.prerequisites(&PrerequisiteMap::of(protocols));
                answer(ctx, Answer::Protocols(protocols)).await?
            }
            Step::Vpn if asked => answer(ctx, Answer::Vpn(vpn(prompt, &report))).await?,
            Step::DataLocation if asked => location(ctx, prompt).await?,
            Step::Credentials if asked => credentials(ctx, prompt).await?,
            Step::IndexerProtocol if asked => match prompt.indexer_protocol() {
                Some(protocol) => answer(ctx, Answer::IndexerProtocol(protocol)).await?,
                None => return Ok(Walked::Abandoned),
            },
            Step::Provider if asked => provider(ctx, prompt).await?,
            Step::ServiceUser if asked => {
                answer(ctx, Answer::ServiceUser(prompt.service_user())).await?
            }
            Step::Library if asked => answer(ctx, Answer::Library(prompt.library())).await?,
            Step::Household if asked => answer(ctx, Answer::Household(prompt.household())).await?,
            Step::Notifications if asked => {
                answer(ctx, Answer::Notifications(prompt.notifications())).await?
            }
            Step::Autostart if asked => answer(ctx, Answer::Autostart(prompt.autostart())).await?,
            Step::Watch if asked => answer(ctx, Answer::Watch(prompt.watch())).await?,
            _ => step(ctx, SetupAction::Next).await?,
        };
    }
}

/// Record `given` and move on.
async fn answer(ctx: &Ctx, given: Answer) -> Result<WizardReport, Ended> {
    step(ctx, SetupAction::Answer(given)).await
}

/// Whether a VPN carries the torrents, with what the guard asks of it where one does;
/// a no taken only once the operator has heard what it exposes.
fn vpn(prompt: &dyn Prompt, report: &WizardReport) -> Vpn {
    loop {
        if prompt.vpn() {
            return Vpn::Carrying(Guarded::asked(&report.guard, &mut |asking| {
                prompt.guard(asking)
            }));
        }
        if prompt.unprotected() {
            return Vpn::Absent;
        }
    }
}

/// Say which disk the data location is on, where `report` holds it.
async fn located(ctx: &Ctx, report: &WizardReport) {
    if let Some(disk) = &report.disk {
        ctx.narrator.say(&disk.said()).await;
    }
}

/// Say what Docker says of the engine's version, where `report` holds it.
async fn cautioned(ctx: &Ctx, report: &WizardReport) {
    if let Some(problem) = &report.engine {
        let said = crate::render::cautioned(problem).text();
        ctx.narrator.say(&said).await;
    }
}

/// A data location, kept once it links or once the operator accepts what its test found.
async fn location(ctx: &Ctx, prompt: &dyn Prompt) -> Result<WizardReport, Ended> {
    loop {
        let chosen = prompt.data_location();
        let report = answer(ctx, Answer::DataLocation(chosen.clone())).await?;
        located(ctx, &report).await;
        match &report.storage {
            Some(StorageFinding::Links { inferred_from }) => {
                prompt.hardlinks(&chosen, inferred_from.as_deref());
                return Ok(report);
            }
            Some(found) if !prompt.storage_warning(&chosen, found) => {
                step(ctx, SetupAction::Back).await?;
            }
            _ => return Ok(report),
        }
    }
}

/// An indexer, kept once its service accepted it, or left unset where the operator
/// chooses that over trying again.
async fn credentials(ctx: &Ctx, prompt: &dyn Prompt) -> Result<WizardReport, Ended> {
    loop {
        let Some((url, key)) = prompt.credential() else {
            return answer(ctx, Answer::Credentials(None)).await;
        };
        let given = Answer::Credentials(Some(Indexer {
            url,
            key,
            validated: false,
        }));
        match settled(ctx, prompt, given).await? {
            Settled::Kept(report) => return Ok(*report),
            Settled::Again => {}
            Settled::Unset => return answer(ctx, Answer::Credentials(None)).await,
        }
    }
}

/// A Usenet provider, kept once its service accepted the login, or left unset where the
/// operator chooses that over trying again.
async fn provider(ctx: &Ctx, prompt: &dyn Prompt) -> Result<WizardReport, Ended> {
    loop {
        let Some(entry) = prompt.usenet_provider() else {
            return answer(ctx, Answer::Provider(None)).await;
        };
        let given = Answer::Provider(Some(Provider {
            host: entry.host,
            port: entry.port,
            user: entry.user,
            pass: entry.pass,
            tls: entry.tls,
            validated: false,
        }));
        match settled(ctx, prompt, given).await? {
            Settled::Kept(report) => return Ok(*report),
            Settled::Again => {}
            Settled::Unset => return answer(ctx, Answer::Provider(None)).await,
        }
    }
}

/// What came of a credential given to setup.
enum Settled {
    /// Kept, with where the walk now stands.
    Kept(Box<WizardReport>),
    /// Refused, to be entered again.
    Again,
    /// Refused, to be left unset.
    Unset,
}

/// Give `given` to setup and show what proving it came to, or where it was refused,
/// what the operator does about that.
async fn settled(ctx: &Ctx, prompt: &dyn Prompt, given: Answer) -> Result<Settled, Ended> {
    let report = match answer(ctx, given).await {
        Err(Ended::Refused(refusal)) if REFUSALS.contains(&refusal.code) => {
            return match prompt.credential_refused(&refusal) {
                CredentialChoice::Retry => Ok(Settled::Again),
                CredentialChoice::Skip => Ok(Settled::Unset),
                CredentialChoice::Stop => Err(Ended::Refused(refusal)),
            };
        }
        answered => answered?,
    };
    if let Some(Validation::Valid { observed }) = &report.proof {
        prompt.credential_valid(observed);
    } else if let Some(Validation::Degraded { detail }) = &report.proof {
        prompt.credential_limited(detail);
    }
    Ok(Settled::Kept(Box::new(report)))
}

#[cfg(test)]
mod tests;
