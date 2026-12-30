//! Making the media server the household's single sign-in.
//!
//! One account, not two: the request service authenticates against the media server
//! rather than keeping accounts of its own.
//!
//! Which server that is comes from what the stack says the request service asks for.
//! It asks for an identity source, and whatever fills that is what it signs in
//! against — so a service standing in for the bundled one is reached without a line
//! here changing, which is the test of whether the wiring was really converted.

use super::Ctx;
use crate::app::credentials::pending::{pending, promoted, settle};
use crate::app::credentials::Replacing;
use crate::app::targets::{record_secret, recorded_secret, MediaServer, NOT_LET_IN};
use crate::instant::Instant;

/// The media server's administrator, as the first half of the identity left it: how the
/// request service's owner signs in, or the state the identity rests in without a way to,
/// and the request service that asked for it, where one does.
pub(super) struct Admin {
    /// How the request service's owner signs in, or the state the identity rests in
    /// without a way to.
    administered: Result<Signing, crate::seed::State>,
    /// The request service that asks for the server, as the gate cleared it, where one
    /// does.
    requests: Option<crate::wiring::Filler>,
    /// Whether the administrator's password was recorded as in force before this run.
    held: bool,
}

/// How the request service's owner signs in through the media server.
enum Signing {
    /// As the server's administrator, with the password lemonfiber holds for it.
    Administrator {
        /// The account's name.
        name: String,
        /// Its password.
        password: String,
    },
    /// At the request gate's route, as the server is claimed over `owner.claim` and
    /// lemonfiber holds no administrator for it.
    Claimed,
}

/// The first half of making whatever fills the identity source the one the request
/// service signs in against: the media server's administrator, minted where its first-run
/// setup has not run.
///
/// Nothing where nothing fills the identity source. Minted whether or not a request
/// service asks for the server, since the server's adapter signs in with it. The admin
/// password is the one credential minted rather than read — recorded under the server's
/// pending setting on the run that mints it, before the setup is given it, moved to the
/// server's own setting once the server took it, and read back on a later run. One that a
/// run cut off left pending is settled first, since the server may have finished the setup
/// by itself. Moved here, before the second half, so the steps between the two can sign in with it.
pub(super) async fn seed_media_server_admin(
    ctx: &Ctx,
    server: Option<&MediaServer>,
) -> Option<Admin> {
    let server = server?;
    let requests = server.asked_by.clone();
    if server.claimed() {
        return Some(Admin {
            administered: Ok(Signing::Claimed),
            requests,
            held: false,
        });
    }
    let Some(name) = server.administrator() else {
        return Some(Admin {
            administered: Err(crate::seed::State::Skipped {
                reason: format!("{} {NOT_LET_IN}", server.name()),
            }),
            requests,
            held: false,
        });
    };
    let Some(client) = server.identifying(ctx).await else {
        return Some(Admin {
            administered: Err(crate::seed::State::Skipped {
                reason: format!(
                    "{} speaks the identity source's contract and cannot be asked over it",
                    server.name()
                ),
            }),
            requests,
            held: false,
        });
    };
    settle(ctx, server).await;
    let recorded = server.recorded_password(ctx);
    let replacing = pending(&server.setting);
    let minted = recorded_secret(ctx, &replacing);
    let keep = |password: &str| {
        record_secret(ctx, &replacing, password, crate::seed::OPERATION)
            .map_err(|failure| failure.to_string())
    };
    let administered = crate::seed::wire_media_server_admin(
        client.as_ref(),
        ctx.seams.random.as_ref(),
        crate::seed::Left {
            in_force: recorded.as_deref(),
            pending: minted.as_deref(),
        },
        ctx.dry_run,
        &keep,
    )
    .await
    .and_then(|password| handed(ctx, server, recorded.as_deref(), password))
    .map(|password| Signing::Administrator {
        name: name.to_owned(),
        password,
    });
    let held = matches!(&administered, Ok(Signing::Administrator { password, .. })
        if recorded.as_ref() == Some(password));
    Some(Admin {
        administered,
        requests,
        held,
    })
}

/// `password`, once it is recorded as the one in force and the server's adapter holds it.
///
/// One recorded on an earlier run is handed to the adapter again, so an adapter that has
/// never held it, as one moved in place has not, signs in with the password in force. One
/// the server took on this run is moved into place first, and a rehearsal writes nothing.
fn handed(
    ctx: &Ctx,
    server: &MediaServer,
    recorded: Option<&str>,
    password: String,
) -> Result<String, crate::seed::State> {
    if ctx.dry_run {
        return Ok(password);
    }
    let placed = if recorded == Some(password.as_str()) {
        Ok(())
    } else {
        promoted(ctx, &server.setting, &password, crate::seed::OPERATION)
    };
    placed
        .and_then(|()| {
            server.hand_upstream(ctx, &password).map_err(|why| {
                format!(
                    "{} could not be handed its administrator's password: {why}",
                    server.name()
                )
            })
        })
        .map(|()| password)
        .map_err(|detail| crate::seed::State::Failed { detail })
}

/// The second half: the request service signed in through the media server — at the
/// request gate's route to it where the stack runs the gate, and at the server's own
/// address on the stack's network where it does not — then, through the gate, handed the
/// token it reaches the server with after that.
pub(super) async fn seed_request_identity(
    ctx: &Ctx,
    services: &[lemonfiber_manifest::Service],
    fillers: &crate::wiring::Fillers,
    expected: &crate::baseline::Baseline,
    server: Option<&MediaServer>,
    admin: Option<Admin>,
) -> (Vec<crate::seed::Wiring>, crate::baseline::Baseline) {
    let mut records = crate::baseline::Baseline::new();
    let (
        Some(server),
        Some(Admin {
            administered,
            requests,
            held,
        }),
    ) = (server, admin)
    else {
        return (Vec::new(), records);
    };
    let Some(requests) = requests else {
        return (unasked(server, administered, held), records);
    };
    let Some(pairing) = server.pairing.as_ref() else {
        return (vec![unpaired(server)], records);
    };
    // The gate answers for the server only where it speaks the server's API.
    let gate = crate::app::gating::service(services).is_some() && server.gates();
    let server_url = signed_in_at(server, pairing, gate);

    let answering = fillers.fronting(&requests).unwrap_or(&requests);
    let Some(client) = crate::app::targets::requests_as_owner(ctx, answering).await else {
        return (Vec::new(), records);
    };
    let claimed = matches!(administered, Ok(Signing::Claimed));
    let wiring = match administered {
        Ok(Signing::Claimed) => {
            super::plex_linking::signed_in(ctx, fillers, client.as_ref(), server, gate).await
        }
        Ok(Signing::Administrator { name, password }) => {
            let handing =
                super::handing::handing(ctx, fillers, server, &requests, client.as_ref(), gate);
            crate::seed::wire_request_identity(
                client.as_ref(),
                pairing.protocol.clone(),
                (&name, &password),
                &server_url,
                handing.as_ref(),
                ctx.dry_run,
            )
            .await
        }
        Err(state) => crate::seed::Wiring::settled(crate::seed::IDENTITY.to_owned(), state),
    };

    // What the household is told and where the request service reaches the media server
    // are read and written with the request service's own key, which the setup above
    // is what writes, so the client is opened only now.
    let owner = crate::app::targets::requests_as_owner(ctx, answering)
        .await
        .unwrap_or(client);

    let plex = claimed && server.plex();
    let linked = match (gate, &wiring.state) {
        (true, state) if plex => {
            super::plex_linking::held_to_route(ctx, owner.as_ref(), &requests, server, state).await
        }
        (true, crate::seed::State::WouldWire { .. }) => {
            Some(super::linking::would_link(&requests, server))
        }
        (true, crate::seed::State::Wired | crate::seed::State::AlreadyWired) => Some(
            Box::pin(super::linking::seed_media_server_link(
                ctx,
                fillers,
                owner.as_ref(),
                &requests,
                server,
            ))
            .await,
        ),
        _ => None,
    };

    // The run that set the request service up is the one that showed it the
    // administrator's password, so that password is changed straight after it and the
    // one the request service saw opens nothing.
    let changed = (!claimed && wiring.state == crate::seed::State::Wired && !ctx.dry_run)
        .then(|| changed_after_setup(ctx, server));
    let changed = match changed {
        Some(changing) => Some(changing.await),
        None => None,
    };

    // What the household is told is its own managed field, reconciled whether or not
    // the identity above was wired this run: the identity step stops at a service
    // already initialised, and that is every install after the first.
    let (told, held) = crate::seed::wire_household_telling(
        owner.as_ref(),
        expected.entry(&requests.id, crate::seed::TELLING),
        ctx.dry_run,
    )
    .await;
    remember(&mut records, &requests.id, &told.state, &held, ctx.stamp());

    (
        [Some(wiring), linked, changed, Some(told)]
            .into_iter()
            .flatten()
            .collect(),
        records,
    )
}

/// Where the request service signs in through `server`: at the gate's route to it where
/// `gate` says the gate answers for it, and where `pairing` says it is where it does not.
fn signed_in_at(
    server: &MediaServer,
    pairing: &crate::app::targets::Pairing,
    gate: bool,
) -> String {
    if gate {
        let at = super::tokens::through_the_gate(server.id());
        format!("http://{}:{}{}", at.host, at.port, at.base)
    } else {
        pairing.at.url()
    }
}

/// What the report calls the change made after the request service was set up.
fn changed(server: &MediaServer) -> String {
    format!(
        "{}'s administrator password, changed once the request service was set up",
        server.name()
    )
}

/// What is said where the media server names no API the request service could sign the
/// household in through: an adapter whose upstream declares none.
fn unpaired(server: &MediaServer) -> crate::seed::Wiring {
    let plugin = server.brought_by().unwrap_or_default();
    crate::seed::Wiring::settled(
        crate::seed::IDENTITY.to_owned(),
        crate::seed::State::Skipped {
            reason: format!(
                "the plugin {plugin} brings {} without naming the API its upstream answers in, so \
                 the request service is not set up to sign the household in through it",
                server.name()
            ),
        },
    )
}

/// What the media server's administrator comes to with no request service asking for the
/// server: set up, or already, unless an owner claimed it; then the request service's
/// sign-in withheld for want of a grant, where it is.
fn unasked(
    server: &MediaServer,
    administered: Result<Signing, crate::seed::State>,
    held: bool,
) -> Vec<crate::seed::Wiring> {
    let state = match administered {
        Ok(Signing::Claimed) => None,
        Ok(Signing::Administrator { .. }) if held => Some(crate::seed::State::AlreadyWired),
        Ok(Signing::Administrator { .. }) => Some(crate::seed::State::Wired),
        Err(state) => Some(state),
    };
    state
        .map(|state| crate::seed::Wiring::settled(administrator(server), state))
        .into_iter()
        .chain(not_granted(server))
        .collect()
}

/// The request service's sign-in through the media server, where its plugin is not granted
/// the server administrator's username and password: settled until the operator grants it.
fn not_granted(server: &MediaServer) -> Option<crate::seed::Wiring> {
    let plugin = server.withheld()?;
    Some(crate::seed::Wiring::settled(
        crate::seed::IDENTITY.to_owned(),
        crate::seed::State::NotGranted {
            cure: crate::plugin::grant_command(plugin, &server.setting),
            credential: server.setting.clone(),
        },
    ))
}

/// What the report calls the media server's administrator, set up with no request service
/// asking for the server.
fn administrator(server: &MediaServer) -> String {
    format!(
        "{}'s administrator, which its adapter signs in with",
        server.name()
    )
}

/// Change the administrator's password, and say how that went.
async fn changed_after_setup(ctx: &Ctx, server: &MediaServer) -> crate::seed::Wiring {
    let failed = match crate::app::credentials::replace_admin_password(ctx, server, false).await {
        Ok(_) => return crate::seed::Wiring::settled(changed(server), crate::seed::State::Wired),
        Err(Replacing::Refused) => {
            format!("{} refused the password lemonfiber holds", server.name())
        }
        Err(Replacing::Unproven(detail) | Replacing::Unkept(detail)) => detail,
    };
    let mut wiring = crate::seed::Wiring::settled(
        changed(server),
        crate::seed::State::Failed { detail: failed },
    );
    wiring.escalate(
        format!(
            "The password the request service saw at setup still opens {}.",
            server.name()
        ),
        rotated_by(server),
    );
    wiring
}

/// What replaces the administrator's password by hand: the rotation for a first-party
/// server standing in for the stack's own, which keeps the stack's names, and the server
/// itself for any other plugin's, whose credentials lemonfiber does not rotate.
fn rotated_by(server: &MediaServer) -> String {
    if server.served.stands_in() {
        format!(
            "Run {}.",
            crate::plugin::rotate_command(crate::config::IDENTITY_SOURCE_ADMIN_PASSWORD_KEY)
        )
    } else {
        format!(
            "Change the administrator's password in {} itself, then record it with \
             lemonfiber config set {} <password>.",
            server.name(),
            server.setting
        )
    }
}

/// Write down what this pass leaves the telling at.
///
/// lemonfiber's own value where it wrote or confirmed one, and the operator's where
/// it found one it never wrote — adopted rather than reported as drift from an
/// expectation that was never formed. Everything else leaves the baseline alone,
/// which is what keeps a preserved edit preserved on the next run too.
fn remember(
    records: &mut crate::baseline::Baseline,
    service: &str,
    state: &crate::seed::State,
    held: &crate::ports::service::Telling,
    at: Instant,
) {
    match state {
        crate::seed::State::Wired | crate::seed::State::AlreadyWired => records.record(
            service,
            crate::seed::TELLING,
            &crate::seed::said(&crate::seed::wanted_telling()),
            at,
        ),
        crate::seed::State::Unmanaged => {
            records.adopt(service, crate::seed::TELLING, &crate::seed::said(held), at);
        }
        _ => {}
    }
}
