//! What a choice of the media server or the request service means for the household, in words.

use lemonfiber_core::model::SubstitutionReport;
use lemonfiber_core::wiring::Unfilled;

use super::Lines;

/// That nobody in the household can ask for anything, with each choice that lets them again;
/// `stands` where that is so now, and not only after the choice being read.
pub(super) fn unsigned(unfilled: &[Unfilled], stands: bool) -> Lines {
    let mut lines = Lines::default();
    for one in unfilled {
        let Some(instead) = &one.instead else {
            continue;
        };
        let apis = one
            .native
            .as_ref()
            .map(lemonfiber_core::wiring::Apis::said)
            .unwrap_or_default();
        lines.spaced(if stands {
            "Nobody in the household can ask for anything now."
        } else {
            "Nobody in the household could ask for anything after this."
        });
        lines.put(format!(
            "  {} signs them in through {apis}, and the media server chosen is another.",
            one.by
        ));
        if instead.is_empty() {
            lines.put("  No request service or media server that fits is installed.".to_owned());
            continue;
        }
        lines.put("  Any one of these lets them again:".to_owned());
        for choice in instead {
            lines.put(format!(
                "    lemonfiber wiring fill {} {}",
                choice.capability, choice.service
            ));
        }
    }
    lines
}

/// That it is not known whether the household can sign in after the choice.
pub(super) fn unknown(report: &SubstitutionReport) -> Lines {
    let mut lines = Lines::default();
    if let Some(service) = &report.sign_in_unknown {
        lines.spaced(format!(
            "It is not known whether the household can sign in to {service} after this: \
             {service} does not say which media servers it signs a household in through."
        ));
    }
    lines
}

/// Each member's requests that stay behind as the household moves to another media server.
pub(super) fn requests_left(report: &SubstitutionReport) -> Lines {
    let mut lines = Lines::default();
    let Some(left) = &report.requests_left else {
        return lines;
    };
    let Some(members) = &left.members else {
        lines.spaced(
            "Which requests stay behind is not known, because the request service did not \
             answer.",
        );
        return lines;
    };
    if members.is_empty() {
        return lines;
    }
    lines.spaced(if report.applied {
        "These requests, already decided, stay with the accounts the household left, and \
         nobody is told when one arrives:"
    } else {
        "These requests, already decided, would stay with the accounts the household leaves, \
         and nobody would be told when one arrives:"
    });
    for one in members {
        let many = if one.requests == 1 {
            "request"
        } else {
            "requests"
        };
        lines.put(format!("  {} — {} {many}", one.member, one.requests));
    }
    lines
}

#[cfg(test)]
mod tests;
