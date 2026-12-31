//! Whether a service takes the value one of its minted secrets was replaced with.
//!
//! A service that keeps a secret in its own data reads the one it is given only when it is
//! first set up, so writing a new one and starting it again proves nothing. It is asked
//! instead, through its adapter, with a read that presents the secret. One it does not take
//! is put back by undoing the run that made it. Until it has answered, the secret is marked
//! in the store, and the next seed asks again.

use std::time::Duration;

use futures_util::future::BoxFuture;
use lemonfiber_contract::adapter::{UPSTREAM_PASSWORD, UPSTREAM_USERNAME};
use lemonfiber_contract::capabilities::download::{torrent, usenet};
use lemonfiber_contract::capabilities::indexer::search;
use lemonfiber_contract::capabilities::library::curate;
use lemonfiber_contract::capabilities::network::egress;
use lemonfiber_contract::capabilities::owner::claim;
use lemonfiber_contract::capabilities::release::announce;
use lemonfiber_contract::capabilities::request::intake;
use lemonfiber_contract::capabilities::subtitles::fetch;
use lemonfiber_contract::Contracted;
use lemonfiber_manifest::container::Value;

use super::{copies, Amid};
use crate::app::targets::{spoken, Spoken};
use crate::app::Ctx;
use crate::credential::{Propagation, Rotation, Settled};
use crate::error::Reason;
use crate::instant::Instant;
use crate::journal::Kind;
use crate::plugin::{Installed, Placed, Secret};
use crate::ports::service::{
    Announcing, AppSync, Client, Failure, Finding, Owner, Ownership, Requests, Transfers,
};
use crate::seed::{State, Wiring};

/// The field of `upstream.json` an adapter reads its upstream's key from.
const API_KEY: &str = "api_key";

/// The two fields an adapter signs in to its upstream with.
const ACCOUNT: &[&str] = &[UPSTREAM_USERNAME, UPSTREAM_PASSWORD];

/// Every field an adapter reaches its upstream with.
const ANY: &[&str] = &[UPSTREAM_USERNAME, UPSTREAM_PASSWORD, API_KEY];

/// How often a service that does not answer yet is asked.
const ATTEMPTS: usize = 10;

/// How long is waited between one time and the next.
const BETWEEN: Duration = Duration::from_secs(3);

/// A read of an adapter that presents to its upstream what it was handed.
#[derive(Clone, Copy)]
enum Read {
    Owner,
    Identity,
    Usenet,
    Torrent,
    Applications,
    Providers,
    Filters,
    Account,
    Guard,
    /// Asked by lemonfiber itself, which signs in to the household's own ntfy.
    Ntfy,
}

/// Each capability an adapter is asked over, with the read and the fields it presents.
const READS: &[(&str, u32, Read, &[&str])] = &[
    (claim::CAPABILITY, claim::MAJOR, Read::Owner, ACCOUNT),
    (
        curate::CAPABILITY,
        curate::MAJOR,
        Read::Identity,
        &[API_KEY],
    ),
    (usenet::CAPABILITY, usenet::MAJOR, Read::Usenet, ANY),
    (torrent::CAPABILITY, torrent::MAJOR, Read::Torrent, ANY),
    (
        search::CAPABILITY,
        search::MAJOR,
        Read::Applications,
        &[API_KEY],
    ),
    (fetch::CAPABILITY, fetch::MAJOR, Read::Providers, &[API_KEY]),
    (
        announce::CAPABILITY,
        announce::MAJOR,
        Read::Filters,
        ACCOUNT,
    ),
    (intake::CAPABILITY, intake::MAJOR, Read::Account, &[API_KEY]),
    (egress::CAPABILITY, egress::MAJOR, Read::Guard, &[API_KEY]),
];

/// How it is told whether a service takes a secret.
pub(super) struct Proof {
    /// The adapter asked.
    adapter: String,
    /// The service that has to run for it to be told.
    running: String,
    capability: (&'static str, u32),
    read: Read,
    /// Whether the adapter keeps a session it signed in for, and so starts again first.
    afresh: bool,
    /// Whether the service asked is not the one the secret is of but one that reaches it
    /// with the secret, so that any refusal of its is one.
    shared: bool,
}

/// How it can be told whether the service `secret` is of takes it: by the adapter handed
/// it, or by the adapter of another service of the plugin that reads it from its
/// environment. Nothing where neither is there.
pub(super) fn proof(installed: &Installed, secret: &Secret) -> Option<Proof> {
    let handed = installed.services.iter().find_map(|adapter| {
        let field = |field: &str| adapter.upstream.get(field) == Some(&secret.id);
        read(adapter, |fields| fields.iter().any(|one| field(one))).map(|(capability, read)| {
            Proof {
                adapter: adapter.service.clone(),
                running: secret.of.clone(),
                capability,
                read,
                afresh: ACCOUNT.iter().any(|one| field(one)),
                shared: false,
            }
        })
    });
    handed
        .or_else(|| {
            let sharing = installed.services.iter().filter(|placed| {
                placed.service != secret.of
                    && placed.fields.env.values().any(
                        |value| matches!(value, Value::Secret(read) if read.secret == secret.id),
                    )
            });
            sharing
                .flat_map(|sharing| {
                    installed
                        .services
                        .iter()
                        .filter(move |one| one.fronts.as_deref() == Some(sharing.service.as_str()))
                        .map(move |adapter| (sharing, adapter))
                })
                .find_map(|(sharing, adapter)| {
                    read(adapter, |_| true).map(|(capability, read)| Proof {
                        adapter: adapter.service.clone(),
                        running: sharing.service.clone(),
                        capability,
                        read,
                        afresh: true,
                        shared: true,
                    })
                })
        })
        .or_else(|| {
            crate::notify::bundled::signs_in_with(&installed.plugin, &secret.id).then(|| Proof {
                adapter: secret.of.clone(),
                running: secret.of.clone(),
                capability: ("", 0),
                read: Read::Ntfy,
                afresh: false,
                shared: false,
            })
        })
}

/// The first read `adapter` answers whose fields `presents` takes.
fn read(
    adapter: &Placed,
    presents: impl Fn(&[&str]) -> bool,
) -> Option<((&'static str, u32), Read)> {
    READS
        .iter()
        .find(|(capability, major, _, fields)| {
            adapter.answers(capability, *major) && presents(fields)
        })
        .map(|(capability, major, read, _)| ((*capability, *major), *read))
}

/// A replacement that was made, as what follows is told of it.
pub(super) struct Made<'a> {
    /// What the credential is reported as.
    pub(super) name: &'a str,
    pub(super) installed: &'a Installed,
    pub(super) secret: &'a Secret,
    /// The stamp it is on record under.
    pub(super) at: Instant,
}

impl Made<'_> {
    fn setting(&self) -> String {
        crate::settings::named(&self.installed.plugin, &self.secret.id)
    }

    /// The command that puts the value before it back.
    fn undoing(&self) -> String {
        format!("{} undo {}", crate::PRODUCT, self.at)
    }
}

/// What a service came to when it was asked.
enum Answer {
    /// It takes it, with what an egress guard did to take it up.
    Taken(Option<Propagation>),
    Refused(Reason),
    Unanswered(String),
    /// It says it does not answer what would tell.
    Unasked,
}

/// What the replacement `made` came to, once everything that reads it was started on it:
/// `fallen` did not come up again, `consumers` is how far it reached each, and `observed` is
/// what a landed one is reported with. The copies other services hold are given only a value
/// the service took, or cannot be asked about.
pub(super) async fn concluded(
    ctx: &Ctx,
    made: &Made<'_>,
    proof: Option<Proof>,
    (fallen, mut consumers, observed): (Vec<(String, Reason)>, Vec<Propagation>, &str),
    amid: &Amid<'_>,
) -> Rotation {
    let fallen: Vec<(String, Reason)> = fallen
        .into_iter()
        .filter(|(service, _)| !fronts(made.installed, service))
        .collect();
    let answer = if fallen.is_empty() {
        match &proof {
            Some(proof) => asked(ctx, made, proof, amid).await,
            None => Answer::Unasked,
        }
    } else {
        Answer::Refused(Reason::all(fallen.into_iter().map(crate::settings::fallen)))
    };
    let service = &made.secret.of;
    match answer {
        Answer::Taken(guard) => {
            unmarked(ctx, &made.setting());
            consumers.extend(guard);
            consumers.extend(copies::copies(ctx, service, amid).await);
            Rotation::landed(made.name, observed, consumers)
        }
        Answer::Unasked => {
            unmarked(ctx, &made.setting());
            consumers.extend(copies::copies(ctx, service, amid).await);
            let detail = format!(
                "the new value is in force and what reads it was started on it. lemonfiber \
                 cannot ask {service} whether it took it. The old value is kept: {} puts it \
                 back.",
                made.undoing()
            );
            Rotation::unchecked(made.name, &detail, consumers)
        }
        Answer::Unanswered(why) => Rotation::unreached(made.name, &unknown(made, &why), consumers),
        Answer::Refused(why) => {
            let detail = returned(ctx, made, proof.as_ref(), why, amid).await;
            Rotation::stopped(made.name, detail)
        }
    }
}

/// Whether `service` is an adapter of `installed`'s, which says nothing of whether the service
/// behind it came up: it is asked.
fn fronts(installed: &Installed, service: &str) -> bool {
    installed
        .services
        .iter()
        .any(|placed| placed.service == service && placed.fronts.is_some())
}

/// What is said where it is not known whether the service takes the value in force.
fn unknown(made: &Made<'_>, why: &str) -> String {
    let service = &made.secret.of;
    format!(
        "the new value is in force, and it is not known whether {service} takes it: {why}. The \
         old value is kept. {product} seed asks {service} again; {} puts the old value back.",
        made.undoing(),
        product = crate::PRODUCT,
    )
}

/// The replacement `made` put back since its service did not take it for `why`, and what the
/// service says to the value before it.
async fn returned(
    ctx: &Ctx,
    made: &Made<'_>,
    proof: Option<&Proof>,
    why: Reason,
    amid: &Amid<'_>,
) -> Settled {
    let service = &made.secret.of;
    let refused = why.led_by(&format!("{service} did not take the new value: "));
    if let Some(stuck) = put_back(ctx, made).await {
        return Settled::ReplacedUnproven {
            detail: format!(
                "{}. The old value could not be put back: {stuck}. {} tries again.",
                refused.why(),
                made.undoing()
            ),
        };
    }
    if let Some(secrets) = crate::settings::secrets_at(ctx) {
        let _ = crate::settings::untaken(&secrets, &made.setting(), ctx.seconds());
    }
    let after = match proof {
        Some(proof) => match asked(ctx, made, proof, amid).await {
            Answer::Taken(_) => {
                format!(". The old value is back and {service} takes it. Nothing was replaced.")
            }
            Answer::Refused(_) => format!(
                ". The old value is back, and {service} does not take that one either. Nothing \
                 was replaced."
            ),
            Answer::Unanswered(why) => format!(
                ". The old value is back, and {service} has not said whether it takes it: \
                 {why}. Nothing was replaced."
            ),
            Answer::Unasked => ". The old value is back. Nothing was replaced.".to_owned(),
        },
        None => ". The old value is back. Nothing was replaced.".to_owned(),
    };
    Settled::Refused {
        detail: refused.followed_by(&after),
    }
}

/// Whether the run `made` is on record under holds nothing but it: the moments a run is
/// known by are whole seconds, and undoing one undoes everything of the plugin's in it.
fn alone(ctx: &Ctx, made: &Made<'_>) -> bool {
    let operation = crate::plugin::owner(&made.installed.plugin);
    let setting = made.setting();
    let journal = crate::app::targets::layout(ctx)
        .and_then(|paths| crate::app::recover::journal_at(&paths.journal()).ok());
    journal.is_some_and(|journal| {
        let others: Vec<&Kind> = journal
            .changes()
            .iter()
            .filter(|change| change.at == made.at && change.operation == operation)
            .map(|change| &change.kind)
            .filter(
                |kind| !matches!(kind, Kind::Seeded { secret, .. } if *secret == made.secret.id),
            )
            .collect();
        matches!(others.as_slice(), [Kind::Secret { name, .. }] if *name == setting)
    })
}

/// The run `made` is on record under undone; why not, where it could not be, in whole.
fn put_back<'a>(ctx: &'a Ctx, made: &'a Made<'_>) -> BoxFuture<'a, Option<String>> {
    Box::pin(async move {
        if !alone(ctx, made) {
            return Some(format!(
                "something else of {} was changed in the same second, and would be put back \
                 with it",
                made.installed.plugin
            ));
        }
        let at = made.at;
        let agreed = crate::app::putting_back::Agreed::Unasked;
        match crate::app::putting_back::undo(ctx, Some(at), &agreed).await {
            Ok(reversal) if reversal.left.is_empty() => None,
            Ok(reversal) => Some(
                reversal
                    .left
                    .iter()
                    .map(|left| format!("{}: {}", left.target, left.because))
                    .collect::<Vec<_>>()
                    .join("; "),
            ),
            Err(problem) => Some(format!("{}. {}", problem.summary, problem.meaning)),
        }
    })
}

/// Take the mark off what is held under `setting`. Best effort: where it cannot be, the next
/// seed asks the service once more.
fn unmarked(ctx: &Ctx, setting: &str) {
    if let Some(secrets) = crate::settings::secrets_at(ctx) {
        let _ = crate::settings::proven(&secrets, setting);
    }
}

/// Ask over `proof` whether the service takes what `made` put in force, waiting for one that
/// is still starting.
async fn asked(ctx: &Ctx, made: &Made<'_>, proof: &Proof, amid: &Amid<'_>) -> Answer {
    let needed = [proof.running.clone(), proof.adapter.clone()];
    let running = match crate::settings::running(ctx, &needed).await {
        Ok(running) => running,
        Err(why) => return Answer::Unanswered(why),
    };
    if !running.contains(&proof.adapter) {
        return Answer::Unanswered(format!("{} is not running", proof.adapter));
    }
    if proof.afresh {
        let adapter = [proof.adapter.clone()];
        if let Some(why) = crate::settings::restarted_where_running(ctx, &adapter).await {
            return Answer::Unanswered(why.why());
        }
    }
    let mut answer = once(ctx, made, proof, amid).await;
    if !running.contains(&proof.running) {
        return match answer {
            Answer::Unanswered(_) => {
                Answer::Unanswered(format!("{} is not running", proof.running))
            }
            answer => answer,
        };
    }
    for _ in 1..ATTEMPTS {
        if !matches!(answer, Answer::Unanswered(_)) {
            break;
        }
        tokio::time::sleep(BETWEEN).await;
        answer = once(ctx, made, proof, amid).await;
    }
    answer
}

/// Ask once over `proof`.
async fn once(ctx: &Ctx, made: &Made<'_>, proof: &Proof, amid: &Amid<'_>) -> Answer {
    let unanswering = || Answer::Unanswered(format!("{} does not answer", proof.adapter));
    let Some(filler) = amid.fillers.service(&proof.adapter) else {
        return unanswering();
    };
    if matches!(proof.read, Read::Ntfy) {
        return match crate::notify::bundled::signed_in(ctx, filler).await {
            Some(true) => Answer::Taken(None),
            Some(false) => {
                Answer::Refused(format!("{} does not sign lemonfiber in", proof.running).into())
            }
            None => unanswering(),
        };
    }
    let (capability, major) = proof.capability;
    let Spoken::Over(adapter) = spoken(ctx, filler, capability, major).await else {
        return unanswering();
    };
    if matches!(proof.read, Read::Guard) {
        return match copies::secured(ctx, made.installed, amid).await {
            Some(Propagation {
                reach: crate::credential::Reach::Failed { detail },
                ..
            }) => Answer::Refused(detail),
            held => Answer::Taken(held),
        };
    }
    judged(presented(adapter, proof.read).await, proof)
}

/// What `adapter` answers to `read`: whether the credential it presents is in force.
async fn presented(adapter: Contracted, read: Read) -> Result<Option<Owner>, Failure> {
    let unowned = |()| None;
    match read {
        Read::Owner => claim::Adapter(adapter).owner().await.map(Some),
        Read::Identity => curate::Adapter(adapter).identity().await.map(|_| None),
        Read::Usenet => usenet::Adapter(adapter).transfers().await.map(|_| None),
        Read::Torrent => torrent::Adapter(adapter).transfers().await.map(|_| None),
        Read::Applications => search::Adapter(adapter).applications().await.map(|_| None),
        Read::Providers => fetch::Adapter(adapter).providers().await.map(|_| None),
        Read::Filters => announce::Adapter(adapter).filters().await.map(|_| None),
        Read::Account => intake::Adapter(adapter).answers().await.map(unowned),
        Read::Guard | Read::Ntfy => Ok(None),
    }
}

/// What an adapter's `answer` says of the credential it presented over `proof`.
fn judged(answer: Result<Option<Owner>, Failure>, proof: &Proof) -> Answer {
    let said = |failure: &Failure| crate::config::store::withheld_text(&failure.to_string());
    match answer {
        Ok(None | Some(Owner::Ours)) => Answer::Taken(None),
        Ok(Some(Owner::Settling)) => {
            Answer::Unanswered(format!("{} is still settling", proof.running))
        }
        Ok(Some(Owner::Open | Owner::Theirs)) => {
            Answer::Refused(format!("{} does not sign its administrator in", proof.running).into())
        }
        Err(failure @ Failure::Unauthorised { .. }) => Answer::Refused(said(&failure).into()),
        Err(failure @ Failure::Refused { .. }) if proof.shared => {
            Answer::Refused(said(&failure).into())
        }
        Err(Failure::Unsupported { .. } | Failure::Disallowed { .. }) => Answer::Unasked,
        Err(failure) => Answer::Unanswered(said(&failure)),
    }
}

/// `how`, what a rehearsal says of replacing what is held under `setting`, led by that its
/// service did not take a replacement before, where one was put back.
pub(super) fn warned(ctx: &Ctx, setting: &str, how: String) -> String {
    if crate::settings::Stores::of(ctx)
        .secrets
        .was_untaken(setting)
    {
        format!(
            "its service did not take a replacement of this one before, so that one was put \
             back: it may read it only when it is first set up. {how}"
        )
    } else {
        how
    }
}

/// Every replacement of a secret of `installed`'s that did not get to its end, taken there:
/// one not written everywhere is, its service is asked whether it takes it, one it takes is
/// given to the copies, and one it refuses is put back. Nothing on a rehearsal.
pub(crate) async fn settled(ctx: &Ctx, installed: &[Installed], amid: &Amid<'_>) -> Vec<Wiring> {
    if ctx.dry_run {
        return Vec::new();
    }
    let mut wirings = Vec::new();
    for setting in crate::settings::Stores::of(ctx).secrets.unsettled() {
        let Some((owner, secret)) = installed.iter().find_map(|owner| {
            owner
                .declared
                .secrets
                .iter()
                .find(|one| crate::settings::named(&owner.plugin, &one.id) == setting)
                .map(|one| (owner, one))
        }) else {
            continue;
        };
        let Some(at) = replaced_at(ctx, &setting) else {
            continue;
        };
        let name = format!("{} {}", owner.plugin, secret.id);
        let secrets = crate::settings::Stores::of(ctx).secrets;
        let value = secrets
            .value(&setting)
            .filter(|_| secrets.is_unwritten(&setting));
        let rotation = if let Some(value) = value {
            super::carried(ctx, &name, (owner, secret), (value, Some(at)), amid).await
        } else {
            let made = Made {
                name: &name,
                installed: owner,
                secret,
                at,
            };
            let nothing = (Vec::new(), Vec::new(), "");
            concluded(ctx, &made, proof(owner, secret), nothing, amid).await
        };
        wirings.push(Wiring::settled(
            format!("{name}, replaced earlier"),
            match rotation.settled {
                Settled::Replaced { .. } | Settled::Unchecked { .. } => State::Wired,
                Settled::ReplacedUnproven { detail } => State::Skipped { reason: detail },
                other => State::Failed {
                    detail: other.detail().unwrap_or_default(),
                },
            },
        ));
    }
    wirings
}

/// The stamp what is held under `setting` was last replaced under.
fn replaced_at(ctx: &Ctx, setting: &str) -> Option<Instant> {
    let journal =
        crate::app::recover::journal_at(&crate::app::targets::layout(ctx)?.journal()).ok()?;
    journal
        .changes()
        .iter()
        .rev()
        .find(|change| matches!(&change.kind, Kind::Secret { name, .. } if name == setting))
        .map(|change| change.at)
}
