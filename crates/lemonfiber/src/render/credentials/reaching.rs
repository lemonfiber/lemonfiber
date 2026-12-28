//! Services let reach lemonfiber from behind their fence, on a terminal: which may, which wait,
//! and what letting them or stopping them came to.

use lemonfiber_core::credential::{CoreReached, Given, GrantState, Granted, Revoked};
use lemonfiber_core::plugin::{grant_command, purpose, revoke_command, Whose, CORE};
use lemonfiber_words::text::plain;

use super::super::Lines;
use super::approved;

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
        purpose(&grant.serves)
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
                plain(&revoke_command(&grant.plugin, CORE))
            ),
            GrantState::Waiting => format!(
                "  {}, not let through; {} lets it",
                whom(grant),
                plain(&grant_command(&grant.plugin, CORE))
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
            purpose(&given.grant.serves)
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

/// What stopping a plugin reaching lemonfiber came to, or would come to, and how the reading is
/// answered.
pub(super) fn revoking(revoked: &Revoked, rehearsed: bool) -> Lines {
    let mut lines = Lines::default();
    let plugin = plain(&revoked.grant.plugin);
    let services = revoked.restarts.join(", ");
    if !revoked.ended {
        lines.spaced(format!(
            "This stops {services} of {plugin} reaching lemonfiber: the keys lemonfiber made for \
             them stop working, and each starts again behind a closed fence. {plugin} stays \
             installed, and lemonfiber can no longer {} through it.",
            stops(&revoked.grant.serves)
        ));
        lines.extend(answered(&revoked.agreement, rehearsed));
        return lines;
    }
    lines.spaced(format!(
        "{services} of {plugin} may no longer reach lemonfiber, and the keys made for them have \
         stopped working."
    ));
    match &revoked.unrestarted {
        Some(why) => lines.put(format!(
            "  They were not all started again, so the fence of one may still be open: {}; \
             lemonfiber up closes it.",
            plain(why)
        )),
        None => lines.put("  Each fence is closed again."),
    }
    lines
}

/// What lemonfiber can no longer do through a service that reached it for `capability`.
fn stops(capability: &str) -> &'static str {
    if capability == "metrics.render" {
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
    if let Some(owed) = &core.owed {
        lines.spaced(format!("{indent}{}", plain(owed)));
    }
    lines
}

#[cfg(test)]
mod tests;
