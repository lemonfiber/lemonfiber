//! The Usenet login the operator gave, set on each Usenet client.
//!
//! The account the client holds at the provider's host is lemonfiber's, found by that
//! host rather than by a name. The seed keeps, per client, where and as whom it last set
//! it and a tag of the whole login signed under the secret store's own key, never the
//! password: a client still holding the account as set, with a login matching the tag,
//! is written nothing. One the operator changed in the client since is kept as drift.
//! An account lemonfiber set at a host the settings no longer name is left where it is
//! and named, since it may be one the operator still pays for.

use super::Ctx;
use crate::app::configuring::providing::{self, Reached, Set};
use crate::baseline::Baseline;
use crate::ports::service::{ProviderAt, ProviderLogin, UsenetAccount, UsenetAccounts};
use crate::seed::{State, Wiring};
use crate::wiring::Fillers;

/// The fields of a client's baseline the account lemonfiber set there is kept under.
const HOST: &str = "provider:host";
const PORT: &str = "provider:port";
const TLS: &str = "provider:tls";
const USERNAME: &str = "provider:username";
const LOGIN: &str = "provider:login";
/// The host an account lemonfiber set earlier stands at, once the settings name another.
const LEFT: &str = "provider:left";

/// Set the Usenet login on every Usenet client the wiring uses, each reported on its
/// own: nothing where the settings hold no login.
pub(super) async fn seed_provider(
    ctx: &Ctx,
    fillers: &Fillers,
    baseline: &mut Baseline,
) -> Vec<Wiring> {
    let Some(login) = providing::login(ctx) else {
        return Vec::new();
    };
    let mut wirings = Vec::new();
    for one in providing::clients(ctx, fillers).await {
        let connection = format!("{} Usenet account", one.name);
        let client = match &one.reached {
            Reached::Over(client) => client,
            Reached::Unanswered => {
                wirings.push(Wiring::settled(
                    connection,
                    State::Skipped {
                        reason: format!(
                            "{} cannot be asked over download.usenet yet; a later run will \
                             complete it",
                            one.name
                        ),
                    },
                ));
                continue;
            }
            Reached::Withheld(withheld) => {
                wirings.push(Wiring::settled(
                    connection,
                    State::NotGranted {
                        credential: withheld.setting.to_owned(),
                        cure: withheld.cure(),
                    },
                ));
                continue;
            }
        };
        let asked = Asked {
            id: &one.id,
            name: &one.name,
            login: &login,
        };
        wirings.push(provided(ctx, client, &asked, connection, baseline).await);
    }
    wirings
}

/// One client the login is set on: the id its baseline is kept under, the name it is
/// reported by, and the login.
pub(super) struct Asked<'a> {
    pub(super) id: &'a str,
    pub(super) name: &'a str,
    pub(super) login: &'a ProviderLogin,
}

/// What became of the login on one client.
pub(super) async fn provided(
    ctx: &Ctx,
    client: &dyn UsenetAccounts,
    asked: &Asked<'_>,
    connection: String,
    baseline: &mut Baseline,
) -> Wiring {
    let accounts = match client.accounts().await {
        Ok(accounts) => accounts,
        Err(failure) => return Wiring::settled(connection, crate::seed::unreached(&failure)),
    };
    let login = asked.login;
    let holds = providing::held_at(&accounts, &login.host);
    let set = last_set(baseline, asked.id);
    let tag = providing::tag(ctx, login, !ctx.dry_run);
    let kept = baseline.expected(asked.id, LOGIN);
    let tagged =
        matches!((kept, &tag), (Some(kept), Some(now)) if crate::ports::digest::same(kept, now));
    let state = match &holds {
        Some(at) if providing::same(at, login) && tagged => State::AlreadyWired,
        Some(at) if drifted(at, login, set.as_ref()) => State::Drifted,
        _ if ctx.dry_run => State::WouldWire {
            yours: holds.as_ref().map(providing::described),
            ours: Some(providing::described(&login.at())),
        },
        _ => {
            let connections = crate::settings::usenet_connections(ctx);
            let outcome = providing::set(client, login, connections).await;
            let before = Before { accounts, tag };
            return settled(ctx, asked, connection, &outcome, before, baseline);
        }
    };
    let mut wiring = Wiring::settled(connection, state);
    left_behind(&mut wiring, asked, &accounts, baseline);
    wiring
}

/// What the client held before the write, and what lemonfiber kept of it.
struct Before {
    /// Every account the client held.
    accounts: Vec<UsenetAccount>,
    /// The tag of the login being set.
    tag: Option<String>,
}

/// The wiring a write came to, with the baseline it leaves.
fn settled(
    ctx: &Ctx,
    asked: &Asked<'_>,
    connection: String,
    outcome: &Set,
    before: Before,
    baseline: &mut Baseline,
) -> Wiring {
    let Before { accounts, tag } = before;
    let state = match outcome {
        Set::Held(at) => {
            remember(ctx, baseline, asked.id, at, tag.as_deref());
            State::Wired
        }
        Set::Unsupported(detail) => {
            let mut wiring = Wiring::settled(
                connection,
                State::Skipped {
                    reason: providing::unsupported(asked.name, detail),
                },
            );
            wiring.escalate(
                format!(
                    "{} does not hold the Usenet login the settings name",
                    asked.name
                ),
                format!("update the {} plugin, then run lemonfiber seed", asked.name),
            );
            return wiring;
        }
        Set::Failed(failure) => crate::seed::unreached(failure),
        Set::Unheld(_) => State::Failed {
            detail: providing::unset(asked.name, outcome).unwrap_or_default(),
        },
    };
    let mut wiring = Wiring::settled(connection, state);
    left_behind(&mut wiring, asked, &accounts, baseline);
    wiring
}

/// Whether the account `at` holds was changed in the client since lemonfiber set it:
/// it is neither the login nor what was last set there.
fn drifted(at: &ProviderAt, login: &ProviderLogin, set: Option<&ProviderAt>) -> bool {
    !providing::same(at, login)
        && set.is_some_and(|set| {
            set.is_at(&at.host)
                && (set.port, set.tls, set.username.as_str())
                    != (at.port, at.tls, at.username.as_str())
        })
}

/// Name the account lemonfiber set at a host the settings no longer name, while the client
/// still holds one there, and let it go once it holds none.
fn left_behind(
    wiring: &mut Wiring,
    asked: &Asked<'_>,
    accounts: &[UsenetAccount],
    baseline: &mut Baseline,
) {
    let Some(left) = baseline.expected(asked.id, LEFT).map(str::to_owned) else {
        return;
    };
    if left.eq_ignore_ascii_case(&asked.login.host) || providing::held_at(accounts, &left).is_none()
    {
        baseline.forget(asked.id, LEFT);
        return;
    }
    if !wiring.severity.is_warning() {
        wiring.escalate(
            format!(
                "{} still holds the Usenet account lemonfiber set at {left}, which the \
                 settings no longer name",
                asked.name
            ),
            format!(
                "remove it in {} if that account is no longer used",
                asked.name
            ),
        );
    }
}

/// Where and as whom lemonfiber last set the account on the client kept under `id`.
fn last_set(baseline: &Baseline, id: &str) -> Option<ProviderAt> {
    Some(ProviderAt {
        host: baseline.expected(id, HOST)?.to_owned(),
        port: baseline.expected(id, PORT)?.parse().ok()?,
        tls: baseline.expected(id, TLS)? == "true",
        username: baseline.expected(id, USERNAME)?.to_owned(),
    })
}

/// Keep that the client under `id` holds `at`, set from a login tagged `tag`, and the host
/// lemonfiber set an account at before where that was another.
pub(crate) fn remember(
    ctx: &Ctx,
    baseline: &mut Baseline,
    id: &str,
    at: &ProviderAt,
    tag: Option<&str>,
) {
    if let Some(earlier) = last_set(baseline, id).filter(|earlier| !earlier.is_at(&at.host)) {
        baseline.record(id, LEFT, &earlier.host, ctx.stamp());
    }
    record(ctx, baseline, id, at, tag);
}

/// Keep that the client under `id` holds `at`, set from a login tagged `tag`.
fn record(ctx: &Ctx, baseline: &mut Baseline, id: &str, at: &ProviderAt, tag: Option<&str>) {
    let stamp = ctx.stamp();
    baseline.record(id, HOST, &at.host, stamp);
    baseline.record(id, PORT, &at.port.to_string(), stamp);
    baseline.record(id, TLS, &at.tls.to_string(), stamp);
    baseline.record(id, USERNAME, &at.username, stamp);
    match tag {
        Some(tag) => baseline.record(id, LOGIN, tag, stamp),
        None => baseline.forget(id, LOGIN),
    }
}

#[cfg(test)]
mod tests;
