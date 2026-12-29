//! The fence written beside each service that declares one or is confined and publishes a
//! port, and the egress written beside each that declares one.

use super::{Egressed, Fenced, Standing};
use crate::fence::Rules;
use crate::topology::Core;

/// Each service another publishing service runs inside, marked as publishing: what the one
/// inside it publishes is written on its entry.
pub(super) fn hosted(members: &mut [Standing]) {
    let hosting: Vec<String> = members
        .iter()
        .filter(|standing| standing.publishes)
        .filter_map(|standing| standing.inside.clone())
        .collect();
    for standing in members {
        if hosting.contains(&standing.id) {
            standing.publishes = true;
        }
    }
}

/// Each service another one the operator lets reach the core runs inside, marked as let reach
/// it too: the two share a network namespace, and so whatever holds it.
fn opening(members: &mut [Standing]) {
    loop {
        let hosts: Vec<String> = members
            .iter()
            .filter(|standing| standing.core.let_through())
            .filter_map(|standing| standing.inside.clone())
            .collect();
        let mut more = false;
        for standing in members.iter_mut() {
            if !standing.core.let_through() && hosts.contains(&standing.id) {
                standing.core = Core::LetThrough;
                more = true;
            }
        }
        if !more {
            return;
        }
    }
}

/// A fence beside each of `members` that runs behind one, holding the networks and the
/// ports it would have held, with the member placed inside it: each such member with its
/// fence, or with none where another member already holds the fence's id. The networks of a
/// fence its member does not declare keep the names that member's have without one. A fence is
/// opened to the core where the operator lets a service in its namespace reach it, and nothing
/// but a fence is.
pub(super) fn fences(members: &mut Vec<Standing>) -> Vec<Fenced> {
    let ids: std::collections::BTreeSet<String> =
        members.iter().map(|standing| standing.id.clone()).collect();
    opening(members);
    let mut fenced = Vec::new();
    let mut written = Vec::new();
    for standing in members.iter_mut() {
        let core = std::mem::replace(&mut standing.core, Core::Refused);
        let opened = core.let_through();
        let publishing = standing.publishes && standing.inside.is_none();
        let Some(rules) = Rules::holding(standing.confined && publishing, standing.fence) else {
            continue;
        };
        let fence = crate::fence::of(&standing.id);
        if ids.contains(&fence) {
            fenced.push(Fenced {
                service: standing.id.clone(),
                rules,
                fence: None,
                opened,
            });
            continue;
        }
        written.push(Standing {
            id: fence.clone(),
            stands_for: standing.fence.is_none().then(|| standing.id.clone()),
            confined: standing.confined,
            publishes: false,
            inside: None,
            fronts: standing.fronts.clone(),
            fence: None,
            egress_for: None,
            egress: None,
            core,
            siblings: None,
            joined: false,
        });
        standing.inside = Some(fence.clone());
        fenced.push(Fenced {
            service: standing.id.clone(),
            rules,
            fence: Some(fence),
            opened,
        });
    }
    members.extend(written);
    fenced
}

/// An egress member for each of `members` declaring egress that carries it to a host as
/// `setting` answers which of its `opens` are open and whose egress's id no other member
/// holds, and each declaring one with its egress, or none where it carries it to no host or
/// that id is held.
pub(super) fn egresses(
    members: &mut Vec<Standing>,
    setting: &dyn Fn(&str) -> Option<String>,
) -> Vec<Egressed> {
    let ids: std::collections::BTreeSet<String> =
        members.iter().map(|standing| standing.id.clone()).collect();
    let mut egressed = Vec::new();
    let mut written = Vec::new();
    for standing in members.iter() {
        let Some(egress) = &standing.egress else {
            continue;
        };
        let id = crate::egress::of(&standing.id);
        let taken = ids.contains(&id);
        let carrying = !crate::egress::carried(egress, setting).is_empty();
        if carrying && !taken {
            written.push(Standing {
                id: id.clone(),
                stands_for: None,
                confined: true,
                publishes: false,
                inside: None,
                fronts: None,
                fence: None,
                egress_for: Some(standing.id.clone()),
                egress: None,
                core: Core::Refused,
                siblings: None,
                joined: false,
            });
        }
        egressed.push(Egressed {
            service: standing.id.clone(),
            egress: egress.clone(),
            written: (!taken).then_some(id),
            carrying,
        });
    }
    members.extend(written);
    egressed
}
