//! The checks a diagnosis builds only when it runs them, and the readings each is
//! built from.
//!
//! Apart from the assembly because each of these is a reading as well as a check,
//! and a reading made when the register is assembled happens for every check whether
//! or not it is asked for — and outside every check's budget. See
//! [`crate::doctor::deferred`].

use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::app::targets::{committed_bytes, curator_targets, host_fillers};
use crate::app::Ctx;
use crate::doctor::administrator::{Administrator, AdministratorCheck, OnRecord};
use crate::doctor::astray::{AstrayCheck, Named};
use crate::doctor::credentials::CredentialsCheck;
use crate::doctor::declining::{Dating, Decline, DeclineKeyCheck, KeyDates};
use crate::doctor::deferred::Deferred;
use crate::doctor::gating::{Gate, GateRecordCheck};
use crate::doctor::keeping_out::{holder, Beside, Guard, GuardedKeysCheck};
use crate::doctor::owned::{OwnedCheck, Part};
use crate::doctor::playing::{Household, PlayingCheck};
use crate::doctor::plex_link::{Linked, PlexLinkCheck};
use crate::doctor::providers::ProvidersCheck;
use crate::doctor::releases::ReleasesCheck;
use crate::doctor::seasons::SeasonsCheck;
use crate::doctor::storage::StorageCheck;
use crate::doctor::vpn::{budget_for, Up, VpnCheck};
use crate::doctor::way_in::{WayIn, WayInCheck};
use crate::doctor::wiring::WiringCheck;
use crate::doctor::{Category, Check, CHECK_BUDGET, FILESYSTEM_BUDGET};
use crate::ports::service::{Indexers, Ownership};

use super::Stack;

/// Whether what is meant to leave the house through the tunnel actually does, built
/// when it runs.
pub(super) fn tunnel(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
    project: Option<&Path>,
    disruptive: bool,
) -> Deferred {
    let (ctx, manifest) = (ctx.clone(), manifest.clone());
    let project = project.map(Path::to_path_buf);
    Deferred::new(Category::Vpn, budget_for(disruptive), move || {
        let (ctx, manifest, project) = (ctx.clone(), manifest.clone(), project.clone());
        async move {
            Box::new(tunnelled(&ctx, &manifest, project.as_deref(), disruptive).await)
                as Box<dyn Check>
        }
    })
}

/// Whether each curator still answers to the key lemonfiber minted for it, built when it
/// runs, so each is asked through the adapter in front of it.
pub(super) fn credentials(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
    project: Option<&Path>,
) -> Deferred {
    let (ctx, manifest) = (ctx.clone(), manifest.clone());
    let project = project.map(Path::to_path_buf);
    Deferred::new(Category::Credentials, CHECK_BUDGET, move || {
        let (ctx, manifest, project) = (ctx.clone(), manifest.clone(), project.clone());
        async move {
            let fillers = host_fillers(&ctx, &manifest, project.as_deref());
            Box::new(CredentialsCheck::new(curator_targets(&ctx, &fillers).await)) as Box<dyn Check>
        }
    })
}

/// Whether the media server takes the administrator's password lemonfiber holds, built when
/// it runs, so the media server is asked over its contract.
pub(super) fn administrator(ctx: &Ctx, manifest: &lemonfiber_manifest::Manifest) -> Deferred {
    let (ctx, manifest) = (ctx.clone(), manifest.clone());
    Deferred::new(Category::Credentials, CHECK_BUDGET, move || {
        let (ctx, manifest) = (ctx.clone(), manifest.clone());
        async move {
            Box::new(AdministratorCheck::new(administered(&ctx, &manifest).await)) as Box<dyn Check>
        }
    })
}

/// The media server's administrator as lemonfiber holds the password of it, or nothing
/// where it holds none: asking the media server only where it is not on record that it
/// takes none of them.
async fn administered(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
) -> Option<Administrator> {
    let server = crate::app::targets::hosted(ctx, manifest).filter(|server| !server.claimed())?;
    let setting = &server.setting;
    let on_record = if crate::app::credentials::pending::is_refused(ctx, setting) {
        OnRecord::Neither
    } else {
        server.recorded_password(ctx)?;
        if ctx.asker.is_nobody() && crate::app::targets::last_refused(ctx, setting) {
            OnRecord::Refused
        } else {
            OnRecord::Nothing
        }
    };
    let asked = match on_record {
        OnRecord::Nothing => server.identifying(ctx).await,
        OnRecord::Neither | OnRecord::Refused => None,
    };
    Some(Administrator {
        id: server.id().to_owned(),
        name: server.name().to_owned(),
        setting: server.setting.clone(),
        on_record,
        asked,
        ctx: ctx.clone(),
        earlier: crate::app::targets::replaced_secret(ctx, &server.setting).map(|_| server),
    })
}

/// Whether the chosen quality finds releases, built when it runs, so each curator is
/// asked through the adapter in front of it.
pub(super) fn releases(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
    project: Option<&Path>,
    disruptive: bool,
) -> Deferred {
    let (ctx, manifest) = (ctx.clone(), manifest.clone());
    let project = project.map(Path::to_path_buf);
    Deferred::new(Category::Services, CHECK_BUDGET, move || {
        let (ctx, manifest, project) = (ctx.clone(), manifest.clone(), project.clone());
        async move {
            let fillers = host_fillers(&ctx, &manifest, project.as_deref());
            Box::new(ReleasesCheck::new(
                curator_targets(&ctx, &fillers).await,
                disruptive,
            )) as Box<dyn Check>
        }
    })
}

/// Whether the people in the house will hear back about what they asked for, built when
/// it runs, so the request service is asked over its contract where it speaks it.
pub(super) fn telling(ctx: &Ctx, manifest: &lemonfiber_manifest::Manifest) -> Deferred {
    let (ctx, manifest) = (ctx.clone(), manifest.clone());
    Deferred::new(Category::Services, CHECK_BUDGET, move || {
        let (ctx, manifest) = (ctx.clone(), manifest.clone());
        async move {
            let fillers = crate::app::targets::fillers_here(&ctx, &manifest);
            let (requests, recorded) = crate::seed::run::managed_telling(&ctx, &fillers).await;
            Box::new(crate::doctor::telling::TellingCheck::new(
                requests, recorded,
            )) as Box<dyn Check>
        }
    })
}

/// Whether the decline service's key was used for anything the service did not record,
/// built when it runs, so the media server that dates the key is asked over its contract
/// where it speaks it.
pub(super) fn declined(ctx: &Ctx, manifest: &lemonfiber_manifest::Manifest) -> Deferred {
    let (ctx, manifest) = (ctx.clone(), manifest.clone());
    Deferred::new(Category::Services, CHECK_BUDGET, move || {
        let (ctx, manifest) = (ctx.clone(), manifest.clone());
        async move { Box::new(DeclineKeyCheck::new(decline(&ctx, &manifest).await)) as Box<dyn Check> }
    })
}

/// Whether the stream guard refuses the keys the core made at the media server, and who
/// tried one there, built when it runs, so both are asked over their contracts.
pub(super) fn guarded_keys(ctx: &Ctx, manifest: &lemonfiber_manifest::Manifest) -> Deferred {
    let (ctx, manifest) = (ctx.clone(), manifest.clone());
    Deferred::new(Category::Services, CHECK_BUDGET, move || {
        let (ctx, manifest) = (ctx.clone(), manifest.clone());
        async move { Box::new(GuardedKeysCheck::new(guard(&ctx, &manifest).await)) as Box<dyn Check> }
    })
}

/// The stream guard as the core asks it and the keys it is to refuse, where the stack runs
/// one: a guard that refuses none is asked nothing.
///
/// # Errors
///
/// Why none is asked, where several guard and none is chosen.
async fn guard(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
) -> Result<Option<Guard>, String> {
    use lemonfiber_contract::capabilities::stream::guard as contract;

    let fillers = crate::app::targets::fillers_here(ctx, manifest);
    let Some((guarding, _)) = fillers.filling(contract::CAPABILITY) else {
        return crate::app::keeping_out::undecided(&fillers).map_or(Ok(None), Err);
    };
    let keeps = crate::app::keeping_out::keeps(guarding);
    let plugin = guarding.brought_by().map(str::to_owned);
    let beside = crate::app::keeping_out::beside(ctx, &fillers)
        .await
        .into_iter()
        .map(|one| Beside {
            said: crate::app::keeping_out::untold(one),
            plugin: one.brought_by().map(str::to_owned),
        })
        .collect();
    if !keeps {
        return Ok(Some(Guard {
            plugin,
            keeps,
            service: None,
            keys: Vec::new(),
            whole: true,
            beside,
        }));
    }
    let asked = crate::app::targets::spoken(ctx, guarding, contract::CAPABILITY, contract::MAJOR);
    let service = match Box::pin(asked).await {
        crate::app::targets::Spoken::Over(adapter) => {
            Some(Arc::new(contract::Adapter(adapter)) as Arc<dyn crate::ports::service::Guarding>)
        }
        crate::app::targets::Spoken::Unanswered | crate::app::targets::Spoken::Not => None,
    };
    let filed = crate::app::keeping_out::filed(ctx, &fillers).await;
    Ok(Some(Guard {
        plugin,
        keeps,
        service,
        keys: filed
            .keys
            .into_iter()
            .map(|(app, key)| (holder(app), key))
            .collect(),
        whole: filed.whole,
        beside,
    }))
}

/// What the media server holds under the names the core mints keys under that lemonfiber
/// did not make, built when it runs, so the media server is asked over its contract.
pub(super) fn astray(ctx: &Ctx, manifest: &lemonfiber_manifest::Manifest) -> Deferred {
    let (ctx, manifest) = (ctx.clone(), manifest.clone());
    Deferred::new(Category::Services, CHECK_BUDGET, move || {
        let (ctx, manifest) = (ctx.clone(), manifest.clone());
        async move {
            let named = crate::app::targets::served_by(&ctx, &manifest)
                .zip(crate::app::targets::server_named(&ctx, &manifest))
                .map(|(id, name)| Named { id, name });
            let served = crate::app::targets::serving(&ctx, &manifest).await;
            Box::new(AstrayCheck::new(
                named,
                served.map(|server| server as Arc<dyn crate::ports::service::AppKeys>),
            )) as Box<dyn Check>
        }
    })
}

/// Whether members can play in a browser, built when it runs, so what runs and who is in
/// the household are read as they stand then.
pub(super) fn playing(ctx: &Ctx, manifest: &lemonfiber_manifest::Manifest) -> Deferred {
    let (ctx, manifest) = (ctx.clone(), manifest.clone());
    Deferred::new(Category::Services, CHECK_BUDGET, move || {
        let (ctx, manifest) = (ctx.clone(), manifest.clone());
        async move {
            let lacking = crate::screening::lacking(&ctx).await;
            Box::new(PlayingCheck::new(lacking, here(&ctx, &manifest).await)) as Box<dyn Check>
        }
    })
}

/// Whether anybody but whoever runs the media server has an account in it, claimed or not.
async fn here(ctx: &Ctx, manifest: &lemonfiber_manifest::Manifest) -> Household {
    let Some(server) = crate::app::targets::identity(ctx, manifest).await else {
        return Household::Unread;
    };
    Household::of(server.household().await.ok().as_deref())
}

/// How the request service is linked to Plex, built when it runs, so the media server is
/// asked over its contracts for whose account the request service's owner is.
pub(super) fn plex_link(ctx: &Ctx, manifest: &lemonfiber_manifest::Manifest) -> Deferred {
    let (ctx, manifest) = (ctx.clone(), manifest.clone());
    Deferred::new(Category::Services, CHECK_BUDGET, move || {
        let (ctx, manifest) = (ctx.clone(), manifest.clone());
        async move { Box::new(PlexLinkCheck::new(linked(&ctx, &manifest).await)) as Box<dyn Check> }
    })
}

/// How the request service is linked to Plex, where Plex is the media server the request
/// gate routes to: asking the media server only what the mode recorded needs.
async fn linked(ctx: &Ctx, manifest: &lemonfiber_manifest::Manifest) -> Option<Linked> {
    crate::app::gating::service(&manifest.services)?;
    let fillers = crate::app::targets::fillers_here(ctx, manifest);
    let server = crate::app::targets::MediaServer::of(&fillers)
        .filter(crate::app::targets::MediaServer::plex)?;
    let requests = server.asked_by.as_ref()?.id.clone();
    let recorded = crate::settings::recorded_value(ctx, crate::plex_link::SETTING);
    let (own, claimed_by) = match crate::plex_link::Mode::held(recorded.as_deref()) {
        Some(crate::plex_link::Mode::Owner) => (None, claiming_account(ctx, &server).await),
        Some(crate::plex_link::Mode::Managed | crate::plex_link::Mode::Fronted) => {
            (own_account(ctx, &server).await, None)
        }
        None => (None, None),
    };
    Some(Linked {
        requests,
        recorded,
        own,
        claimed_by,
    })
}

/// The plex.tv id of the account that claimed `server`, where it can be read.
async fn claiming_account(ctx: &Ctx, server: &crate::app::targets::MediaServer) -> Option<String> {
    server.owning(ctx).await?.claimed_by().await.ok().flatten()
}

/// The name of the request service's own account in `server`, where it can be read.
async fn own_account(ctx: &Ctx, server: &crate::app::targets::MediaServer) -> Option<String> {
    let client = server.administering(ctx).await?;
    Some(client.account(crate::app_keys::GATE_APP).await.ok()?.title)
}

/// What the request gate refused and removed since the last diagnosis, built when it runs.
pub(super) fn gated(ctx: &Ctx, manifest: &lemonfiber_manifest::Manifest) -> Deferred {
    let (ctx, manifest) = (ctx.clone(), manifest.clone());
    Deferred::new(Category::Services, CHECK_BUDGET, move || {
        let (ctx, manifest) = (ctx.clone(), manifest.clone());
        async move {
            Box::new(GateRecordCheck::new(
                ctx.seams.filesystem.clone(),
                gate(&ctx, &manifest).await,
            )) as Box<dyn Check>
        }
    })
}

/// Whether the household reaches the media server through the guard in front of it, built
/// when it runs, so both are read as they stand then.
pub(super) fn way_in(ctx: &Ctx, manifest: &lemonfiber_manifest::Manifest) -> Deferred {
    let (ctx, manifest) = (ctx.clone(), manifest.clone());
    Deferred::new(Category::Services, CHECK_BUDGET, move || {
        let (ctx, manifest) = (ctx.clone(), manifest.clone());
        async move {
            let way = entered(&ctx, &manifest).await;
            Box::new(WayInCheck::new(ctx.seams.http.clone(), way)) as Box<dyn Check>
        }
    })
}

/// The household's way in as the engine says both services on it stand, or why there is none
/// to ask.
async fn entered(ctx: &Ctx, manifest: &lemonfiber_manifest::Manifest) -> Result<WayIn, String> {
    let containers = ctx
        .seams
        .engine
        .list(&ctx.settings.project)
        .await
        .map_err(|why| format!("what runs could not be read: {why}"))?;
    let surveyed = crate::docker::survey_beside(
        manifest,
        &crate::app::plugins::read_beside(ctx, manifest),
        &manifest.profile_ids::<Vec<String>>(),
        &containers,
        &crate::app::engine::halted::load(ctx),
        ctx.settings.supported(),
    );
    crate::app::engine::status::way_in(ctx, manifest, &surveyed)
        .ok_or("no guard stands between the household and a media server here")
        .map_err(str::to_owned)
}

/// The request gate as the core asks it, and where the last place read in its record is
/// kept beside the settings, where the stack runs one.
async fn gate(ctx: &Ctx, manifest: &lemonfiber_manifest::Manifest) -> Option<Gate> {
    crate::app::gating::service(&manifest.services)?;
    let fillers = crate::app::targets::fillers_here(ctx, manifest);
    Some(Gate {
        service: crate::app::gating::asked(ctx, &fillers).await,
        read: crate::app::targets::beside_env(ctx, crate::config::paths::GATE_READ),
    })
}

/// The decline service as the core asks it and the media server that dates its key, where
/// the stack runs one it can ask.
async fn decline(ctx: &Ctx, manifest: &lemonfiber_manifest::Manifest) -> Option<Decline> {
    crate::app::invite::declining::service(&manifest.services)?;
    let fillers = crate::app::targets::fillers_here(ctx, manifest);
    let service = crate::app::invite::declining::asked(ctx, &fillers).await;
    let keys = match crate::app::targets::declined_server(&fillers) {
        Some(server) => server.administering(ctx).await,
        None => None,
    };
    Some(Decline {
        service,
        keys: keys.map(|server| Arc::new(Dating(server)) as Arc<dyn KeyDates>),
    })
}

/// What the accounts underneath the stack have left, built when it runs.
pub(super) fn providing(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
    project: Option<&Path>,
) -> Deferred {
    let (ctx, manifest) = (ctx.clone(), manifest.clone());
    let project: Option<PathBuf> = project.map(Path::to_path_buf);
    Deferred::new(Category::Providers, CHECK_BUDGET, move || {
        let (ctx, manifest, project) = (ctx.clone(), manifest.clone(), project.clone());
        async move {
            Box::new(provider_accounts(&ctx, &manifest, project.as_deref()).await) as Box<dyn Check>
        }
    })
}

/// Whether the data location can hold the library, built when it runs.
///
/// What the download clients still have to write is read as the first part of the
/// run, so the free-space finding projects exhaustion from the queue rather than
/// only warning on a floor. Resolved from the same running-stack services the
/// credentials check reaches; a client that will not answer contributes nothing, so
/// a stack whose clients are all quiet reads as zero committed and the finding guards
/// the raw free space.
///
/// The mounts are read here rather than inside the check, for the reason every other
/// reading is: a check holds the seam it looks through, and the project and the
/// operator's overlay are not reached through one. What the storage check does with them
/// is report the half of the hardlink question its probe cannot see — an overlay that
/// splits the data location between two mounts, where imports copy however well the
/// host links.
pub(super) fn stored(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
    project: Option<&Path>,
) -> Deferred {
    let (ctx, manifest) = (ctx.clone(), manifest.clone());
    let project = project.map(Path::to_path_buf);
    Deferred::new(Category::Storage, FILESYSTEM_BUDGET, move || {
        let (ctx, manifest, project) = (ctx.clone(), manifest.clone(), project.clone());
        async move {
            let fillers = host_fillers(&ctx, &manifest, project.as_deref());
            let committed = committed_bytes(&ctx, &fillers).await;
            Box::new(
                StorageCheck::new(
                    ctx.seams.filesystem.clone(),
                    ctx.settings.data_root.clone(),
                    ctx.settings.storage_state.clone(),
                    ctx.environment,
                    crate::app::project::operated(&ctx),
                    Some(committed),
                    crate::app::project::crowded(&ctx),
                )
                .on(ctx.settings.nfs.clone())
                .refusing(crate::app::project::refused_root(&ctx))
                .recording(!ctx.dry_run),
            ) as Box<dyn Check>
        }
    })
}

/// Whether each download client still files where lemonfiber wired it, built when it
/// runs.
///
/// The one field an operator and lemonfiber both write, so the only place a fix could
/// write over somebody's own change. Read-only here: it says which side of the field
/// moved, and the repair it hands back refuses to move the operator's.
pub(super) fn wired(ctx: &Ctx, stack: &Stack, project: Option<&Path>) -> Deferred {
    let (ctx, manifest, installed) = (ctx.clone(), stack.manifest.clone(), stack.installed.clone());
    let project = project.map(Path::to_path_buf);
    Deferred::new(Category::Config, CHECK_BUDGET, move || {
        let (ctx, manifest, installed) = (ctx.clone(), manifest.clone(), installed.clone());
        let project = project.clone();
        async move {
            let wirings =
                crate::seed::run::managed_wirings(&ctx, &manifest, &installed, project.as_deref())
                    .await;
            Box::new(WiringCheck::new(wirings, ctx.stamp())) as Box<dyn Check>
        }
    })
}

/// Who holds every part that belongs to whoever claims it first, built when it runs, so
/// each is asked over its contract.
pub(super) fn owned(ctx: &Ctx, manifest: &lemonfiber_manifest::Manifest) -> Deferred {
    let (ctx, manifest) = (ctx.clone(), manifest.clone());
    Deferred::new(Category::Config, CHECK_BUDGET, move || {
        let (ctx, manifest) = (ctx.clone(), manifest.clone());
        async move {
            let fillers = crate::app::targets::fillers_here(&ctx, &manifest);
            let parts = crate::seed::run::owning::parts(&ctx, &fillers)
                .await
                .into_iter()
                .map(|(claimable, asked)| {
                    (
                        Part {
                            id: claimable.part.id.clone(),
                            name: claimable.part.name.clone(),
                            secrets: claimable.speaker.upstream_settings(),
                            accounts: claimable.part.accounts.clone(),
                            opts: crate::seed::run::owning::opts(claimable.speaker),
                        },
                        asked.map(|asked| Arc::new(asked) as Arc<dyn Ownership>),
                    )
                })
                .collect();
            Box::new(OwnedCheck::new(parts)) as Box<dyn Check>
        }
    })
}

/// Whether every series the media server holds opens onto its seasons, built when it runs.
pub(super) fn seasons(ctx: &Ctx, manifest: &lemonfiber_manifest::Manifest) -> Deferred {
    let (ctx, manifest) = (ctx.clone(), manifest.clone());
    Deferred::new(Category::Services, CHECK_BUDGET, move || {
        let (ctx, manifest) = (ctx.clone(), manifest.clone());
        async move {
            let service = crate::app::targets::served_by(&ctx, &manifest);
            let served = crate::app::targets::serving(&ctx, &manifest).await;
            Box::new(SeasonsCheck::new(service, served)) as Box<dyn Check>
        }
    })
}

/// Whether what is meant to leave the house through the tunnel actually does.
///
/// Built apart from the assembly for the same reason the other three built apart from
/// it are: asking this question takes more lines than any of the checks beside it, and
/// an assembly longer than a reader holds in one go is one somebody adds a check to
/// twice. What it needs that a check may not reach for itself — whether the egress guard
/// says its tunnel is up, asked before anything else, the port a client says it is
/// listening on, and the port the guard says it was forwarded — is read here, because
/// this check speaks to containers and those are a service's own business. A guard
/// reporting its tunnel down is asked nothing more.
async fn tunnelled(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
    project: Option<&Path>,
    disruptive: bool,
) -> VpnCheck {
    let supported = ctx.settings.supported();
    let up = if supported.unguarded() {
        None
    } else {
        Some(crate::app::forwarding::up(ctx, manifest, project).await)
    };
    let (listening, forwarded) = match up {
        None | Some(Up::Down(_)) => (None, None),
        Some(Up::Up | Up::Unasked(_)) => (
            crate::app::forwarding::listening_port(ctx, manifest, project).await,
            crate::app::forwarding::forwarded(ctx, manifest, project).await,
        ),
    };
    VpnCheck::new(
        ctx.seams.engine.clone(),
        ctx.settings.project.clone(),
        manifest,
        crate::doctor::vpn::Asked {
            supported,
            echo: ctx.settings.ip_echo.clone(),
            listening,
            granted: crate::doctor::vpn::Grant::of(forwarded),
            up,
            port_forward: ctx.settings.port_forward.clone(),
            disruptive,
        },
    )
}

/// What the accounts underneath the stack have left, read from the services that use
/// them.
///
/// The download client pulls through the Usenet accounts and the aggregator queries the
/// indexers, and both keep their own records — so this costs the providers nothing. A
/// check that spent the quota it measures would help cause the outage it is there to
/// warn about.
async fn provider_accounts(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
    project: Option<&Path>,
) -> ProvidersCheck {
    let fillers = host_fillers(ctx, manifest, project);
    ProvidersCheck::new(
        crate::app::targets::usenet_client(ctx, &fillers).await,
        crate::app::targets::indexer_aggregator(ctx, &fillers)
            .await
            .map(|aggregator| Arc::new(aggregator) as Arc<dyn Indexers>),
        ctx.today(),
        ctx.seams.clock.now(),
    )
}

#[cfg(test)]
mod tests;
