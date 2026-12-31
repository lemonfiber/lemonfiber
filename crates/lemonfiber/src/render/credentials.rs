//! Every credential this stack holds, on a terminal, with none of their values.
//!
//! The inventory leads because it is the answer to the question that was asked, and
//! each line says the four things an operator needs: what it is, what authenticates
//! with it, where the value lives, and where it stands. The advisories come after,
//! not beside — one credential that has gone stale should not push the other twelve
//! off the top of a screen.
//!
//! What the storage protects against is printed every time, both halves of it. An
//! operator reading this list is exactly the operator about to decide whether a copy
//! of that file is safe to put somewhere, and the answer is longer than "yes".

use lemonfiber_core::credential::{
    Ended, Given, GrantState, Granted, Inventory, Reach, Revealed, Revoked, Rotation, Settled,
    SHOULDER,
};
use lemonfiber_core::instant::Instant;
use lemonfiber_words::text::plain;

use super::Lines;

pub(crate) mod reaching;

/// Everything held, and what became of anything asked about one of them.
pub(crate) fn listing(inventory: &Inventory) -> Lines {
    let mut lines = Lines::default();
    lines.put("The credentials this stack holds. None of their values is shown.");
    for held in &inventory.held {
        lines.spaced(format!("  {} — {}", held.name, held.state.as_str()));
        if let Some(plugin) = held.plugins() {
            lines.put(format!("    brought by   the plugin {plugin}"));
        }
        lines.put(format!("    recorded as  {}", held.setting));
        lines.put(format!("    kept in      {}", held.location));
        for consumer in &held.consumers {
            lines.put(format!("    used by      {consumer}"));
        }
        for grant in inventory
            .grants
            .iter()
            .filter(|grant| grant.credential == held.setting)
        {
            lines.put(match grant.state {
                GrantState::Granted => format!("    granted to   {}", granting(grant)),
                GrantState::Waiting => format!("    asked by     {}", granting(grant)),
            });
        }
    }
    lines.extend(granted_elsewhere(inventory));
    lines.extend(reaching::listed(&inventory.grants));
    lines.extend(reaching::keyed(
        &inventory.keys,
        inventory.keys_unread.as_deref(),
    ));
    lines.extend(advisories(inventory));
    lines.extend(protection(inventory));
    if let Some(rotated) = &inventory.rotated {
        lines.extend(rotation(rotated));
    }
    if let Some(revealed) = &inventory.revealed {
        lines.extend(reveal(revealed));
    }
    if let Some(revoked) = &inventory.revoked {
        lines.extend(revoking(revoked, inventory.rehearsed));
    }
    if let Some(given) = &inventory.granted {
        lines.extend(giving(given, inventory.rehearsed));
    }
    lines
}

/// Every grant of a credential the inventory lists no line for.
fn granted_elsewhere(inventory: &Inventory) -> Lines {
    let mut lines = Lines::default();
    let unlisted: Vec<_> = inventory
        .grants
        .iter()
        .filter(|grant| !reaching::is(grant))
        .filter(|grant| {
            !inventory
                .held
                .iter()
                .any(|held| held.setting == grant.credential)
        })
        .collect();
    if unlisted.is_empty() {
        return lines;
    }
    lines.spaced("Granted to third-party plugins, or waiting for a grant:");
    for grant in unlisted {
        lines.put(format!(
            "  {}, {}, {} {}",
            plain(&grant.credential),
            owned(grant.of.as_deref()),
            match grant.state {
                GrantState::Granted => "granted to",
                GrantState::Waiting => "asked by",
            },
            granting(grant)
        ));
    }
    lines
}

/// Whom a grant is for, what for, and when it was approved, or how it is granted where it
/// waits.
fn granting(grant: &Granted) -> String {
    let what = whose(grant);
    match grant.state {
        GrantState::Granted => format!("{what}, approved {}", approved(grant.at)),
        GrantState::Waiting => format!(
            "{what}; {} {} {}",
            lemonfiber_core::plugin::GRANTING,
            plain(&grant.plugin),
            plain(&grant.credential)
        ),
    }
}

/// Whose a grant's credential is, standing alone: the service's that `of` names, or the
/// operator's own where it names none.
pub(crate) fn owned(of: Option<&str>) -> String {
    of.map_or_else(|| "yours".to_owned(), |of| format!("{}'s", plain(of)))
}

/// The plugin a grant is for, and the capability it is for, its service asks for, or its
/// service fills where the credential is the operator's own.
fn whose(grant: &Granted) -> String {
    let plugin = plain(&grant.plugin);
    match &grant.asks {
        Some(fills) if grant.owner == lemonfiber_core::plugin::Whose::Operator => format!(
            "the plugin {plugin}, whose {} fills {}",
            plain(fills),
            plain(&grant.serves)
        ),
        Some(asks) => format!(
            "the plugin {plugin}, whose {} asks for {}",
            plain(asks),
            plain(&grant.serves)
        ),
        None => format!("the plugin {plugin}, for {}", plain(&grant.serves)),
    }
}

/// Every grant an act ended, or on a reading would end, under `indent`: each with what it
/// was for, that the plugin may still hold the credential, and the rotation that takes the
/// copy back.
pub(crate) fn ended(ending: &[Ended], done: bool, indent: &str) -> Lines {
    let mut lines = Lines::default();
    if ending.is_empty() {
        return lines;
    }
    lines.spaced(format!(
        "{indent}{}",
        if done {
            "The grants it ended:"
        } else {
            "The grants it would end:"
        }
    ));
    for one in ending {
        let grant = &one.grant;
        if reaching::is(grant) {
            lines.put(format!(
                "{indent}  reaching lemonfiber from behind its fence: {}",
                reaching::whom(grant)
            ));
            continue;
        }
        lines.put(format!(
            "{indent}  {}, {}, to {}",
            plain(&grant.credential),
            owned(grant.of.as_deref()),
            whose(grant)
        ));
        if let Some(rotate) = one.rotate.as_ref().filter(|_| one.held) {
            lines.put(format!(
                "{indent}    {} may still hold it; {} takes the copy back",
                plain(&grant.plugin),
                plain(rotate)
            ));
        }
    }
    lines
}

/// What giving a grant that waits came to, or would come to, and how the reading is
/// answered.
fn giving(given: &Given, rehearsed: bool) -> Lines {
    if reaching::is(&given.grant) {
        return reaching::giving(given, rehearsed);
    }
    let mut lines = Lines::default();
    let grant = &given.grant;
    let (plugin, credential) = (plain(&grant.plugin), plain(&grant.credential));
    let restarts = if given.restarts.is_empty() {
        "restart nothing, since no service of it reads it".to_owned()
    } else {
        format!("restart {}", given.restarts.join(", "))
    };
    if !given.given {
        lines.spaced(format!(
            "Granting {plugin} {credential}, {}, for {}, would let it cross to {plugin} and \
             {restarts}. Nothing is given yet.",
            owned(grant.of.as_deref()),
            plain(&grant.serves)
        ));
        lines.spaced(if rehearsed {
            "Nothing was written, because this was a rehearsal. To grant it, run the same \
             command again without --dry-run, answering this offer by name:"
        } else {
            "Nothing has been changed. To grant it, run the same command again, answering this \
             offer by name:"
        });
        lines.put(format!("  --offer {}", plain(&given.agreement)));
        return lines;
    }
    lines.spaced(match grant.of.as_deref() {
        Some(of) => format!(
            "{plugin} is granted {credential}, {}'s: it crosses to {plugin}, and the next \
             lemonfiber seed hands it to the connections its asks make.",
            plain(of)
        ),
        None => format!(
            "{plugin} is granted {credential}, yours: the next lemonfiber seed hands it to \
             {plugin}'s {}.",
            plain(&grant.serves)
        ),
    });
    match &given.unrestarted {
        Some(why) => lines.put(format!(
            "  Its services did not restart: {}; lemonfiber restart finishes it.",
            plain(&why.to_the_operator())
        )),
        None if !given.restarts.is_empty() => {
            lines.put(format!("  Restarted {}.", given.restarts.join(", ")));
        }
        None => {}
    }
    lines
}

/// What ending a grant came to, or would come to, and how the reading is answered.
fn revoking(revoked: &Revoked, rehearsed: bool) -> Lines {
    let Some(grant) = revoked.grant.as_ref().filter(|grant| !reaching::is(grant)) else {
        return reaching::revoking(revoked, rehearsed);
    };
    let mut lines = Lines::default();
    let (plugin, credential) = (plain(&grant.plugin), plain(&grant.credential));
    let restarts = if revoked.restarts.is_empty() {
        "restart nothing, since no service of it reads it".to_owned()
    } else {
        format!("restart {}", revoked.restarts.join(", "))
    };
    if !revoked.ended {
        lines.spaced(match grant.of {
            Some(_) => format!(
                "Revoking {plugin}'s grant of {credential}, for {}, would write it out of \
                 {plugin}'s secrets file and {restarts}.",
                plain(&grant.serves)
            ),
            None => format!(
                "Revoking {plugin}'s grant of {credential}, yours, for {}, would stop lemonfiber \
                 handing it to {plugin}.",
                plain(&grant.serves)
            ),
        });
        lines.spaced(if rehearsed {
            "Nothing was written, because this was a rehearsal. To revoke it, run the same \
             command again without --dry-run, answering this offer by name:"
        } else {
            "Nothing has been changed. To revoke it, run the same command again, answering \
             this offer by name:"
        });
        lines.put(format!("  --offer {}", plain(&revoked.agreement)));
        return lines;
    }
    lines.spaced(format!(
        "{plugin}'s grant of {credential} is ended: it no longer crosses to {plugin}, and \
         {} is unfilled for it until it is granted again.",
        plain(&grant.serves)
    ));
    match &revoked.unrestarted {
        Some(why) => lines.put(format!(
            "  Its services did not restart: {}; lemonfiber restart finishes it.",
            plain(&why.to_the_operator())
        )),
        None if !revoked.restarts.is_empty() => {
            lines.put(format!("  Restarted {}.", revoked.restarts.join(", ")));
        }
        None => {}
    }
    if let Some(rotate) = &revoked.rotate {
        lines.spaced(format!(
            "{plugin} may have kept the value it was handed while it held the grant. Replace it \
             with {} to take it back.",
            plain(rotate)
        ));
    }
    lines
}

/// What is worth saying about the ones that are not simply working.
fn advisories(inventory: &Inventory) -> Lines {
    let mut lines = Lines::default();
    let said = inventory.advisories();
    if said.is_empty() {
        return lines;
    }
    lines.spaced("Worth knowing. None of this expires on its own:");
    for one in said {
        lines.put(format!("  {one}"));
    }
    lines
}

/// What keeping them in files does, and does not, protect against.
fn protection(inventory: &Inventory) -> Lines {
    let mut lines = Lines::default();
    lines.spaced(inventory.protection.summary.clone());
    lines.spaced("That protects against:");
    for one in &inventory.protection.against {
        lines.put(format!("  {one}"));
    }
    lines.spaced("It does not protect against:");
    for one in &inventory.protection.not_against {
        lines.put(format!("  {one}"));
    }
    lines
}

/// What became of a rotation, and of every consumer it had to reach.
fn rotation(rotated: &Rotation) -> Lines {
    let mut lines = Lines::default();
    lines.spaced(match &rotated.settled {
        Settled::Replaced { observed } => format!(
            "{} was replaced. {observed}. The old value is gone.",
            rotated.credential
        ),
        Settled::Refused { detail } => format!(
            "{} was not replaced: {}",
            rotated.credential,
            detail.to_the_operator()
        ),
        Settled::Unproven { detail } => {
            format!("{} was not replaced: {detail}", rotated.credential)
        }
        Settled::Elsewhere { detail } | Settled::ReplacedUnproven { detail } => {
            format!("{}: {detail}", rotated.credential)
        }
        Settled::Unknown { known } => format!(
            "Nothing here is called `{}`. What is: {}.",
            rotated.credential,
            known.join(", ")
        ),
        Settled::Rehearsed {
            detail, location, ..
        } => format!(
            "{} would be replaced where it is kept, in {location}. {detail}",
            rotated.credential
        ),
    });
    if let Settled::Rehearsed { afterwards, .. } = &rotated.settled {
        owed(&mut lines, afterwards);
    }
    if let (Settled::Rehearsed { .. }, Some(offer)) = (&rotated.settled, &rotated.offer) {
        lines.spaced(
            "Nothing was replaced. To replace it, run the same command again without \
             --dry-run, answering this offer by name:",
        );
        lines.put(format!("  --offer {}", plain(offer)));
    }
    if rotated.consumers.is_empty() {
        return lines;
    }
    lines.spaced("Everything that authenticates with it:");
    for one in &rotated.consumers {
        lines.put(format!("  {} — {}", one.consumer, reached(&one.reach)));
    }
    let stranded = rotated.stranded();
    if !stranded.is_empty() {
        lines.spaced(format!(
            "Not on the new value, and the old one no longer works: {}.",
            stranded.join(", ")
        ));
    }
    lines
}

/// What would still have to happen before every consumer held a replacement.
///
/// Its own heading rather than folded into the sentence above it, because it is the
/// half an operator plans around: a rotation that lands and leaves three consumers on
/// the old value is one they find out about when something stops working. Nothing at
/// all where nothing is owed, since an empty heading reads as a list somebody forgot
/// to fill in.
fn owed(lines: &mut Lines, afterwards: &[String]) {
    if afterwards.is_empty() {
        return;
    }
    lines.spaced("Afterwards, before everything holds the replacement:");
    for step in afterwards {
        lines.put(format!("  {step}"));
    }
}

/// How far the replacement reached one consumer, in one clause.
pub(super) fn reached(reach: &Reach) -> String {
    match reach {
        Reach::Updated => "has it".to_owned(),
        Reach::Pending { detail } => format!("still to be given it: run `{detail}`"),
        Reach::Failed { detail } => {
            format!("could not be given it: {}", detail.to_the_operator())
        }
    }
}

/// One credential, printed or explained.
///
/// The warning goes first either way. An operator who asked for this and changed
/// their mind reads it before the value scrolls past, rather than after. Why there is no
/// value to show at all is the error stream's to say.
fn reveal(revealed: &Revealed) -> Lines {
    let mut lines = Lines::default();
    if revealed.value.is_some() || revealed.warning == SHOULDER {
        lines.spaced(revealed.warning.clone());
    }
    if let Some(value) = &revealed.value {
        lines.spaced(format!("  {}: {value}", revealed.name));
    }
    lines
}

/// When the operator approved a grant, as a date and a time in UTC.
fn approved(at: Option<Instant>) -> String {
    at.map_or_else(|| "at a moment not recorded".to_owned(), Instant::said)
}

#[cfg(test)]
mod tests;
