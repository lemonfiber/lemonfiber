//! Wiring the stack's services to each other, idempotently.
//!
//! Each connection reads a credential and writes it where another service needs it, and
//! the accounts a service starts without are made here. The orchestration lives here so
//! [`crate::app::dispatch`] stays a table of one-line calls rather than carrying the whole
//! graph.

use std::path::Path;

use crate::app::targets::project_directory;
use crate::app::Ctx;
use crate::error::{Diagnose, Problem};

mod again;
mod aggregators;
mod applications;
mod arriving;
mod automating;
mod baseline;
mod clients;
mod curating;
mod extraction;
mod filing;
// What one service asking for what another fills comes to, by what each speaks.
mod connecting;
// The media server's cross-origin allow-list, held to the front door's origin on every
// pass.
mod cors;
mod crossing;
mod proxies;
// What follows an act once it held.
mod following;
// The household's routes through the proxy.
mod fronting;
mod furnishing;
// The decline service's own media-server key, minted for it alone.
pub(crate) mod decline;
pub(crate) mod encrypting;
mod enveloping;
mod fulfilment;
// The request gate's routes, and the key it holds for the media server.
pub(crate) mod gate;
// The media server keys minted for the services lemonfiber builds.
mod keys;
mod managing;
mod minted;
mod outside;
pub(crate) mod owning;
pub(crate) mod provider;
mod published;
mod quality;
mod recounting;
mod rendering;
pub(crate) mod replacing;
pub(crate) mod request_keys;
mod showing;
mod subtitles;
mod taken_back;
pub(crate) mod unconnected;
pub(crate) use unconnected::seeded;
// The outside watcher's monitors, one under lemonfiber's own tag for each thing it covers.
mod watching;
// The request service's connection to the media server, held at the request gate's route
// to it.
mod linking;
mod listening;
// The media server, and everything that signs in to it.
mod media;
use media::seed_media_server;
// The request service linked to Plex in the mode PLEX_LINK_MODE names.
mod handing;
// A seed holding the stack, a pass at a time.
mod holding;
pub(crate) use holding::seed;
mod plex_linking;
// The request gate's tokens, one per route, held raw by the request service alone.
pub(crate) mod tokens;
use fulfilment::{fulfilling, seed_fulfilment_targets};
pub(crate) mod identity;
mod reset;
pub(crate) mod restarting;
mod routing_out;
mod securing;
mod solvers;
pub(crate) mod sourcing;
mod withholding;

use applications::{seed_applications, skipped};
use baseline::{escalate_broken_roots, wanted_roots, DATA_ROOT, SCHEMA_VERSION_FIELD};
use curating::{contested, seed_curator, wanted_clients, CuratorSeeding};
// Reached by reconfiguration as well as by seeding: what the curators that file media
// are, and the record of what lemonfiber last wrote. One answer to each, rather than a
// second reader beside this one that could disagree with it.
pub(crate) use applications::resync_application;
pub(crate) use baseline::{load_baseline, save_baseline, written_baseline, Loaded};
use clients::{category_for, held, Held};
pub(crate) use connecting::carried;
pub(crate) use curating::curators;
pub(crate) use enveloping::guarding_installed;
pub(crate) use filing::completed;
pub(crate) use following::{
    aloud, left, lost, lost_aloud, moved_aloud, or_aloud, reinstalled, rerouted, reshown,
    rewatched, Followed,
};
pub(crate) use fronting::{proxying, republished_since, served};
pub(crate) use managing::{managed_telling, managed_wirings};
pub(crate) use quality::{explained, proved, reapplied, reconciled, reprofile};
pub(crate) use rendering::{follow, rerender};
pub(crate) use reset::reset_connections;
pub(crate) use restarting::answering;
pub(crate) use securing::{secured, secured_by, securing_installed, would_restart, Secured};
#[cfg(test)]
pub(crate) use subtitles::television_at;
pub(crate) use subtitles::{
    answered as subtitled, flag_subtitle, forget_settled, rewatch, Referenced,
};
pub(crate) use watching::{joined, losing, remonitored, surplus_said, unwatching};
use withholding::{acted_on, ActedOn};
pub(crate) use withholding::{
    declared, filled, managed, offered, read_managed, read_watched, settled_fillers, unmanaged,
    unmanaged_here, watched, watched_over, Watched,
};

/// What every download client is handed: the folder each category completes into, what
/// unpacks what they complete, and the Usenet login.
async fn seed_download_clients(
    ctx: &Ctx,
    fillers: &crate::wiring::Fillers,
    baseline: &mut crate::baseline::Baseline,
) -> Vec<crate::seed::Wiring> {
    let (mut wirings, completed) = filing::seed_completed_folders(ctx, fillers, baseline).await;
    wirings.extend(extraction::seed_extraction(ctx, fillers, &completed).await);
    wirings.extend(provider::seed_provider(ctx, fillers, baseline).await);
    wirings
}

/// Wire the stack's services to each other, idempotently, and report what was
/// wired and what a re-run still owes — or, on a run that only says what it would do,
/// report the same pass with every write left out.
///
/// **A rehearsal issues nothing but reads, and that is the rule rather than a summary
/// of one.** It is stricter than "registers no connection", because several of the
/// things this pass would call reading are `POST`s: a sign-in opens a session on
/// somebody else's service, and two of the keys published at the end are read by being
/// minted. Each is state left behind by a run that promised to leave none, so none of
/// them is made.
///
/// Three things the rule costs, each reported as something this pass could not tell
/// rather than told wrong:
///
/// - what the household is told, and which curators the request service hands a request
///   to — both read as the owner, and the owner's session is a sign-in;
/// - whether a drifted download client still reaches anything, which the curator answers
///   only by being asked to test it. The drift is reported; what is left out is the
///   claim that it broke something.
///
/// And the keys the stack's own services read are named rather than gathered: the media
/// server mints its key when it is asked for one, and a question that gathered it would
/// have created the very thing it promised only to describe.
///
/// Everything else is the same walk — the same reads, the same three-way comparison,
/// the same words — with the registering and the minting not done.
///
/// The gate is held at each write rather than above the pass, because the pass is where
/// the report comes from: a rehearsal that stopped at the door would have nothing to
/// say, and one that surveyed separately would be a second opinion about what
/// lemonfiber intends — and the one nobody runs is the one that goes wrong.
///
/// The graph reads a credential and writes a connection: each curator's root
/// folders and its download clients, each curator registered into the indexer so
/// it pushes them indexers, the aggregator a book curator pulls from, the media
/// server as the request service's identity so the household signs in once, the
/// curators the request service hands requests to, and those the subtitle finder
/// watches.
async fn pass(ctx: &Ctx, adopt: bool) -> Result<crate::seed::Report, Box<Problem>> {
    let manifest = ctx
        .stack
        .checked_manifest(ctx.today())
        .map_err(|err| Box::new(err.problem()))?;

    // What each of the stack's asks comes to, settled once for the whole pass and after
    // withholding. The connections below reach *whatever fills* what they ask for, a
    // plugin's service on the same terms as the stack's, which is what makes standing
    // in for a bundled service a change to the manifest and the setting rather than a
    // change here — and a record of what is installed that will not read refuses the
    // seed rather than letting it wire past a contest nobody could see.
    let register = crate::app::plugins::read(ctx)?;
    let project = project_directory(&ctx.stack, ctx.settings.stack_dir.as_deref());
    let ActedOn {
        manifest,
        installed,
        fillers,
        watched,
        observed: mut wirings,
    } = acted_on(ctx, manifest, &register, project.as_deref());
    let held = held(ctx, &fillers);

    // Root folders and download clients for each curator, and the
    // pairs that come to no connection at all, said rather than left out.
    wirings.extend(connecting::unmatched(&fillers));
    // The host data root, read once, so each curator's root folders can be checked
    // against the filesystem they file into and a folder pointing nowhere raised as a
    // warning.
    let data_root = crate::app::targets::data_root(ctx);
    // The expected-state baseline — what seeding last wrote into each service — is
    // loaded so this pass records against what earlier ones set, and saved once at
    // the end. Unlike the per-connection journal, it persists across runs: it is the
    // only memory of what lemonfiber wrote, which a later run reads to tell an
    // operator's edit from lemonfiber's own value.
    // The record may be genuinely absent (a first seed), read, or there but
    // unreadable — lost. A lost record cannot tell an operator's edit from
    // lemonfiber's own, so this pass cannot assess drift; rather than guess against an
    // empty baseline, it says so and offers re-baselining. The deliberate re-baseline
    // is `adopt`, which takes current state on as the new record, so an adopt pass
    // proceeds and re-forms it while an ordinary seed leaves the lost record untouched
    // rather than silently replacing it.
    let (mut baseline, lost) = load_baseline(ctx).starting();
    wirings.extend(
        seed_curators(
            ctx,
            (&fillers, &held),
            data_root.as_deref(),
            &mut baseline,
            adopt,
        )
        .await,
    );

    wirings.extend(
        ctx.step(seed_download_clients(ctx, &fillers, &mut baseline))
            .await,
    );

    // The indexer's app sync: register each curator it asks for back into it, so it
    // pushes them its indexers. A curator it has no application for is not left out:
    // it is among the pairs reported above as reached by nothing.
    wirings.extend(ctx.step(seed_applications(ctx, &fillers)).await);

    wirings.extend(ctx.step(aggregators::seed_aggregators(ctx, &fillers)).await);
    wirings.extend(ctx.step(solvers::seed_solvers(ctx, &fillers)).await);
    wirings.extend(
        ctx.step(sourcing::seed_sources(ctx, &fillers, &mut baseline))
            .await,
    );
    wirings.extend(ctx.step(automating::seed_automations(ctx, &fillers)).await);

    let (claimed, mut shut) = ctx
        .step(owning::owned(ctx, &fillers, &installed, &mut baseline))
        .await;
    wirings.extend(claimed);
    wirings.append(&mut shut.held);
    let kept_off = owning::kept_off(&fillers, &installed, &baseline);

    // The media server and everything that signs in to it as its administrator.
    wirings.extend(
        Box::pin(seed_media_server(
            ctx,
            &manifest.services,
            &fillers,
            (&mut baseline, &kept_off),
            data_root.as_deref(),
        ))
        .await,
    );

    // What the stream guard enforces and the live-stream paths the pass service confirms,
    // from the declaration the media server answers once its administrator is set up.
    wirings.extend(
        ctx.step(Box::pin(enveloping::seed_envelope(
            ctx,
            &fillers,
            project.as_deref(),
            &kept_off,
        )))
        .await,
    );

    // The curators the request service hands a request to, and the credentials it held
    // before the gate taken back.
    wirings.extend(
        ctx.step(seed_requests(
            ctx,
            &manifest.services,
            &fillers,
            &mut baseline,
        ))
        .await,
    );

    wirings.extend(crossing::unhanded(ctx, &manifest, &installed, &fillers));

    wirings.extend(
        seed_surroundings(
            ctx,
            (&manifest.services, &installed, &watched),
            &fillers,
            &baseline,
        )
        .await,
    );

    // Persist what this pass recorded as the baseline a later run compares against —
    // unless the record was lost and this is not an adopt pass, in which case the
    // lost record is left as it is rather than silently replaced, and re-baselining is
    // left to the deliberate `adopt`.
    //
    // And unless this run only said what it would do. The baseline is the only memory
    // of what lemonfiber wrote, so a rehearsal that saved one would have the next real
    // run compare against a record of connections nobody made — which is the drift
    // question answered wrong in the one direction that silently overwrites an
    // operator's own value. The whole pass records into `baseline` in memory either
    // way, because that is what the comparison is made from; this is the line that
    // makes the difference between a question and an answer.
    if (!lost || adopt) && !ctx.dry_run {
        save_baseline(ctx, &baseline);
    }

    let assessment = if lost && !adopt {
        crate::seed::Assessment::Unassessable
    } else {
        crate::seed::Assessment::Assessed
    };
    Ok(crate::seed::Report {
        wirings: crate::app::engine::first::withheld::wirings(ctx, wirings),
        assessment,
        rehearsed: ctx.dry_run,
        stopped: shut.stopped,
        unstopped: shut.left,
    })
}

/// What reads the wired stack: the subtitle finder, the quality sync, the way out, the proxy,
/// the dashboard, the outside watcher, the renderer and what hears of its events.
async fn seed_surroundings(
    ctx: &Ctx,
    (services, installed, watched): (
        &[lemonfiber_manifest::Service],
        &[crate::plugin::Installed],
        &Watched,
    ),
    fillers: &crate::wiring::Fillers,
    baseline: &crate::baseline::Baseline,
) -> Vec<crate::seed::Wiring> {
    published::retire_keys(ctx, fillers).await;
    let mut wirings = Vec::new();
    // The subtitle finder, told which curators to watch. Until it is, it has nothing
    // to look at, and a household gets subtitles for nothing — which looks exactly
    // like releases that happen to have none.
    wirings.extend(ctx.step(subtitles::seed_subtitles(ctx, fillers)).await);
    wirings.extend(ctx.step(quality::seed_quality(ctx, fillers)).await);
    wirings.extend(ctx.step(routing_out::seed_route_out(ctx, fillers)).await);

    wirings.extend(
        ctx.step(fronting::seed_routes(
            ctx, services, installed, fillers, baseline,
        ))
        .await,
    );
    wirings.extend(
        ctx.step(showing::seed_page(ctx, services, installed, fillers))
            .await,
    );
    wirings.extend(
        ctx.step(watching::seed_watcher(ctx, watched, fillers))
            .await,
    );
    wirings.extend(
        ctx.step(rendering::seed_renderer(ctx, fillers, false))
            .await,
    );
    let told_at = crate::notify::events::address(ctx);
    wirings.extend(
        ctx.step(recounting::seed_events(ctx, fillers, told_at))
            .await,
    );
    wirings.extend(outside::kept(ctx));
    wirings
}

/// The curators the request service hands a request to. Without this the household can
/// ask and nothing downstream ever hears, and with it the request surface offers only
/// what the stack can actually deliver.
///
/// Which curators' keys the request service holds is noted first, because the move to the
/// gate is what hides it; once it reaches everything through the gate, those keys and
/// the media server key it minted itself are taken back.
async fn seed_requests(
    ctx: &Ctx,
    services: &[lemonfiber_manifest::Service],
    fillers: &crate::wiring::Fillers,
    baseline: &mut crate::baseline::Baseline,
) -> Vec<crate::seed::Wiring> {
    taken_back::note_held(ctx, services, fillers, baseline).await;
    let mut wirings = seed_fulfilment_targets(ctx, services, fillers).await;
    wirings.extend(taken_back::seed_taken_back(ctx, services, fillers, baseline).await);
    wirings.extend(arriving::seed_arrivals(ctx, fillers).await);
    wirings
}

/// Seed the root folders and download clients of every curator among `fillers`, folding
/// what each recorded into `baseline`.
///
/// Each curator's wiring is independent of the others, so they are seeded at once rather
/// than in series: a pass's time then tracks the slowest curator, not their sum. Each
/// records what it wrote into its own baseline, read against `baseline` as it was loaded,
/// and since a field key carries the service, no two curators collide.
async fn seed_curators(
    ctx: &Ctx,
    (fillers, held): (&crate::wiring::Fillers, &Held),
    data_root: Option<&Path>,
    baseline: &mut crate::baseline::Baseline,
    adopt: bool,
) -> Vec<crate::seed::Wiring> {
    let curating = curators(fillers);
    let contested = contested(&curating);
    let seeding = CuratorSeeding {
        contested: &contested,
        fillers,
        held,
        data_root,
        expected: baseline,
        adopt,
    };
    let seeded = futures_util::future::join_all(
        curating
            .iter()
            .map(|curator| ctx.step(seed_curator(ctx, *curator, &seeding))),
    )
    .await;
    let mut wirings = Vec::new();
    for (curator, seeded) in curating.iter().zip(seeded) {
        wirings.extend(seeded.wirings);
        super::folded(baseline, curator.name(), &seeded.records, &seeded.let_go);
    }
    wirings
}

/// Who fills each ask, less every service the operator declared unmanaged, and the
/// credential each download client answers to.
async fn reading(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
    installed: &[crate::plugin::Installed],
    project: Option<&Path>,
) -> (crate::wiring::Fillers, Held) {
    let unmanaged = unmanaged(ctx, manifest, installed);
    let (manifest, installed) = offered(ctx, manifest, installed);
    let fillers = filled(ctx, &manifest, &installed, project).leaving(unmanaged);
    let held = held(ctx, &fillers);
    (fillers, held)
}

/// Who fills what in the stack, `installed` taken as installed beside every other plugin
/// the register holds; nothing where the stack cannot be read.
fn installed_beside(
    ctx: &Ctx,
    installed: &crate::plugin::Installed,
) -> Option<crate::wiring::Fillers> {
    every_beside(ctx, installed).map(|(fillers, _)| fillers)
}

/// [`installed_beside`], with every plugin it takes as installed.
fn every_beside(
    ctx: &Ctx,
    installed: &crate::plugin::Installed,
) -> Option<(crate::wiring::Fillers, Vec<crate::plugin::Installed>)> {
    let manifest = ctx.stack.checked_manifest(ctx.today()).ok()?;
    let register = crate::app::plugins::read_or_empty(ctx);
    let every: Vec<crate::plugin::Installed> = register
        .installed()
        .iter()
        .filter(|one| one.plugin != installed.plugin)
        .chain(std::iter::once(installed))
        .cloned()
        .collect();
    let project = project_directory(&ctx.stack, ctx.settings.stack_dir.as_deref());
    let (manifest, offering) = offered(ctx, &manifest, &every);
    let fillers = crate::wiring::Fillers::of(
        &manifest,
        &offering,
        &crate::app::targets::chosen_fillers(ctx),
        project.as_deref(),
    );
    Some((fillers, every))
}

#[cfg(test)]
mod tests;
