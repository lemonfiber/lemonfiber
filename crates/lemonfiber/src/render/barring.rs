//! What stands in the way of the stack's update: each service whose data is of a version the
//! new one does not take, with how to go on with that data and without it.

use lemonfiber_core::model::InTheWay;
use lemonfiber_core::update::run::Barring;
use lemonfiber_words::text::plain;

use super::Lines;

/// Each service in the way and both ways on, then the update again.
pub(super) fn barring(barring: &Barring) -> Lines {
    let mut lines = Lines::default();
    lines.put(
        "Nothing was changed, and what ran goes on running. This update takes everything or \
         nothing, and this stands in its way:",
    );
    for one in &barring.in_the_way {
        lines.extend(in_the_way(one));
    }
    lines.spaced(format!(
        "Once nothing stands in the way: `{}`",
        plain(&barring.then.join(" "))
    ));
    lines
}

/// One service in the way: what is found, what it takes, and both ways on.
fn in_the_way(one: &InTheWay) -> Lines {
    let mut lines = Lines::default();
    let name = plain(&one.name);
    lines.spaced(match (&one.found, &one.unknown) {
        (Some(found), _) => format!(
            "{name}: its data is of version {}, and the new {name} takes data from {} on.",
            plain(found),
            plain(&one.oldest)
        ),
        (None, Some(why)) => format!("{name}: {}.", plain(why)),
        (None, None) => name,
    });
    lines.put(one.keeping.as_ref().map_or_else(
        || "  This version cannot take that data over.".to_owned(),
        |keeping| format!("  To keep its data: {}", plain(keeping)),
    ));
    lines.put(format!(
        "  To start afresh: {} {}",
        plain(&one.lost),
        plain(&one.kept)
    ));
    for step in &one.steps {
        lines.put(format!(
            "    {}: `{}`",
            plain(&step.said),
            plain(&step.command.join(" "))
        ));
    }
    lines
}

#[cfg(test)]
mod tests;
