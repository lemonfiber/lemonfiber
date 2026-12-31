//! The media server a household is reached through once the stack's own has moved into
//! its plugin.
//!
//! Jellyfin's first-party plugin as the bundle pins it, recorded where a context keeps
//! its plugins: the plugin's Jellyfin standing in for the stack's, and its adapter keyed
//! where its configuration is written and published on the host's loopback, answering the
//! media server's contracts over whatever transport the test scripts. [`identity`] and
//! [`mod@serve`] name the path each operation is asked at, so a script answers the contract
//! rather than the server behind it.

use std::sync::{Arc, Mutex};

use lemonfiber_contract::capabilities::{identity::source, invite::decline, media::serve};
use lemonfiber_core::app::Ctx;
use lemonfiber_core::plugin::Installed;
use lemonfiber_core::ports::http::{Http, Request, Response};
use lemonfiber_core::ports::service::{
    Access, Certificate, Claims, Declined, Invited, Lapsed, LockedOuts, Locks, Member,
    NamedLibrary, Opening, PasswordChanged, PasswordsChanged, TakenOut,
};
use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::support::Reporting;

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

/// [`moved`], its adapter speaking `identity.source` at `minor`.
#[must_use]
pub fn speaking(minor: u32) -> Option<Installed> {
    let mut installed = moved()?;
    let spoken = installed
        .services
        .iter_mut()
        .flat_map(|one| &mut one.speaks);
    for spoken in spoken.filter(|one| one.starts_with(source::CAPABILITY)) {
        *spoken = lemonfiber_contract::spoken_at(source::CAPABILITY, source::MAJOR, minor);
    }
    Some(installed)
}

/// The name of the account lemonfiber signs in with.
const OWN: &str = "admin";

/// The minor of `identity.source` that offers trying an account without a password.
const TRIED_FROM: u32 = 2;

/// [`moved_in`], its adapter offering to try an account without a password.
pub fn tried_in(ctx: &Ctx) {
    if let Some(installed) = speaking(TRIED_FROM) {
        MOVED.moved_in_as(ctx, installed);
    }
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
/// or country, opens each of `members` in turn without a password where they have none, and takes
/// every write, beside [`answering_invitations`].
#[must_use]
pub fn household(
    members: &[Member],
    invited: &Member,
    since: &[Invited],
) -> Vec<(&'static str, Vec<Answer>)> {
    let mut tries: Vec<Answer> = members
        .iter()
        .filter(|one| !one.access.disabled && !one.name.eq_ignore_ascii_case(OWN))
        .map(|one| {
            answered(if one.claimed {
                &Opening::Asks
            } else {
                &Opening::Opens
            })
        })
        .collect();
    if tries.is_empty() {
        tries.push(answered(&Opening::Asks));
    }
    let mut routes = vec![
        (identity("opens_without_password"), tries),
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

/// What was done to the accounts of a server since it last came with other ones.
#[derive(Default)]
struct Done {
    /// Whom it last said it holds, before any of that.
    held: String,
    /// Each operation on an account that was taken, with whose, in order.
    each: Vec<(&'static str, String)>,
}

/// The operations on an account a server of [`remembering`] remembers.
const REMEMBERED: [&str; 3] = ["withdraw", "suspend", "claimable"];

/// A media server answering by `routes`, each in turn, that remembers whom it switched off, let in
/// again or took away: it says so of the accounts of each `household` those routes answer, until
/// they answer other ones, as data that is put back does.
#[must_use]
pub fn remembering(routes: Vec<(&'static str, Vec<Answer>)>) -> Arc<Fake> {
    let server = Fake::by_path_in_turn(routes);
    let done = Arc::new(Mutex::new(Done::default()));
    Fake::handing(move |request| {
        let (server, done) = (Arc::clone(&server), Arc::clone(&done));
        Box::pin(async move {
            let answer = server.send(&request).await?;
            Ok(done.lock().map_or(answer.clone(), |mut done| {
                done.remembered(&request, answer.clone())
            }))
        })
    })
}

impl Done {
    /// `answer` to `request` as a server that did all of this gives it.
    fn remembered(&mut self, request: &Request, answer: Response) -> Response {
        let operation = REMEMBERED
            .iter()
            .find(|one| request.url.contains(identity(one)));
        if let Some(operation) = operation.filter(|_| (200..300).contains(&answer.status)) {
            let whose = asked_about(std::slice::from_ref(request), operation);
            self.each
                .extend(whose.into_iter().map(|id| (*operation, id)));
        }
        if !request.url.contains(identity("household")) {
            return answer;
        }
        let Ok(mut held) = serde_json::from_str::<Vec<Member>>(&answer.body) else {
            return answer;
        };
        if self.held != answer.body {
            self.held.clone_from(&answer.body);
            self.each.clear();
        }
        for (operation, id) in &self.each {
            if *operation == "withdraw" {
                held.retain(|one| one.id != *id);
            }
            for one in held.iter_mut().filter(|one| one.id == *id) {
                one.access.disabled = *operation == "suspend";
                one.access.administrator = false;
            }
        }
        let body = serde_json::to_string(&held).unwrap_or_default();
        Response { body, ..answer }
    }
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

#[cfg(test)]
#[path = "media/tests.rs"]
mod tests;
