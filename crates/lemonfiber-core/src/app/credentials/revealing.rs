//! Printing one stored credential, because it is the operator's and they asked.
//!
//! Refusing outright would be this product deciding it knows better than the person
//! whose secrets these are, which it does not: an operator moving a service to
//! another machine, or signing in to the torrent client's web UI by hand, has an ordinary
//! reason to need a value lemonfiber minted on their behalf and never showed them.
//!
//! What is owed instead is that it never happens by accident. Asking prints the
//! warning and not the value; asking again, having read it, prints the value. So a
//! credential can only reach a terminal through a request that says what it is
//! for — never as a side effect of listing what is held, and never from a surface
//! that merely renders whatever it is given.

use crate::app::targets::recorded_secret;
use crate::app::Ctx;
use crate::credential::{Held, Revealed, State, REVEALED, SHOULDER};
use crate::wiring::Fillers;

/// One credential, printed or explained.
///
/// Unconfirmed, the warning is the whole answer. Confirmed, the value comes with the
/// warning still attached, because the thing worth saying is as true afterwards as it
/// was before — the value is in the scrollback either way once it has been printed.
pub(crate) async fn reveal(ctx: &Ctx, held: &Held, confirmed: bool, fillers: &Fillers) -> Revealed {
    if !confirmed {
        return Revealed {
            name: held.name.clone(),
            value: None,
            warning: SHOULDER.to_owned(),
        };
    }
    if super::tokening::is_token(held) {
        return Revealed {
            name: held.name.clone(),
            value: None,
            warning: super::tokening::UNPRINTED.to_owned(),
        };
    }
    if super::requesting::is_request_key(held) {
        return Revealed {
            name: held.name.clone(),
            value: None,
            warning: super::requesting::UNPRINTED.to_owned(),
        };
    }
    if let Some(plugin) = held.plugins() {
        let value = crate::settings::Stores::of(ctx)
            .secrets
            .value(&held.setting)
            .map(str::to_owned);
        return match value {
            Some(value) => Revealed {
                name: held.name.clone(),
                value: Some(value),
                warning: REVEALED.to_owned(),
            },
            None => Revealed {
                name: held.name.clone(),
                value: None,
                warning: held.unheld(plugin),
            },
        };
    }
    let recorded = if held.setting == super::declining::SETTING {
        super::declining::value(ctx, fillers).await
    } else if held.setting == super::gating::SETTING {
        super::gating::value(ctx, fillers).await
    } else {
        recorded_secret(ctx, &held.setting)
    };
    match recorded {
        Some(value) => Revealed {
            name: held.name.clone(),
            value: Some(value),
            warning: REVEALED.to_owned(),
        },
        None => Revealed {
            name: held.name.clone(),
            value: None,
            warning: unshown(held),
        },
    }
}

/// Why the value of `held` is not shown: a key the media server lists is read back from it, so
/// one in use is not shown while that server does not answer.
fn unshown(held: &Held) -> String {
    let listed = [super::declining::SETTING, super::gating::SETTING];
    if held.state == State::Active && listed.contains(&held.setting.as_str()) {
        return format!(
            "{} is in use, and is read back from the media server, which did not answer with it. \
             A server just started takes a moment: ask again once it answers.",
            held.name
        );
    }
    format!(
        "There is nothing recorded under {} for lemonfiber to show. Where a service minted its \
         own key, lemonfiber holds a copy only once the stack has been seeded; the service's own \
         settings hold it either way.",
        held.setting
    )
}

/// What is said where nothing this stack holds answers to the name that was given.
///
/// A reveal rather than a rotation, because that is what was asked for. Reported as a
/// rotation it would put a replacement nobody asked for into the answer, render as one
/// on the terminal, and earn the exit code a failed replacement earns.
pub(crate) fn nothing_by_that_name(credential: &str, known: &[String]) -> Revealed {
    Revealed {
        name: credential.to_owned(),
        value: None,
        warning: format!(
            "Nothing here is called {credential}. What is: {}.",
            known.join(", ")
        ),
    }
}

#[cfg(test)]
mod tests;
