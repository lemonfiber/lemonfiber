//! Services let reach lemonfiber from behind their fence, on a terminal: which may, which wait,
//! and what letting them or stopping them came to.

use lemonfiber_core::app::restore::{Became, CoreKeySettled};
use lemonfiber_core::credential::{
    CoreKey, CoreReached, Given, GrantState, Granted, Opens, Renewed, Revoked,
};
use lemonfiber_core::plugin::Whose;
use lemonfiber_words::text::plain;

use super::super::Lines;
use super::approved;

/// The capability of a service that draws lemonfiber's numbers.
const RENDERING: &str = "metrics.render";

/// Whether `grant` lets a service reach lemonfiber, rather than carrying a credential.
pub(super) fn is(grant: &Granted) -> bool {
    grant.owner == Whose::Core
}

/// The service `grant` is for, its plugin, and what it reaches lemonfiber for.
pub(super) fn whom(grant: &Granted) -> String {
    format!(
        "{} of the plugin {}, to {}",
        plain(grant.asks.as_deref().unwrap_or(&grant.plugin)),
        plain(&grant.plugin),
        grant.purpose()
    )
}

/// What a fence keeps a service off, and the one thing letting it through opens.
pub(crate) const OPENS: &str = "Its fence keeps it off the internet, your network and this \
                                machine. This opens one thing in it: the port lemonfiber answers \
                                the stack on. Everything else stays closed.";

/// Every service of `grants` that reaches lemonfiber from behind its fence, or waits to.
pub(super) fn listed(grants: &[Granted]) -> Lines {
    let mut lines = Lines::default();
    let mut reaching = grants.iter().filter(|grant| is(grant)).peekable();
    if reaching.peek().is_none() {
        return lines;
    }
    lines.spaced("Reaching lemonfiber from behind a fence, which only you let a service do:");
    for grant in reaching {
        lines.put(match grant.state {
            GrantState::Granted => format!(
                "  {}, approved {}; {} stops it",
                whom(grant),
                approved(grant.at),
                plain(&grant.ended_by())
            ),
            GrantState::Waiting => format!(
                "  {}, not let through; {} lets it",
                whom(grant),
                plain(&grant.given_by())
            ),
        });
    }
    lines
}

/// What letting a plugin reach lemonfiber came to, or would come to, and how the reading is
/// answered.
pub(super) fn giving(given: &Given, rehearsed: bool) -> Lines {
    let mut lines = Lines::default();
    let plugin = plain(&given.grant.plugin);
    let services = given.restarts.join(", ");
    if !given.given {
        lines.spaced(format!(
            "This lets {services} of {plugin} reach lemonfiber, to {}. {OPENS}",
            given.grant.purpose()
        ));
        lines.put(format!(
            "  It starts {services} again, each with its fence. Nothing is let through yet."
        ));
        lines.extend(answered(&given.agreement, rehearsed));
        return lines;
    }
    lines.spaced(format!(
        "{services} of {plugin} may reach lemonfiber, and nothing else of this machine."
    ));
    if let Some(why) = &given.unrestarted {
        lines.put(format!(
            "  They were not all started again, so the fence of one may still be closed: {}; \
             lemonfiber up finishes it.",
            plain(why)
        ));
    }
    if let Some(core) = &given.core {
        lines.extend(connected(core, "  "));
    }
    lines
}

/// Every key of `keys`: whose it is, what it opens, and what stops it; and why some may be
/// missing, where `unread` says.
pub(super) fn keyed(keys: &[CoreKey], unread: Option<&str>) -> Lines {
    let mut lines = Lines::default();
    if !keys.is_empty() {
        lines.spaced("Keys lemonfiber made for a service, which open one thing each:");
    }
    for key in keys {
        let left = match (&key.plugin, key.renewed) {
            (None, _) => ", though nothing installed here brings it",
            (Some(_), Renewed::Nothing) => ", and you declared it unmanaged, so it gets no other",
            (Some(_), Renewed::Seed | Renewed::LettingThrough) => "",
        };
        lines.put(format!(
            "  {}, to {}{left}; {} drops it",
            whose(key),
            key.purpose(),
            plain(&key.revoke)
        ));
    }
    if let Some(why) = unread {
        lines.spaced(format!(
            "Some keys lemonfiber made for a service could not be read, so they are not listed \
             and open nothing until they can be: {}",
            plain(why)
        ));
    }
    lines
}

/// The service `key` was made for, and its plugin where one brings it.
fn whose(key: &CoreKey) -> String {
    let service = plain(&key.service);
    match &key.plugin {
        Some(plugin) => format!("{service} of the plugin {}", plain(plugin)),
        None => service,
    }
}

/// What stopping a plugin reaching lemonfiber came to, or would come to, and how the reading is
/// answered.
pub(super) fn revoking(revoked: &Revoked, rehearsed: bool) -> Lines {
    let mut lines = Lines::default();
    let fenced = revoked.restarts.join(", ");
    if !revoked.ended {
        if let Some(grant) = &revoked.grant {
            let plugin = plain(&grant.plugin);
            lines.spaced(format!(
                "This stops {fenced} of {plugin} reaching lemonfiber: each starts again behind a \
                 closed fence. {plugin} stays installed, and lemonfiber can no longer {} through \
                 it.",
                stops(grant.serves == RENDERING)
            ));
        }
        for key in &revoked.keys {
            lines.spaced(format!(
                "This drops the key lemonfiber made for {}: it opens nothing from then on, so \
                 lemonfiber can no longer {} through it until it has a new one.",
                whose(key),
                stops(key.opens == Opens::Metrics)
            ));
        }
        lines.extend(answered(&revoked.agreement, rehearsed));
        return lines;
    }
    if let Some(grant) = &revoked.grant {
        lines.spaced(format!(
            "{fenced} of {} may no longer reach lemonfiber.",
            plain(&grant.plugin)
        ));
        match &revoked.unrestarted {
            Some(why) => lines.put(format!(
                "  They were not all started again, so the fence of one may still be open: {}; \
                 lemonfiber up closes it.",
                plain(why)
            )),
            None => lines.put("  Each fence is closed again."),
        }
    }
    for key in &revoked.keys {
        lines.extend(dropped(key));
    }
    lines
}

/// What `key` being dropped leaves: what no longer works, until when, and how to keep it so.
fn dropped(key: &CoreKey) -> Lines {
    let mut lines = Lines::default();
    lines.spaced(format!(
        "The old key of {} opens nothing any more.",
        plain(&key.service)
    ));
    lines.extend(until(key));
    lines
}

/// What a restore did to a key lemonfiber made a service, and what the service needs now.
pub(crate) fn settled(settled: &CoreKeySettled) -> Lines {
    let key = &settled.key;
    let service = plain(&key.service);
    let mut lines = Lines::default();
    match settled.became {
        Became::Dropped => return dropped(key),
        Became::Replaced => lines.spaced(format!(
            "{service} came back without the key lemonfiber answers to, which was made after the \
             backup, so what it holds opens nothing."
        )),
        Became::Untold => lines.spaced(format!(
            "The key {service} came back with may have been replaced since the backup, and then \
             opens nothing{}.",
            settled
                .why
                .as_deref()
                .map(|why| format!(": {}", plain(why)))
                .unwrap_or_default()
        )),
    }
    lines.extend(until(key));
    lines
}

/// What the service of `key` cannot do until it has a new one, and what gives it one.
fn until(key: &CoreKey) -> Lines {
    let mut lines = Lines::default();
    let Some(plugin) = &key.plugin else {
        lines.put("  Nothing installed here brings it, so it gets no new one.");
        return lines;
    };
    lines.put(format!(
        "  Until it has a new one, lemonfiber can no longer {} through it.",
        stops(key.opens == Opens::Metrics)
    ));
    match key.renewed {
        Renewed::Nothing => {
            lines.put("  You declared it unmanaged, so lemonfiber makes it no new one.");
        }
        Renewed::LettingThrough => lines.put(format!(
            "  It gets a new one once you let it through again: {}.",
            plain(&lemonfiber_core::plugin::grant_command(
                plugin,
                lemonfiber_core::plugin::CORE
            ))
        )),
        Renewed::Seed => {
            lines.put("  lemonfiber seed gives it a new one.");
            lines.put(format!(
                "  To keep it without one, declare it unmanaged first: {}.",
                plain(&key.unmanaging())
            ));
        }
    }
    lines
}

/// What lemonfiber can no longer do through a service that drew its numbers, where `drew`, or
/// told it what happened.
fn stops(drew: bool) -> &'static str {
    if drew {
        "draw its numbers"
    } else {
        "be told what happened"
    }
}

/// How a reading that changed nothing is answered by the name `agreement`.
fn answered(agreement: &str, rehearsed: bool) -> Lines {
    let mut lines = Lines::default();
    lines.spaced(if rehearsed {
        "Nothing was written, because this was a rehearsal. To do it, run the same command again \
         without --dry-run, answering this offer by name:"
    } else {
        "Nothing has been changed. To do it, run the same command again, answering this offer by \
         name:"
    });
    lines.put(format!("  --offer {}", plain(agreement)));
    lines
}

/// What became of a plugin's services reaching lemonfiber, once an act let them, under
/// `indent`.
pub(crate) fn connected(core: &CoreReached, indent: &str) -> Lines {
    let mut lines = Lines::default();
    if let Some(why) = &core.closed {
        lines.put(format!(
            "{indent}Its fence stays closed to lemonfiber for now: {}",
            plain(why)
        ));
    }
    for wiring in &core.wirings {
        lines.extend(crate::render::seed::connection(wiring));
    }
    lines
}

#[cfg(test)]
mod tests;
