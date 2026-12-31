//! The acts a media server lemonfiber does not run may be asked, and holding each call to them.
//!
//! Judged by the record as it stands when a call is made, so an adapter reached before a
//! server was connected is held to the lists too, and one reached for another server asks
//! nothing of the one that took its place.

use std::sync::Arc;

use lemonfiber_contract::capabilities::identity::source;
use lemonfiber_contract::capabilities::media::serve;
use lemonfiber_contract::capabilities::owner::claim;
use lemonfiber_contract::capabilities::server::connect;
use lemonfiber_contract::client::{Call, Permit};

use super::{opened_as, people, recorded, Connected, CHANGED, UNREAD};
use crate::app::{record, Ctx};
use crate::config::paths;

/// An act of a contract: the capability, and the operation.
pub(super) type Act = (&'static str, &'static str);

/// The acts that read, and leave the server as it was.
pub(super) const READING: [Act; 31] = [
    (source::CAPABILITY, "startup_completed"),
    (source::CAPABILITY, "household"),
    (source::CAPABILITY, "standing"),
    (source::CAPABILITY, "when_invited"),
    (source::CAPABILITY, "libraries"),
    (source::CAPABILITY, "ratings"),
    (source::CAPABILITY, "country"),
    (source::CAPABILITY, "sessions"),
    (source::CAPABILITY, "signs_devices_in"),
    (source::CAPABILITY, "passwords_changed"),
    (serve::CAPABILITY, "title"),
    (serve::CAPABILITY, "part_way"),
    (serve::CAPABILITY, "picture"),
    (serve::CAPABILITY, "holdings"),
    (serve::CAPABILITY, "playing"),
    (serve::CAPABILITY, "has_item"),
    (serve::CAPABILITY, "series_held"),
    (serve::CAPABILITY, "answers_to"),
    (serve::CAPABILITY, "listed_as"),
    (serve::CAPABILITY, "known_proxies"),
    (serve::CAPABILITY, "allowed_origins"),
    (serve::CAPABILITY, "declared"),
    (serve::CAPABILITY, "sessions"),
    (serve::CAPABILITY, "played"),
    (serve::CAPABILITY, "channels"),
    (serve::CAPABILITY, "guide"),
    (claim::CAPABILITY, "owner"),
    (claim::CAPABILITY, "claimed_by"),
    (connect::CAPABILITY, "who"),
    (connect::CAPABILITY, "guessing"),
    (connect::CAPABILITY, "sees"),
];

/// The acts on lemonfiber's own account there: made, given another password and taken away.
pub(super) const COMING_AND_GOING: [Act; 4] = [
    (connect::CAPABILITY, "ask_in"),
    (connect::CAPABILITY, "let_in"),
    (connect::CAPABILITY, "leave"),
    (source::CAPABILITY, "replace_admin_password"),
];

/// The acts a person does to sign in and out, and to close what they opened.
pub(super) const THEIR_OWN: [Act; 5] = [
    (source::CAPABILITY, "whoever"),
    (source::CAPABILITY, "sign_in_by_code"),
    (source::CAPABILITY, "signed_by_code"),
    (serve::CAPABILITY, "sign_out"),
    (serve::CAPABILITY, "untune"),
];

/// The acts that open a session on one account or write on it as whoever it is of: each is
/// held to the accounts lemonfiber made there and to the person who is signed in to it.
pub(super) const AS_THEM: [Act; 4] = [
    (serve::CAPABILITY, "signed_in"),
    (serve::CAPABILITY, "approve_code"),
    (serve::CAPABILITY, "progressed"),
    (serve::CAPABILITY, "tune"),
];

/// The acts on a key: each is held to the keys lemonfiber made there.
pub(super) const ON_KEYS: [Act; 6] = [
    (serve::CAPABILITY, "filed_as"),
    (serve::CAPABILITY, "dated"),
    (serve::CAPABILITY, "astray"),
    (serve::CAPABILITY, "account"),
    (serve::CAPABILITY, "mint"),
    (serve::CAPABILITY, "revoke"),
];

/// The acts on a person's account: each is held to the accounts lemonfiber made there.
pub(super) const ON_PEOPLE: [Act; 10] = [
    (source::CAPABILITY, "invite"),
    (source::CAPABILITY, "claim"),
    (source::CAPABILITY, "unclaim"),
    (source::CAPABILITY, "allow"),
    (source::CAPABILITY, "claimable"),
    (source::CAPABILITY, "suspend"),
    (source::CAPABILITY, "reset"),
    (source::CAPABILITY, "unhold"),
    (source::CAPABILITY, "opens_without_password"),
    (source::CAPABILITY, "withdraw"),
];

/// The acts that make something there, which none does once the server is being left.
const MAKING: [Act; 2] = [(serve::CAPABILITY, "mint"), (source::CAPABILITY, "invite")];

/// Said of an act that would make something at a server that is being left.
pub(super) const BEING_LEFT: &str =
    "this media server is being disconnected, so nothing is made there any more";

/// Said of a sign-in, and of an act of whoever signed in, while no media server is lemonfiber's to
/// sign anybody in at.
pub(super) const NOT_IN_YET: &str =
    "the media server is being changed, so nobody can sign in to it through lemonfiber until that \
     is finished";

/// Said of an act left to whoever runs the server.
pub(super) const NOT_RUN: &str =
    "lemonfiber does not run this media server, so it changed nothing there";

/// What holds calls to the adapter answering for `service` to the acts allowed on a server
/// lemonfiber does not run, judged by the record as it stands when each call is made. `media`
/// is whether that adapter answers for a media server at all; nothing holds one that does not
/// and answers for no connected server.
pub(crate) fn permit(ctx: &Ctx, service: &str, media: bool) -> Option<Arc<dyn Permit>> {
    let since = Standing::now(ctx, service).whose();
    (media || matches!(since, Whose::Theirs(_))).then(|| {
        Arc::new(Held {
            ctx: ctx.clone(),
            service: service.to_owned(),
            since,
        }) as Arc<dyn Permit>
    })
}

/// Which server stands behind an adapter, as the record says.
enum Standing {
    /// The one lemonfiber runs.
    Ours,
    /// The connected one.
    Theirs(Box<Connected>),
    /// It is not known, since the record cannot be read.
    Unread,
}

/// The same, as far as one is told from another.
#[derive(Debug, PartialEq, Eq)]
enum Whose {
    Ours,
    Theirs(String),
    Unread,
}

impl Standing {
    fn now(ctx: &Ctx, service: &str) -> Self {
        match recorded(ctx) {
            Ok(Some(connected)) if connected.service == service => {
                Self::Theirs(Box::new(connected))
            }
            Ok(_) => Self::Ours,
            Err(_) => Self::Unread,
        }
    }

    fn whose(&self) -> Whose {
        match self {
            Self::Ours => Whose::Ours,
            Self::Theirs(connected) => Whose::Theirs(connected.server.id.clone()),
            Self::Unread => Whose::Unread,
        }
    }
}

/// Holds each call to the lists where the server is the connected one, and to nothing where
/// it is lemonfiber's own.
struct Held {
    ctx: Ctx,
    /// The service the adapter answers for.
    service: String,
    /// Whose server stood behind it when the adapter was reached.
    since: Whose,
}

/// Said where the connection ended while something there was being asked about.
pub(super) const ENDED: &str = "lemonfiber is no longer connected to this media server";

/// Said where what crossed is not what the act posts or answers.
pub(super) const MISREAD: &str = "what was asked could not be read, so nothing was done with it";

/// What lemonfiber made on the server it is connected to, as the record holds it.
pub(super) struct Ledger<'a> {
    ctx: &'a Ctx,
    /// What the name of each key made there ends in.
    pub(super) mark: String,
}

impl Ledger<'_> {
    /// The record as it stands.
    pub(super) fn made(&self) -> Result<Connected, String> {
        recorded(self.ctx)
            .map_err(|_| UNREAD.to_owned())?
            .ok_or_else(|| ENDED.to_owned())
    }

    /// Change the record as `change` does.
    pub(super) fn change(&self, change: &dyn Fn(&mut Connected)) -> Result<(), String> {
        self.made()?;
        record::changed::<Option<Connected>>(self.ctx, paths::CONNECTED, &mut |kept| {
            if let Some(connected) = kept {
                change(connected);
            }
        })
        .map_err(|problem| problem.summary)
    }
}

/// `text` read as what an act posts or answers.
pub(super) fn posted<T: serde::de::DeserializeOwned>(text: &str) -> Result<T, String> {
    serde_json::from_str(text).map_err(|_| MISREAD.to_owned())
}

impl Held {
    /// What is written down of the server the adapter was reached for, nothing where that is
    /// lemonfiber's own.
    ///
    /// # Errors
    ///
    /// Where another stands there by now, or it is not known which does.
    fn standing(&self) -> Result<Option<Box<Connected>>, &'static str> {
        let now = Standing::now(&self.ctx, &self.service);
        if matches!(now, Standing::Unread) {
            return Err(UNREAD);
        }
        if now.whose() != self.since {
            return Err(match (&self.since, now) {
                (Whose::Theirs(_), Standing::Ours) => ENDED,
                _ => CHANGED,
            });
        }
        Ok(match now {
            Standing::Theirs(connected) => Some(connected),
            Standing::Ours | Standing::Unread => None,
        })
    }

    fn ledger(&self, connected: &Connected) -> Ledger<'_> {
        Ledger {
            ctx: &self.ctx,
            mark: connected.mark.clone(),
        }
    }
}

impl Permit for Held {
    fn asking(&self, call: Call<'_>) -> Result<Option<String>, String> {
        let act = (call.capability, call.operation);
        let connected = match self.standing() {
            Err(UNREAD) if READING.contains(&act) => return Ok(None),
            standing => match standing? {
                Some(connected) => connected,
                None => return Ok(None),
            },
        };
        if MAKING.contains(&act) && (connected.leaving.is_some() || connected.returning) {
            return Err(BEING_LEFT.to_owned());
        }
        let leaves_another = act == (connect::CAPABILITY, "leave")
            && !connected.account.as_ref().is_some_and(|account| {
                posted::<people::On>(call.asked).is_ok_and(|on| on.id == account.id)
            });
        if leaves_another {
            return Err(people::THERE_BEFORE.to_owned());
        }
        if connected.closed() && (THEIR_OWN.contains(&act) || AS_THEM.contains(&act)) {
            return Err(NOT_IN_YET.to_owned());
        }
        let listed =
            READING.contains(&act) || THEIR_OWN.contains(&act) || COMING_AND_GOING.contains(&act);
        let tried_open = act == (source::CAPABILITY, "whoever") && !names_a_password(call.asked);
        if listed && !tried_open {
            return Ok(None);
        }
        if AS_THEM.contains(&act) {
            let them: people::Them = posted(call.asked)?;
            return opened_as(&self.ctx, &them.member)
                .map(|()| None)
                .map_err(str::to_owned);
        }
        if ON_KEYS.contains(&act) {
            return self.ledger(&connected).asking_of_a_key(call);
        }
        if ON_PEOPLE.contains(&act) {
            return self
                .ledger(&connected)
                .asking_of_a_person(call)
                .map(|()| None);
        }
        Err(NOT_RUN.to_owned())
    }

    fn answering(&self, call: Call<'_>, answer: &str) -> Result<Option<String>, String> {
        let act = (call.capability, call.operation);
        if self.since == Whose::Ours || !(ON_KEYS.contains(&act) || ON_PEOPLE.contains(&act)) {
            return Ok(None);
        }
        let Some(connected) = self.standing()? else {
            return Ok(None);
        };
        let ledger = self.ledger(&connected);
        if ON_KEYS.contains(&act) {
            ledger.answering_of_a_key(call, answer)
        } else {
            ledger.answering_of_a_person(call, answer).map(|()| None)
        }
    }

    fn untaken(&self, call: Call<'_>) {
        if let Ok(Some(connected)) = self.standing() {
            let ledger = self.ledger(&connected);
            let _ = match (call.capability, call.operation) {
                (serve::CAPABILITY, "mint") => ledger.unminted(call),
                (source::CAPABILITY, "invite") => ledger.uninvited(call),
                _ => Ok(()),
            };
        }
    }
}

/// Whether a sign-in posting `asked` carries a password, an account being never tried
/// without one.
fn names_a_password(asked: &str) -> bool {
    serde_json::from_str::<source::whoever::Asked>(asked)
        .is_ok_and(|asked| !asked.password.is_empty())
}
