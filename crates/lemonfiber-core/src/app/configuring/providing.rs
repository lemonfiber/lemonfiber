//! The Usenet login the operator gave, as each Usenet client is handed it.
//!
//! The client is the consumer that downloads through the login, so it is set there over
//! `download.usenet`'s `set_provider`, at the account the client holds at the provider's
//! host, and read back with `accounts` before anything is said to have taken it. The
//! seed sets it where it finds it changed; `config set` of one of its halves sets it at
//! once and reports each client as it stands. An account a client adds opens the
//! connections `LEMONFIBER_USENET_CONNECTIONS` holds; one it holds keeps its own. The
//! password goes to the client and nowhere else: none of what this answers carries it,
//! and neither does the username.

use lemonfiber_contract::capabilities::download::usenet;

use crate::app::targets::{spoken, Spoken};
use crate::app::Ctx;
use crate::config::store;
use crate::credential::Propagation;
use crate::ports::service::{Failure, ProviderAt, ProviderLogin, UsenetAccounts};
use crate::wiring::{crosses, Filler, Fillers, Holder};

#[cfg(test)]
mod tests;

/// What the tag a login is kept as is signed for, so it says nothing about any other
/// signature or fingerprint made under the same key.
const PURPOSE: &str = "usenet-provider-login";

/// The Usenet login the settings hold, where the stack downloads over Usenet and every
/// half of it is recorded.
pub(crate) fn login(ctx: &Ctx) -> Option<ProviderLogin> {
    let file = store::read(ctx.settings.env_file.as_deref()?).ok()?;
    crate::config::provider_login_from_env(&crate::settings::legacy::overlaid(ctx, file))
}

/// One Usenet client the wiring uses: the id it is asked under, the name the operator
/// knows it by, and how it can be handed the login.
pub(crate) struct UsenetClient {
    /// The id it is asked under: its adapter's, where one fronts it.
    pub(crate) id: String,
    /// The name the operator knows it by: the service its adapter fronts, where one does.
    pub(crate) name: String,
    /// How it is reached.
    pub(crate) reached: Reached,
}

/// How a Usenet client is reached for the login.
pub(crate) enum Reached {
    /// Over `download.usenet`.
    Over(usenet::Adapter),
    /// Not at all: it speaks the contract and cannot be asked over it now.
    Unanswered,
    /// Never: it is a third-party plugin's, named here, and the operator's login crosses
    /// only to the stack's own services and first-party plugins'.
    Withheld(String),
}

/// Every Usenet client among `fillers` the wiring uses, whether or not it can be asked.
pub(crate) async fn clients(ctx: &Ctx, fillers: &Fillers) -> Vec<UsenetClient> {
    let mut clients = Vec::new();
    for filler in fillers.services().filter(|one| {
        !fillers.passed_over(one) && one.contracted(usenet::CAPABILITY, usenet::MAJOR)
    }) {
        let fronted = fillers.fronted_by(filler).unwrap_or(filler);
        let reached = match stranger(filler, fronted) {
            Some(plugin) => Reached::Withheld(plugin),
            None => match spoken(ctx, filler, usenet::CAPABILITY, usenet::MAJOR).await {
                Spoken::Over(adapter) => Reached::Over(usenet::Adapter(adapter)),
                Spoken::Unanswered | Spoken::Not => Reached::Unanswered,
            },
        };
        clients.push(UsenetClient {
            id: filler.id.clone(),
            name: fronted.name.clone(),
            reached,
        });
    }
    clients
}

/// The plugin of whichever of a client's adapter and the service it fronts the operator's
/// login may not cross to, by the one gate every credential crosses.
fn stranger(adapter: &Filler, fronted: &Filler) -> Option<String> {
    [adapter, fronted]
        .into_iter()
        .find(|one| !crosses(Holder::Stack, one.holder()))
        .map(|one| one.brought_by().unwrap_or(&one.id).to_owned())
}

/// Why the client `name` is not handed the login, its plugin `plugin` being a stranger's.
pub(crate) fn withheld(name: &str, plugin: &str) -> String {
    format!(
        "{name} is the {plugin} plugin's, a third-party plugin, and the Usenet login is handed \
         only to the stack's own services and to first-party plugins'"
    )
}

/// What handing a client the login came to.
#[derive(Debug)]
pub(crate) enum Set {
    /// It holds the login, read back as this.
    Held(ProviderAt),
    /// Its adapter cannot be handed one, in its own words.
    Unsupported(String),
    /// It could not be handed it, or read back.
    Failed(Failure),
    /// It took it and reads back no account at the login's host, or one other than it.
    Unheld(Option<ProviderAt>),
}

/// Hand `client` the login, with the connections an account it adds opens, and read back
/// what it holds at its host.
pub(crate) async fn set(
    client: &dyn UsenetAccounts,
    login: &ProviderLogin,
    connections: u32,
) -> Set {
    match client
        .set_provider(login, connections)
        .await
        .map_err(|failure| scrubbed(failure, login))
    {
        Err(Failure::Unsupported { detail, .. }) => return Set::Unsupported(detail),
        Err(failure) => return Set::Failed(failure),
        Ok(()) => {}
    }
    match client.accounts().await {
        Err(failure) => Set::Failed(scrubbed(failure, login)),
        Ok(accounts) => match held_at(&accounts, &login.host) {
            Some(at) if same(&at, login) => Set::Held(at),
            other => Set::Unheld(other),
        },
    }
}

/// `failure` as a report may carry it: the adapter is not trusted to leave the login out
/// of its own words, so both of its halves that identify the account are taken out of
/// them, and what is left is withheld as prose is.
fn scrubbed(failure: Failure, login: &ProviderLogin) -> Failure {
    let said = |detail: String| {
        let mut detail = detail;
        for half in [&login.password, &login.username] {
            detail = detail.replace(half.as_str(), crate::error::withheld::REDACTED);
        }
        crate::config::store::withheld_text(&detail)
    };
    match failure {
        Failure::Refused { service, detail } => Failure::Refused {
            service,
            detail: said(detail),
        },
        Failure::Disallowed { service, detail } => Failure::Disallowed {
            service,
            detail: said(detail),
        },
        Failure::Unsupported { service, detail } => Failure::Unsupported {
            service,
            detail: said(detail),
        },
        unworded => unworded,
    }
}

/// Where and as whom the client reaches the account it holds at `host`, where it holds
/// one and says.
pub(crate) fn held_at(
    accounts: &[crate::ports::service::UsenetAccount],
    host: &str,
) -> Option<ProviderAt> {
    accounts
        .iter()
        .filter_map(|account| account.at.as_ref())
        .find(|at| at.is_at(host))
        .cloned()
}

/// Whether `at` is where and as whom `login` reaches its provider.
pub(crate) fn same(at: &ProviderAt, login: &ProviderLogin) -> bool {
    at.is_at(&login.host)
        && at.port == login.port
        && at.tls == login.tls
        && at.username == login.username
}

/// An account as a report may say it: its host, its port and whether TLS carries it,
/// never as whom.
pub(crate) fn described(at: &ProviderAt) -> String {
    let over = if at.tls { "over TLS" } else { "without TLS" };
    format!("{}:{} {over}", at.host, at.port)
}

/// The tag the whole of `login` is kept as: signed under the secret store's own key, made
/// where the store holds none yet and `minting`, or nothing where there is no store.
pub(crate) fn tag(ctx: &Ctx, login: &ProviderLogin, minting: bool) -> Option<String> {
    let message = format!(
        "{}\n{}\n{}\n{}\n{}",
        login.host.to_ascii_lowercase(),
        login.port,
        login.tls,
        login.username,
        login.password
    );
    if minting {
        crate::settings::secrets_at(ctx)
            .and_then(|at| crate::settings::keyed_at(&at, ctx.seams.random.as_ref()).ok())
            .and_then(|secrets| secrets.signed(PURPOSE, &message))
    } else {
        crate::settings::Stores::of(ctx)
            .secrets
            .signed(PURPOSE, &message)
    }
}

/// Whether two tags are the same, compared in time that does not depend on where they
/// first differ.
pub(crate) fn matches(kept: &str, now: &str) -> bool {
    kept.len() == now.len()
        && kept
            .bytes()
            .zip(now.bytes())
            .fold(0_u8, |differs, (one, other)| differs | (one ^ other))
            == 0
}

/// What a client's plugin owes before it can be handed the login.
pub(crate) fn unsupported(name: &str, detail: &str) -> String {
    format!(
        "{name} cannot be handed the Usenet login ({detail}); update its plugin, then run \
         lemonfiber seed"
    )
}

/// What a client not handed the login is said to be, in the words a report carries.
pub(crate) fn unset(name: &str, set: &Set) -> Option<String> {
    match set {
        Set::Held(_) => None,
        Set::Unsupported(detail) => Some(unsupported(name, detail)),
        Set::Failed(failure) => Some(format!(
            "{name} could not be handed the Usenet login: {failure}"
        )),
        Set::Unheld(Some(at)) => Some(format!(
            "{name} took the Usenet login and holds {} at its host",
            described(at)
        )),
        Set::Unheld(None) => Some(format!(
            "{name} took the Usenet login and reads back no account at its host"
        )),
    }
}

/// The login handed to every Usenet client the wiring uses, each reported as it stands:
/// nothing where the settings hold no login, so a change that leaves none reaches no
/// client.
pub(crate) async fn propagated(ctx: &Ctx, fillers: &Fillers) -> Vec<Propagation> {
    let Some(login) = login(ctx) else {
        return Vec::new();
    };
    let (mut baseline, lost) = crate::seed::run::load_baseline(ctx).starting();
    let tag = tag(ctx, &login, true);
    let connections = crate::settings::usenet_connections(ctx);
    let mut reached = Vec::new();
    for one in clients(ctx, fillers).await {
        let consumer = format!("{}, the Usenet client", one.name);
        let client = match &one.reached {
            Reached::Over(client) => client,
            Reached::Unanswered => {
                reached.push(Propagation::failed(
                    &consumer,
                    &format!(
                        "{} could not be asked over {}; run lemonfiber seed once it answers",
                        one.name,
                        usenet::CAPABILITY
                    ),
                ));
                continue;
            }
            Reached::Withheld(plugin) => {
                reached.push(Propagation::failed(&consumer, &withheld(&one.name, plugin)));
                continue;
            }
        };
        let set = set(client, &login, connections).await;
        if let Set::Held(at) = &set {
            crate::seed::run::provider::remember(ctx, &mut baseline, &one.id, at, tag.as_deref());
        }
        reached.push(unset(&one.name, &set).map_or_else(
            || Propagation::updated(&consumer),
            |detail| Propagation::failed(&consumer, &detail),
        ));
    }
    if !lost {
        crate::seed::run::save_baseline(ctx, &baseline);
    }
    reached
}
