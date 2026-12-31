//! Cross-seeding, asked over `torrent.crossseed`: what the tool answers, a pass started, and
//! the proof of its wiring.
//!
//! The torrent client refusing the tool's credential halts additions: a search that would
//! add is refused from the first read that sees it until a proof runs with it taken.

use lemonfiber_contract::capabilities::torrent::crossseed;
use serde::{Deserialize, Serialize};

use super::{kept, Came, Proved};
use crate::app::targets::{spoken, Spoken};
use crate::app::{CrossSeedAction, Ctx, Outcome};
use crate::error::codes::xseed::{CROSS_DEVICE, HALTED};
use crate::error::Problem;
use crate::model::{ClientStanding, CrossSeedReport, CrossSeedState, Proof, ProofState, Searched};
use crate::ports::service::{
    CredentialTaken, CrossSeedAsked, CrossSeedCredentials, CrossSeedPass, CrossSeedStarted,
    CrossSeeding as _, IndexerAnswered, MatchDecision, MatchedItem,
};
use crate::wiring::Filler;

mod placing;
mod proving;
#[cfg(test)]
mod tests;

/// The automation, as a refusal names it.
const AUTOMATION: &str = "cross-seeding";

/// What cross-seeding's proof runs against.
const AGAINST: &str = "an item the torrent client holds, searched for";

/// What it runs against where the torrent client holds nothing.
const AGAINST_OWN_FILE: &str = "lemonfiber's own test file, no indexer searched";

/// What is kept of cross-seeding.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Kept {
    /// What the last proof came to, where one has run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    proved: Option<Proved>,
    /// Why additions are halted: the torrent client refused the tool's credential, and no
    /// proof has run with it taken since.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    halted: Option<String>,
    /// Whether the last proof ran against lemonfiber's own file.
    #[serde(default)]
    own_file: bool,
    /// The proof's searches of the indexers.
    #[serde(default)]
    tries: Tries,
}

/// How long after a proof that searched the indexers and did not hold the next may search
/// them by itself, in seconds: this long after the first, twice as long after each more.
const FIRST_WAIT: u64 = 60 * 60;

/// The longest it waits, in seconds.
const LONGEST_WAIT: u64 = 24 * 60 * 60;

/// How much sooner than its wait is over a proof may run, in seconds, so that a wake on the
/// hour is not put off to the next by how long the last proof took to start.
const EARLY: u64 = 5 * 60;

/// The proof's searches of the indexers, by which the next waits.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Tries {
    /// How many there were, by which the tool picks another item for each.
    searched: u32,
    /// How many did not hold, one after another, since one held or the operator asked.
    missed: u32,
    /// When the last of them began, in whole Unix seconds.
    last: u64,
    /// Why it did not hold, in the operator's words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    why: Option<String>,
}

impl Tries {
    /// How long after the last of them the next waits, in seconds.
    fn wait(&self) -> u64 {
        self.missed.checked_sub(1).map_or(0, |before| {
            FIRST_WAIT
                .saturating_mul(2_u64.saturating_pow(before))
                .min(LONGEST_WAIT)
        })
    }

    /// When the wait is over, in whole Unix seconds.
    fn until(&self) -> u64 {
        self.last.saturating_add(self.wait())
    }

    /// Whether the indexers are not searched yet at `now`, where no operator asks for it. One
    /// said to have begun later than that was begun by a clock put right since.
    fn waiting(&self, now: u64) -> bool {
        self.last <= now && now.saturating_add(EARLY) < self.until()
    }
}

/// Who a proof runs for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum For {
    /// The operator, who asked for it.
    Operator,
    /// The end of a wiring pass.
    Wiring,
    /// An hourly wake, which searches no indexer while the last search is waited on.
    Wake,
}

/// What the tool answered of its last pass and its credentials.
struct Read {
    /// The last pass, or the one running.
    pass: Option<CrossSeedPass>,
    /// What it decided for each local item.
    items: Vec<MatchedItem>,
    /// What of these two could not be read, and why.
    unread: Vec<String>,
    /// Its credentials, or why they could not be read.
    credentials: Result<CrossSeedCredentials, String>,
}

/// Answer a cross-seed command.
///
/// # Errors
///
/// Where the stack cannot be read, nothing fills `torrent.crossseed`, or a search is
/// refused.
pub(crate) async fn answered(ctx: &Ctx, action: CrossSeedAction) -> Result<Outcome, Box<Problem>> {
    let (_, _, fillers) = crate::seed::run::read_managed(ctx)?;
    let (filler, _) = fillers
        .filling(crossseed::CAPABILITY)
        .ok_or_else(|| super::not_run(AUTOMATION, crossseed::CAPABILITY))?;
    let tool = asked(ctx, filler).await;
    let searched = match (action, tool.as_ref()) {
        (CrossSeedAction::Search, Some(tool)) => Some(searched(ctx, filler, tool).await?),
        (CrossSeedAction::Search, None) => Some(Searched::Unanswered {
            why: unasked(filler),
        }),
        (CrossSeedAction::Show | CrossSeedAction::Prove, _) => None,
    };
    let testing = action == CrossSeedAction::Prove
        && !ctx.dry_run
        && !proving::prove(ctx, filler, tool.as_ref(), For::Operator).await;
    let report = report(ctx, filler, tool.as_ref(), searched).await;
    Ok(Outcome::CrossSeed(CrossSeedReport { testing, ..report }))
}

/// Run the proof where this stack cross-seeds, only where the last one did not hold if
/// `failing`, as each hourly wake does.
pub(super) async fn tested(ctx: &Ctx, fillers: &crate::wiring::Fillers, failing: bool) {
    let Some((filler, _)) = fillers.filling(crossseed::CAPABILITY) else {
        return;
    };
    if failing && proof(ctx).state == ProofState::Working {
        return;
    }
    let asker = if failing { For::Wake } else { For::Wiring };
    let tool = asked(ctx, filler).await;
    proving::prove(ctx, filler, tool.as_ref(), asker).await;
}

/// The tool as the core asks it: over `torrent.crossseed`, and nothing where it cannot be
/// asked over it.
async fn asked(ctx: &Ctx, filler: &Filler) -> Option<crossseed::Adapter> {
    match spoken(ctx, filler, crossseed::CAPABILITY, crossseed::MAJOR).await {
        Spoken::Over(adapter) => Some(crossseed::Adapter(adapter)),
        Spoken::Unanswered | Spoken::Not => None,
    }
}

/// Why a tool that cannot be asked was not.
fn unasked(filler: &Filler) -> String {
    format!(
        "{} cannot be asked over {}",
        filler.name,
        crossseed::CAPABILITY
    )
}

/// Cross-seeding as it stands, with what asking a pass came to.
async fn report(
    ctx: &Ctx,
    filler: &Filler,
    tool: Option<&crossseed::Adapter>,
    searched: Option<Searched>,
) -> CrossSeedReport {
    let read = match tool {
        Some(tool) => read(tool).await,
        None => Read {
            pass: None,
            items: Vec::new(),
            unread: vec![unasked(filler)],
            credentials: Err(unasked(filler)),
        },
    };
    let client = standing(ctx, &read.credentials);
    let proof = proof(ctx);
    let indexers = read
        .credentials
        .map(|credentials| credentials.indexers)
        .unwrap_or_default();
    let state = state(
        proof.state,
        read.pass.as_ref(),
        &read.items,
        &client,
        &indexers,
    );
    CrossSeedReport {
        state,
        tool: filler.id.clone(),
        proof,
        pass: read.pass,
        items: read.items,
        client,
        indexers,
        unread: read.unread,
        searched,
        testing: false,
        rehearsed: ctx.dry_run,
    }
}

/// The proof kept of cross-seeding.
pub(super) fn proof(ctx: &Ctx) -> Proof {
    let kept: Kept = kept::beside(ctx, crate::config::paths::CROSS_SEED);
    let against = if kept.own_file {
        AGAINST_OWN_FILE
    } else {
        AGAINST
    };
    kept::proof(kept.proved.as_ref(), against)
}

/// The tool's last pass, what it decided, and its credentials.
async fn read(tool: &crossseed::Adapter) -> Read {
    let mut unread = Vec::new();
    let pass = kept::or_unread(tool.pass().await, "the last pass", &mut unread);
    let items = kept::or_unread(
        tool.matches().await,
        "what it decided for each match",
        &mut unread,
    );
    let credentials = tool
        .credentials()
        .await
        .map_err(|failure| failure.to_string());
    Read {
        pass,
        items,
        unread,
        credentials,
    }
}

/// Whether the torrent client takes the tool's credential: halted where it refused it, from
/// the read that saw it until a proof runs with it taken, and where it cannot be read.
fn standing(ctx: &Ctx, credentials: &Result<CrossSeedCredentials, String>) -> ClientStanding {
    let refused = match credentials {
        Ok(credentials) => match &credentials.client {
            CredentialTaken::Accepted => None,
            CredentialTaken::Refused { why } => Some(format!(
                "the torrent client refuses the tool's credential: {why}"
            )),
        },
        Err(why) => {
            return ClientStanding::Halted {
                why: format!("its credentials could not be read: {why}"),
            }
        }
    };
    if let Some(why) = &refused {
        let halted = why.clone();
        kept::amend_beside(
            ctx,
            crate::config::paths::CROSS_SEED,
            move |kept: &mut Kept| {
                kept.halted = Some(halted);
            },
        );
    }
    let kept: Kept = kept::beside(ctx, crate::config::paths::CROSS_SEED);
    refused
        .or(kept.halted)
        .map_or(ClientStanding::Accepted, |why| ClientStanding::Halted {
            why,
        })
}

/// Where cross-seeding stands, from its proof, its last pass, what that pass decided and
/// its credentials.
fn state(
    proof: ProofState,
    pass: Option<&CrossSeedPass>,
    items: &[MatchedItem],
    client: &ClientStanding,
    indexers: &[crate::ports::service::IndexerCredential],
) -> CrossSeedState {
    if proof != ProofState::Working {
        return CrossSeedState::Unproven;
    }
    let Some(pass) = pass else {
        return if degraded(client, indexers, None) {
            CrossSeedState::Degraded
        } else {
            CrossSeedState::Ready
        };
    };
    if pass.ended.is_none() {
        return CrossSeedState::Searching;
    }
    if degraded(client, indexers, Some(pass)) {
        return CrossSeedState::Degraded;
    }
    let added = items.iter().any(|item| {
        item.matches
            .iter()
            .any(|one| matches!(one.decision, MatchDecision::Added { .. }))
    });
    if added {
        CrossSeedState::Seeding
    } else {
        CrossSeedState::NoMatch
    }
}

/// Whether the client or an indexer is refused, or an indexer failed `pass`.
fn degraded(
    client: &ClientStanding,
    indexers: &[crate::ports::service::IndexerCredential],
    pass: Option<&CrossSeedPass>,
) -> bool {
    matches!(client, ClientStanding::Halted { .. })
        || indexers
            .iter()
            .any(|one| matches!(one.credential, CredentialTaken::Refused { .. }))
        || pass.is_some_and(|pass| {
            pass.indexers
                .iter()
                .any(|one| matches!(one.answered, IndexerAnswered::Failed { .. }))
        })
}

/// Ask `tool` for a pass: one that adds nothing on a rehearsal; otherwise refused while
/// additions are halted or the link directory and a source root are on two filesystems.
async fn searched(
    ctx: &Ctx,
    filler: &Filler,
    tool: &crossseed::Adapter,
) -> Result<Searched, Box<Problem>> {
    if !ctx.dry_run {
        let credentials = tool
            .credentials()
            .await
            .map_err(|failure| failure.to_string());
        if let ClientStanding::Halted { why } = standing(ctx, &credentials) {
            return Err(super::refused(HALTED, AUTOMATION, why));
        }
        let paths = tool.paths().await.map_err(|failure| {
            super::refused(
                CROSS_DEVICE,
                AUTOMATION,
                format!("where it links and searches could not be read: {failure}"),
            )
        })?;
        if let Some(why) = placing::apart(ctx, filler, &paths).await {
            return Err(super::refused(CROSS_DEVICE, AUTOMATION, why));
        }
    }
    let asked = CrossSeedAsked {
        dry_run: ctx.dry_run,
    };
    Ok(match tool.search(asked).await {
        Ok(CrossSeedStarted::Started) => Searched::Started,
        Ok(CrossSeedStarted::Busy) => Searched::Busy,
        Err(failure) => Searched::Unanswered {
            why: failure.to_string(),
        },
    })
}
