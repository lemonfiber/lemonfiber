//! The media server a household is reached through once the stack's own has moved into
//! its plugin.
//!
//! Jellyfin's first-party plugin as the bundle pins it, recorded where a context keeps
//! its plugins: the plugin's Jellyfin standing in for the stack's, and its adapter keyed
//! where its configuration is written and published on the host's loopback, answering the
//! media server's contracts over whatever transport the test scripts. [`identity`] and
//! [`mod@serve`] name the path each operation is asked at, so a script answers the contract
//! rather than the server behind it.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use lemonfiber_contract::capabilities::{identity::source, invite::decline, media::serve};
use lemonfiber_core::app::Ctx;
use lemonfiber_core::plugin::Installed;
use lemonfiber_core::ports::http::{Http as _, Request};
use lemonfiber_core::ports::service::{
    Access, Certificate, Claims, Declined, Invited, Lapsed, LockedOuts, Locks, Member,
    NamedLibrary, PasswordChanged, PasswordsChanged, TakenOut,
};
use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::support::Reporting;
use serde_json::Value;

pub use super::adapted::{
    answered, holding_keys, refused, refusing, taken, unavailable, KEY, PORT,
};
use super::adapted::{asked_at, path_of, running as running_all, Adapted};
use super::guards::DECLINE;

/// The plugin the media server moved into.
pub const PLUGIN: &str = "jellyfin";

/// The service speaking the media server's contracts.
pub const ADAPTER: &str = "jellyfin-adapter";

/// The media server's plugin and the adapter in front of it.
pub const MOVED: Adapted = Adapted {
    plugin: PLUGIN,
    adapter: ADAPTER,
    port: PORT,
};

/// Where `operation` of `identity.source` is asked.
#[must_use]
pub fn identity(operation: &str) -> &'static str {
    path_of(source::CAPABILITY, source::MAJOR, operation)
}

/// Where `operation` of `media.serve` is asked.
#[must_use]
pub fn serve(operation: &str) -> &'static str {
    path_of(serve::CAPABILITY, serve::MAJOR, operation)
}

/// Jellyfin's plugin as the bundle pins it, recorded as installed from its embedded tree.
#[must_use]
pub fn moved() -> Option<Installed> {
    MOVED.installed()
}

/// The engine's account of [`ADAPTER`] running healthy, published on [`PORT`].
#[must_use]
pub fn running() -> Reporting {
    MOVED.running()
}

/// Where [`ADAPTER`]'s key is written in `ctx`'s stack: nothing where `ctx` names no
/// stack directory.
#[must_use]
pub fn key_at(ctx: &Ctx) -> Option<std::path::PathBuf> {
    MOVED.key_at(ctx)
}

/// `ctx`'s stack with the media server moved in: [`moved`] recorded beside the env file
/// its settings name, with every plugin recorded there before, and [`ADAPTER`] keyed
/// where its configuration is written. The register is left alone where `ctx` names no
/// env file, and the key where it names no stack directory.
pub fn moved_in(ctx: &Ctx) {
    MOVED.moved_in(ctx);
}

/// `ctx` reaching its media server moved into its plugin: [`moved_in`], with the engine
/// saying [`ADAPTER`] runs as [`running`] does.
#[must_use]
pub fn reaching(ctx: Ctx) -> Ctx {
    MOVED.reaching(ctx)
}

/// [`reaching`] beside the service invitations are answered by, which [`household`] scripts.
#[must_use]
pub fn inviting(ctx: Ctx) -> Ctx {
    let mut ctx = reaching(ctx);
    ctx.seams.engine = std::sync::Arc::new(running_to_invite());
    DECLINE.moved_in(&ctx);
    ctx
}

/// `ctx`'s media server, moved in already, with the household's accounts held at `host`, a
/// service outside the stack.
pub fn held_at(ctx: &Ctx, host: &str) {
    let _ = moved().map(|mut installed| {
        for placed in &mut installed.services {
            if placed.service == ADAPTER {
                placed.fields.accounts_at = Some(host.to_owned());
            }
        }
        MOVED.moved_in_as(ctx, installed);
    });
}

/// When every claimed account in these fixtures was last seen.
pub const LAST_SEEN: lemonfiber_core::instant::Instant =
    lemonfiber_core::instant::Instant::from_seconds(1_767_225_600);

/// Somebody the media server holds an account for, opening every library, who has set a
/// password where `claimed`.
#[must_use]
pub fn member(id: &str, name: &str, claimed: bool) -> Member {
    Member {
        id: id.to_owned(),
        name: name.to_owned(),
        claimed,
        tells_password: true,
        last_signed_in: None,
        locks: Some(Locks::After { wrong: 5 }),
        taken_out: TakenOut::NotKnown,
        access: Access {
            every_library: true,
            ..Access::default()
        },
        last_seen: claimed.then_some(LAST_SEEN),
    }
}

/// The media server naming the password of each account of `since` as changed when `since` says,
/// its record reaching back however far it is asked.
#[must_use]
pub fn changed(since: &[Invited]) -> Answer {
    let changed = since.iter().map(|one| PasswordChanged {
        member: one.member.clone(),
        at: one.at,
    });
    answered(&PasswordsChanged {
        reaches_back: true,
        changed: changed.collect(),
    })
}

/// Where `operation` of `invite.decline` is asked.
#[must_use]
pub fn declining(operation: &str) -> &'static str {
    path_of(decline::CAPABILITY, decline::MAJOR, operation)
}

/// Every operation an offer or a reset asks of the service that answers invitations, by one
/// that serves its page, takes what it is handed and has nothing recorded.
#[must_use]
pub fn answering_invitations() -> Vec<(&'static str, Vec<Answer>)> {
    vec![
        (declining("page"), vec![answered(&"/invitation/{token}")]),
        (declining("apply_invitations"), vec![taken()]),
        (declining("claims"), vec![answered(&Claims::default())]),
        (declining("locks"), vec![answered(&LockedOuts::default())]),
        (
            declining("refusals"),
            vec![answered(&Vec::<Declined>::new())],
        ),
        (declining("lapses"), vec![answered(&Vec::<Lapsed>::new())]),
    ]
}

/// Every identity operation an offer, a reset, a removal or a sweep makes, answered by a
/// server holding `members` that makes `invited` when asked to invite somebody, records
/// `since` as when each invitation was made and its password set, names no library, certificate
/// or country, and takes every write, beside [`answering_invitations`].
#[must_use]
pub fn household(
    members: &[Member],
    invited: &Member,
    since: &[Invited],
) -> Vec<(&'static str, Vec<Answer>)> {
    let mut routes = vec![
        (identity("household"), vec![answered(&members)]),
        (identity("when_invited"), vec![answered(&since)]),
        (identity("passwords_changed"), vec![changed(since)]),
        (identity("invite"), vec![answered(invited)]),
        (
            identity("libraries"),
            vec![answered(&Vec::<NamedLibrary>::new())],
        ),
        (
            identity("ratings"),
            vec![answered(&Vec::<Certificate>::new())],
        ),
        (identity("country"), vec![answered(&None::<String>)]),
        (identity("claimable"), vec![taken()]),
        (identity("allow"), vec![taken()]),
        (identity("reset"), vec![taken()]),
        (identity("unhold"), vec![taken()]),
        (identity("withdraw"), vec![taken()]),
        (identity("suspend"), vec![taken()]),
    ];
    routes.extend(answering_invitations());
    routes
}

/// `ctx` asking its media server moved into its plugin through `fillers` it was handed,
/// wherever their stack is written: the engine saying [`ADAPTER`] runs as [`running`]
/// does, and [`ADAPTER`]'s key held wherever its configuration directory is.
#[must_use]
pub fn asking(ctx: Ctx) -> Ctx {
    MOVED.asking(ctx)
}

/// `ctx` with its media server moved into its plugin wherever its stack is written:
/// [`moved_in`], and [`ADAPTER`]'s key held wherever its configuration directory is. The
/// engine stays `ctx`'s own, which says [`ADAPTER`] runs where it holds [`running`].
#[must_use]
pub fn keyed_in(ctx: Ctx) -> Ctx {
    MOVED.keyed_in(ctx)
}

/// [`keyed_in`] beside the service invitations are answered by, keyed the same way. The
/// engine stays `ctx`'s own, which says both run where it holds [`running_to_invite`].
#[must_use]
pub fn inviting_in(ctx: Ctx) -> Ctx {
    DECLINE.keyed_in(keyed_in(ctx))
}

/// The engine's account of [`ADAPTER`] and the service invitations are answered by, both
/// running healthy.
#[must_use]
pub fn running_to_invite() -> Reporting {
    running_all(&[MOVED, DECLINE])
}

/// The record of offers holding `offers`, each by its account, as lemonfiber writes it.
#[must_use]
pub fn on_offer(offers: &serde_json::Value) -> String {
    serde_json::json!({ "format": 2, "offers": offers }).to_string()
}

/// What `operation` of `identity.source` was asked in `sent`, in order.
#[must_use]
pub fn asked(sent: &[Request], operation: &str) -> Vec<serde_json::Value> {
    asked_at(sent, identity(operation))
}

/// What `operation` of `media.serve` was asked in `sent`, in order.
#[must_use]
pub fn served(sent: &[Request], operation: &str) -> Vec<serde_json::Value> {
    asked_at(sent, serve(operation))
}

/// The accounts `operation` of `identity.source` was asked about in `sent`, in order.
#[must_use]
pub fn asked_about(sent: &[Request], operation: &str) -> Vec<String> {
    asked(sent, operation)
        .iter()
        .filter_map(|asked| asked.get("id")?.as_str().map(str::to_owned))
        .collect()
}

/// What the media server is asked that changes who is in the household or what they may do.
const KEEPS: [&str; 5] = ["invite", "allow", "claimable", "suspend", "withdraw"];

/// `server` holding what it takes: an account it makes is in the household afterwards, and one
/// is narrowed, switched on or off, or gone as it was asked.
#[must_use]
pub fn keeping(server: Arc<Fake>) -> Arc<Fake> {
    let kept: Arc<Mutex<Vec<(&'static str, Value)>>> = Arc::default();
    Fake::handing(move |request| {
        let (server, kept) = (Arc::clone(&server), Arc::clone(&kept));
        Box::pin(async move {
            let mut response = server.send(&request).await?;
            let taken = (200..300).contains(&response.status);
            let mut kept = kept.lock().unwrap_or_else(PoisonError::into_inner);
            let asked = |operation: &&str| request.url.ends_with(identity(operation));
            if taken && asked(&"household") {
                response.body = standing(&response.body, &kept);
            } else if let Some(operation) = KEEPS.into_iter().find(asked).filter(|_| taken) {
                let said = if operation == "invite" {
                    response.body.as_str()
                } else {
                    request.body.as_deref().unwrap_or_default()
                };
                kept.push((operation, serde_json::from_str(said).unwrap_or_default()));
            }
            drop(kept);
            Ok(response)
        })
    })
}

/// `server` that says it took `operation` and does not, the first `times` it is asked.
#[must_use]
pub fn losing(server: Arc<Fake>, operation: &'static str, times: usize) -> Arc<Fake> {
    let taking = Fake::always(taken());
    let asked = AtomicUsize::new(0);
    Fake::handing(move |request| {
        let loses = request.url.ends_with(identity(operation))
            && asked.fetch_add(1, Ordering::SeqCst) < times;
        let answering = Arc::clone(if loses { &taking } else { &server });
        Box::pin(async move { answering.send(&request).await })
    })
}

/// The household `body` says, after each change in `kept`.
fn standing(body: &str, kept: &[(&'static str, Value)]) -> String {
    let mut household: Vec<Value> = serde_json::from_str(body).unwrap_or_default();
    for (operation, said) in kept {
        let same = |one: &Value| one.get("id") == said.get("id");
        match *operation {
            "invite" if !household.iter().any(same) => household.push(said.clone()),
            "withdraw" => household.retain(|one| !same(one)),
            _ => {
                for access in household
                    .iter_mut()
                    .filter(|one| same(one))
                    .filter_map(|one| one.get_mut("access"))
                {
                    changed_to(access, operation, said.get("allowed"));
                }
            }
        }
    }
    serde_json::to_string(&household).unwrap_or_default()
}

/// `access` as `operation` leaves it, narrowed to what it was `allowed` where that was said.
fn changed_to(access: &mut Value, operation: &str, allowed: Option<&Value>) {
    match operation {
        "suspend" => access["disabled"] = true.into(),
        "claimable" => access["disabled"] = false.into(),
        _ => {}
    }
    let chosen = allowed.and_then(Value::as_object).into_iter().flatten();
    for (part, value) in chosen.filter(|(_, value)| !value.is_null()) {
        access[part.as_str()] = value.clone();
        if part == "libraries" {
            access["every_library"] = false.into();
        }
    }
}

#[cfg(test)]
#[path = "media/tests.rs"]
mod tests;
