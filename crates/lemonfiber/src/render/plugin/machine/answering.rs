//! What a plugin's recipes would do, and how a reading is answered.
//!
//! Apart from the accounts beside it because both are said the same way whichever
//! verb is being read: a recipe is the same calls in the same order on an install and
//! an update, and the name a reading goes by is answered the same way on all three.
//!
//! Every word of a recipe is the plugin author's, and each is drawn through
//! [`plain`], so nothing a manifest says can redraw the line an operator approves on.
//! The manifest's own rules refuse such a word before an install reads it; this is the
//! second wall, not the first.

use lemonfiber_core::plugin::{Installed, Offered, On, Reaching, Recipe, Sharing, Taking, GIVING};
use lemonfiber_words::text::plain;

use super::super::super::Lines;

/// Every recipe, each call in order with the API it reaches its service in, and every
/// value it would send elsewhere with what approving it is written as.
///
/// Nothing at all for a plugin that declares none, which is most of them: a heading
/// over an empty list would be a section somebody has to read to find out it is empty.
pub(super) fn recipes(declared: &[Recipe]) -> Lines {
    let mut lines = Lines::default();
    for recipe in declared {
        lines.spaced(format!(
            "    Recipe {}: {}",
            plain(&recipe.id),
            plain(&recipe.title)
        ));
        lines.put(format!("      {}", plain(&recipe.why)));
        match recipe.on {
            On::Install => {}
            On::Demand => lines.put("      runs only when asked for by name"),
            On::Claim => {
                lines.put("      runs once the part it claims is lemonfiber's, asking for nothing");
            }
        }
        for input in &recipe.inputs {
            lines.put(format!(
                "      asks {}: {}{}",
                plain(&input.name),
                plain(&input.ask),
                if input.secret {
                    " (a secret, taken without showing it)"
                } else {
                    ""
                }
            ));
        }
        for (at, step) in recipe.steps.iter().enumerate() {
            lines.put(format!(
                "      {}. {} {} {}{}",
                at + 1,
                plain(&step.method),
                plain(&step.to),
                plain(&step.path),
                speaking(step.native.as_deref())
            ));
        }
        for pair in &recipe.pairs {
            let whose = if pair.origin.is_empty() {
                String::new()
            } else {
                format!(" ({})", plain(&pair.origin))
            };
            let asked = pair.approval.as_deref().map_or_else(
                || " — inside the stack, nothing to approve".to_owned(),
                |approval| format!(" — approve with --approve {}", plain(approval)),
            );
            lines.put(format!(
                "      sends {}{whose} to {}{asked}",
                plain(&pair.value),
                plain(&pair.to),
            ));
            if let Some(release) = &pair.release {
                lines.put(format!(
                    "        released from {}: {}",
                    plain(pair.from.as_deref().unwrap_or_default()),
                    plain(release)
                ));
            }
        }
    }
    lines
}

/// Every service taking a privileged shape, with what it is given and, before it is
/// given it, what approving it is written as.
pub(crate) fn taking(taken: &[Taking], acted: bool) -> Lines {
    let mut lines = Lines::default();
    if taken.is_empty() {
        return lines;
    }
    lines.spaced(format!(
        "    The privileged shape it {}, approved apart from the offer:",
        if acted { "was given" } else { "would be given" }
    ));
    for one in taken {
        let asked = if acted {
            String::new()
        } else {
            format!(" — approve with --approve {}", plain(&one.approval))
        };
        let given: Vec<String> = one
            .grants
            .iter()
            .map(|grant| format!("the {grant} capability"))
            .chain(
                one.devices
                    .iter()
                    .map(|device| format!("the {device} device")),
            )
            .chain(
                one.grouped
                    .then(|| "the group owning it on the engine's host".to_owned()),
            )
            .collect();
        lines.put(format!(
            "      {} takes {}: {}{asked}",
            plain(&one.service),
            one.shape.name(),
            given.join(" and "),
        ));
    }
    lines
}

/// Each adapter that writes the files of the service it fronts, and where it reaches them.
pub(super) fn sharing(shared: &[Sharing], acted: bool) -> Lines {
    let mut lines = Lines::default();
    if shared.is_empty() {
        return lines;
    }
    lines.spaced(format!(
        "    The files of another service it {}:",
        if acted { "writes" } else { "would write" }
    ));
    for one in shared {
        lines.put(format!(
            "      {} writes {}'s own files, its whole configuration directory mounted at {}",
            plain(&one.adapter),
            plain(&one.upstream),
            plain(&one.at),
        ));
    }
    lines
}

/// The API a call reaches its service in, in the declaring plugin's word, or nothing
/// where none is declared.
fn speaking(native: Option<&str>) -> String {
    native.map_or_else(String::new, |api| format!(", in its {} API", plain(api)))
}

/// Every credential of another service the plugin is granted, with the capability it is
/// for or its service asks for and whose it is, before it is granted what approving and
/// declining it are written as, and once acted on, each it was refused with its cure.
pub(super) fn granting(would: &Installed, acted: bool) -> Lines {
    let mut lines = reaching(&would.let_through(), acted);
    let plugin = would.plugin.as_str();
    let crossing_to_it = || {
        would
            .granted
            .iter()
            .filter(|grant| grant.reaching().is_none())
    };
    if crossing_to_it().next().is_some() {
        lines.spaced(format!(
            "    The credentials it {}, each approved or declined apart from the offer:",
            if acted {
                "was granted"
            } else {
                "would be granted"
            }
        ));
    }
    for grant in crossing_to_it() {
        let asked = if acted {
            String::new()
        } else {
            let approval = plain(&grant.approval(plugin));
            format!(" — approve with --approve {approval}, or decline with --decline {approval}")
        };
        lines.put(format!("      {}{asked}", crossing(grant)));
    }
    if acted && !would.declined.is_empty() {
        lines.spaced("    The credentials it was not granted, which wait for a grant:");
        for grant in &would.declined {
            lines.put(format!("      {}", crossing(grant)));
            lines.put(format!(
                "        {} {plugin} {}",
                lemonfiber_core::plugin::GRANTING,
                plain(&grant.credential)
            ));
        }
    }
    lines
}

/// Each service of a plugin that reaches lemonfiber from behind its fence, what for, what
/// letting it opens and what stays closed, and before it is let what approving it is written
/// as.
pub(crate) fn reaching(asked: &[Reaching], acted: bool) -> Lines {
    let mut lines = Lines::default();
    for one in asked {
        lines.spaced(if acted {
            "    You let it reach lemonfiber:"
        } else {
            "    It has to reach lemonfiber, which only you can let it:"
        });
        for through in &one.services {
            lines.put(format!(
                "      {}, to {}",
                plain(&through.service),
                through.purpose()
            ));
        }
        lines.put(format!(
            "      {}",
            crate::render::credentials::reaching::OPENS
        ));
        let stops = one.stopped_by();
        lines.put(if acted {
            format!("      {} stops it", plain(&stops))
        } else {
            format!(
                "      Approve it with --approve {}; without it nothing is installed. {} takes \
                 it back later.",
                plain(&one.approval),
                plain(&stops)
            )
        });
    }
    lines
}

/// Each secret only the operator holds that an adapter of `would` runs without: what it is
/// for, and what gives it, whether or not it was given before.
pub(super) fn offered(would: &Installed) -> Lines {
    let mut lines = Lines::default();
    for (at, offered) in would.offered().enumerate() {
        if at == 0 {
            lines.spaced("    What it takes where you give it, and runs without otherwise:");
        }
        lines.put(format!(
            "      {}, for {} — {}",
            plain(&offered.secret.id),
            plain(&offered.adapter.service),
            plain(&offered.secret.why),
        ));
        lines.put(format!("        {}", given(&offered)));
    }
    lines
}

/// The command that gives `offered`.
pub(super) fn given(offered: &Offered<'_>) -> String {
    format!("{GIVING} {}", plain(&offered.name))
}

/// One credential that crosses or would: whose it is, and the capability it is for, the
/// plugin's service that asks for it, or the plugin's service it is handed to.
fn crossing(grant: &lemonfiber_core::plugin::Grant) -> String {
    let owned = crate::render::credentials::owned(grant.of());
    match (&grant.asks, grant.of()) {
        (Some(fills), None) => format!(
            "{}, {owned}, handed to {}, which fills {}",
            plain(&grant.credential),
            plain(fills),
            plain(&grant.serves),
        ),
        (Some(asks), Some(of)) if grant.signs_in_as_administrator() => format!(
            "{}, the username and password of {}'s administrator, carried to {} to sign it in \
             through {}",
            plain(&grant.credential),
            plain(of),
            plain(asks),
            plain(of),
        ),
        (Some(asks), Some(_)) => format!(
            "{}, {owned}, carried to {} for its ask of {}",
            plain(&grant.credential),
            plain(asks),
            plain(&grant.serves),
        ),
        (None, _) => format!(
            "{}, {owned}, for {}",
            plain(&grant.credential),
            plain(&grant.serves),
        ),
    }
}

/// How a run that changed nothing closes: that it changed nothing, and how the reading
/// it was is answered — the same command again, with the name the reading goes by and
/// an approval for every value it would send elsewhere.
///
/// The same words for all three verbs, so a script or a person that has answered one
/// has answered them all. A report carrying no offer says only that nothing changed,
/// because there is nothing to answer.
pub(super) fn unanswered(
    verb: &str,
    agreement: Option<&str>,
    approvals: &[&str],
    rehearsed: bool,
) -> Lines {
    let mut lines = Lines::default();
    let nothing = if rehearsed {
        "Nothing was written, because this was a rehearsal."
    } else {
        "Nothing has been changed."
    };
    let Some(agreement) = agreement else {
        lines.spaced(nothing);
        return lines;
    };
    lines.spaced(format!(
        "{nothing} To {verb} it, run the same command again, answering this offer by name:"
    ));
    let mut answer = format!("  --offer {}", plain(agreement));
    for pair in approvals {
        answer.push_str(" --approve ");
        answer.push_str(&plain(pair));
    }
    lines.put(answer);
    lines
}

#[cfg(test)]
mod tests;
