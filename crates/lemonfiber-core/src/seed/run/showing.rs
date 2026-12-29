//! The household's dashboard, applied the panel list: an entry for every service with a
//! port, and the page's widgets; and the pictures those entries show, given to it.

use std::collections::BTreeSet;

use lemonfiber_contract::capabilities::dashboard::show;
use lemonfiber_ports::service::Panels;

use super::restarting::{restart, would};
use super::Ctx;
use crate::app::project::picturing::{self, Given};
use crate::app::showing;
use crate::error::Problem;
use crate::plugin::Installed;
use crate::seed::{State, Wiring};
use crate::wiring::Fillers;

/// What the report calls this connection.
pub(super) const CONNECTION: &str = "The dashboard's panels";

/// What the report calls giving it the pictures its entries show.
const GIVEN: &str = "The dashboard's pictures";

/// Give each dashboard among the `installed` plugins the pictures its page shows, hold the
/// one that fills the stack's to the panel list naming them, and start again each that runs
/// and was given another picture than it started over.
pub(super) async fn seed_page(
    ctx: &Ctx,
    services: &[lemonfiber_manifest::Service],
    installed: &[Installed],
    fillers: &Fillers,
) -> Vec<Wiring> {
    let placed: Vec<String> = installed
        .iter()
        .flat_map(|one| &one.services)
        .map(|placed| placed.service.clone())
        .collect();
    let mounting = crate::app::engine::grounded::mounting(ctx, &placed);
    let away = super::restarting::away(ctx, &mounting).await.is_some();
    let given = picturing::given(ctx, installed, None, &|service| {
        !(away && mounting.iter().any(|one| one == service))
    });
    let panels = seed_dashboard(ctx, services, installed, fillers).await;
    let mut wirings: Vec<Wiring> = panels.into_iter().collect();
    match given {
        Ok(pages) => {
            for page in pages {
                wirings.push(pictured(taken_up(ctx, &page).await));
            }
        }
        Err(problem) => wirings.push(pictured(ungiven(&problem))),
    }
    wirings
}

/// What giving one dashboard its pictures comes to, once it has started over them where it
/// runs.
async fn taken_up(ctx: &Ctx, page: &Given) -> State {
    let service = page.service.as_str();
    if !page.owed {
        return State::AlreadyWired;
    }
    if ctx.dry_run {
        let ours = format!(
            "{} pictures written and {} taken away",
            page.written, page.removed
        );
        return would(None, &ours, service);
    }
    if !picturing::runs(ctx, service).await {
        picturing::taken_up(ctx, service);
        return State::Wired;
    }
    match restart(ctx, service).await {
        Ok(()) => {
            picturing::taken_up(ctx, service);
            State::Restarted {
                service: service.to_owned(),
                left: None,
            }
        }
        Err(why) => State::Failed {
            detail: format!(
                "the pictures were written, and {service} could not be started again to take \
                 them up: {why}"
            ),
        },
    }
}

/// What a dashboard whose pictures could not be read or written rests in.
fn ungiven(problem: &Problem) -> State {
    State::Failed {
        detail: problem.summary.clone(),
    }
}

/// Giving a dashboard its pictures, resting in `state`.
fn pictured(state: State) -> Wiring {
    Wiring::settled(GIVEN.to_owned(), state)
}

/// The names of the pictures the dashboard filling the stack's was given, where it says its
/// page shows any.
///
/// # Errors
///
/// Where the record of what is installed cannot be read.
fn held(
    ctx: &Ctx,
    installed: &[Installed],
    fillers: &Fillers,
) -> Result<Option<BTreeSet<String>>, Box<Problem>> {
    let page = fillers
        .filling(show::CAPABILITY)
        .map(|(filler, _)| fillers.fronted_by(filler).unwrap_or(filler));
    let shows = installed
        .iter()
        .flat_map(|one| &one.services)
        .filter(|placed| page.is_some_and(|page| page.id == placed.service))
        .any(|placed| placed.fields.pictures.is_some());
    shows
        .then(|| picturing::set(ctx, None).map(|set| set.into_keys().collect()))
        .transpose()
}

/// Hold the dashboard to the panel list for the stack's `services` and those of the
/// `installed` plugins.
pub(super) async fn seed_dashboard(
    ctx: &Ctx,
    services: &[lemonfiber_manifest::Service],
    installed: &[Installed],
    fillers: &Fillers,
) -> Option<Wiring> {
    let dashboard = showing::asked(ctx, fillers).await?;
    let search = match crate::settings::dashboard_search(ctx) {
        Ok(search) => search,
        Err(detail) => return Some(settled(State::Failed { detail })),
    };
    let held = match held(ctx, installed, fillers) {
        Ok(held) => held,
        Err(problem) => return Some(settled(ungiven(&problem))),
    };
    let among = held
        .as_ref()
        .map(|names| move |name: &str| names.contains(name));
    let named = ctx.site.name().await;
    let wanted = showing::panels::panels(
        services,
        installed,
        fillers,
        &crate::door::run::place(ctx, named.as_deref()),
        &search,
        among
            .as_ref()
            .map(|among| among as showing::panels::Held<'_>),
    );
    let shown = match dashboard.panels().await {
        Ok(shown) => shown,
        Err(failure) => return Some(settled(crate::seed::unreached(&failure))),
    };
    let state = if shown == wanted {
        State::AlreadyWired
    } else if ctx.dry_run {
        State::WouldWire {
            yours: Some(said(&shown)),
            ours: Some(said(&wanted)),
        }
    } else {
        match dashboard.apply(&wanted).await {
            Ok(()) => State::Wired,
            Err(failure) => State::Failed {
                detail: format!("the panel list could not be applied to the dashboard: {failure}"),
            },
        }
    };
    Some(settled(state))
}

/// Apply the dashboard the panel list again, as a change to what it is made from owes it,
/// as a seed pass does it, and say how that came out: nothing where the stack or the
/// record of what is installed cannot be read, or no dashboard is there to apply.
pub(crate) async fn reshow(ctx: &Ctx) -> Option<State> {
    let (services, installed, fillers) = super::managed(ctx)?;
    seed_dashboard(ctx, &services, &installed, &fillers)
        .await
        .map(|wiring| wiring.state)
}

/// A panel list by how much it shows.
fn said(panels: &Panels) -> String {
    let entries: usize = panels.groups.iter().map(|group| group.entries.len()).sum();
    format!(
        "{entries} entries in {} groups and {} page widgets",
        panels.groups.len(),
        panels.widgets.len()
    )
}

/// This connection, resting in `state`.
fn settled(state: State) -> Wiring {
    Wiring::settled(CONNECTION.to_owned(), state)
}
