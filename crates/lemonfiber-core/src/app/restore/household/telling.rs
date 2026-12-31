//! What is said of who was kept out of the accounts a restore brought back, who could not be,
//! and what goes on.

use super::AGAIN;
use crate::app::staying::alone::{Kept, Stuck};
use crate::app::staying::Out;
use crate::app::Ctx;
use crate::config::MEDIA_SERVER_ADMIN_USER;
use crate::model::{
    Choice, HouseholdRestored, HouseholdShut, KeptOut, KeptOutHow, RoleEnded, StuckIn,
};
use crate::plugin::Installed;
use crate::ports::service::Untried;

/// What is said where the media server of now could not say who is in the household, for `why`,
/// `reaches` being whether whoever lemonfiber took out since the backup is known.
pub(super) fn untold(plugin: &str, why: &str, reaches: bool) -> String {
    let noted = if reaches {
        "whoever lemonfiber removed since the backup is kept out"
    } else {
        "whoever lemonfiber removed since the backup is kept out as far as this machine noted it, \
         which began after the backup was made"
    };
    format!(
        "the media server here could not say who is in the household now ({why}), so only {noted}, \
         and whoever had no password in {plugin} when the backup was made. To find anybody else \
         who left, run lemonfiber household"
    )
}

/// Said while the operator has not said yes to who comes back: since who left is not known where
/// `is_untold`, and otherwise since `plugin` cannot tell who has a password.
pub(super) fn unagreed(plugin: &str, is_untold: bool) -> HouseholdShut {
    let (keep_out, agree) = (Choice::KeepOut.command(), Choice::Agree.command());
    let (why, first) = if is_untold {
        (
            "This computer doesn't know who was removed after the backup was made".to_owned(),
            format!(
                "Keep somebody out with lemonfiber {keep_out} <name>, say yes to the others with \
                 lemonfiber {agree}"
            ),
        )
    } else {
        (
            format!(
                "The {plugin} plugin cannot tell whether an account has a password, so whoever is \
                 named as switched off comes back so"
            ),
            format!("Say yes to that list with lemonfiber {agree}"),
        )
    };
    HouseholdShut {
        why: format!(
            "{why}, and the media server and what leads there stay stopped until you have said yes \
             to who comes back"
        ),
        remedy: format!(
            "{first}, then run {AGAIN} to go on. Whoever is switched off gets a new way in after \
             that, with the command beside their name"
        ),
        stuck: Vec::new(),
    }
}

/// How whoever administers `would` gets a password while only this machine reaches it, and what
/// goes on after.
pub(super) fn unlocking(ctx: &Ctx, would: &Installed) -> String {
    format!(
        "It runs where only this machine reaches it: open {} here and set a password on that \
         account, then run {AGAIN}, which looks again first. Until then nobody else reaches it",
        address(ctx, would)
    )
}

/// How the account lemonfiber signs in to `would` with is given the password kept as `held_as`
/// while only this machine reaches it, and what goes on after.
pub(super) fn giving(ctx: &Ctx, would: &Installed, held_as: &str) -> String {
    format!(
        "It runs where only this machine reaches it: open {} here, sign in as \
         {MEDIA_SERVER_ADMIN_USER} without a password and give that account the password printed \
         by lemonfiber credentials --reveal {held_as} --confirm. Then run {AGAIN}, which looks \
         again first. Until then nobody else reaches it",
        address(ctx, would)
    )
}

/// What is said where somebody of `stuck` administers `would` in the restored data and could not be
/// kept out of it: that the update of the plugin goes on where this build carries another copy of
/// it, or, where it `is_by_hand`, what to change on the server itself while only this machine
/// reaches it.
pub(super) fn ruling(
    ctx: &Ctx,
    would: &Installed,
    stuck: &[Stuck],
    is_by_hand: bool,
) -> HouseholdRestored {
    let plugin = &would.plugin;
    let ruled_by = |is_untold: bool| -> Vec<&str> {
        let ruling = stuck.iter().filter(|one| one.is_administrator);
        let ruling = ruling.filter(|one| one.is_untold == is_untold);
        ruling.map(|one| one.name.as_str()).collect()
    };
    let (known, untold) = (ruled_by(false), ruled_by(true));
    let names = [&known[..], &untold[..]].concat().join(", ");
    let mut why: Vec<String> = Vec::new();
    if !known.is_empty() {
        why.push(format!(
            "{} the media server in this backup and must not come back that way",
            administering(&known)
        ));
    }
    if !untold.is_empty() {
        let accounts = if untold.len() == 1 {
            "that account has"
        } else {
            "those accounts have"
        };
        why.push(format!(
            "{} the media server in this backup, and lemonfiber could not tell whether {accounts} \
             a password",
            administering(&untold)
        ));
    }
    let cannot = if untold.is_empty() {
        "cannot take that"
    } else {
        "can neither tell that nor take that role"
    };
    let (here, then, remedy) = if is_by_hand {
        (
            "",
            "",
            format!(
                "The media server runs where only this computer reaches it: open {} here, sign in \
                 as {MEDIA_SERVER_ADMIN_USER}, take the administrator's role from {names}, then \
                 run {AGAIN}",
                address(ctx, would)
            ),
        )
    } else {
        (
            " installed here",
            ", so the media server and what leads there stay stopped",
            format!("Run lemonfiber plugin update {plugin} {plugin}, then {AGAIN}"),
        )
    };
    stays_shut(HouseholdShut {
        why: format!(
            "{}. The {plugin} plugin{here} {cannot} from an account{then}",
            why.join(". ")
        ),
        remedy,
        stuck: stuck_in(stuck),
    })
}

/// `names` with the verb that goes with how many they are.
fn administering(names: &[&str]) -> String {
    let verb = if names.len() == 1 {
        "administers"
    } else {
        "administer"
    };
    format!("{} {verb}", names.join(", "))
}

/// Where this machine reaches `would` while nobody else does.
fn address(ctx: &Ctx, would: &Installed) -> String {
    let moved = ctx.settings.env_file.as_deref();
    let moved = moved.and_then(|file| crate::config::store::read(file).ok());
    let moved = moved.map(|file| crate::app::beside::moved(&file));
    let port = |one: &crate::plugin::Placed| {
        let port = one.reached.as_ref()?.port();
        let to = moved.iter().flatten().find(|to| to.service == one.service);
        Some(to.map_or(port, |to| to.to))
    };
    would.services.iter().find_map(port).map_or_else(
        || would.plugin.clone(),
        |port| format!("http://{}:{port}", crate::project::entry::LOOPBACK),
    )
}

/// What is said where somebody could not be kept out, for `why`, `stuck` being who that was tried
/// for.
pub(super) fn unkept(why: &str, stuck: &[Stuck]) -> HouseholdRestored {
    let why = why.trim_end_matches('.');
    let stuck = stuck_in(stuck);
    stays_shut(HouseholdShut {
        why: format!(
            "People who left the household since the backup may be in it again, so the media \
             server and what leads there stay stopped: {why}"
        ),
        remedy: format!(
            "Run {AGAIN} to try again, or lemonfiber restore <archive> to put another backup back"
        ),
        stuck,
    })
}

/// Each of `stuck` as an answer names them.
pub(super) fn stuck_in(stuck: &[Stuck]) -> Vec<StuckIn> {
    let named = |one: &Stuck| StuckIn {
        name: one.name.clone(),
        why: one.why.clone(),
    };
    stuck.iter().map(named).collect()
}

/// What is said where the household does not reach the media server for `shut`.
pub(super) fn stays_shut(shut: HouseholdShut) -> HouseholdRestored {
    HouseholdRestored {
        household_shut: Some(shut),
        ..HouseholdRestored::default()
    }
}

/// Everybody `kept` out, by the media server's id for them, with whom of `earlier` it did not find
/// to keep out any more; why one was kept out then stays said.
pub(super) fn all_out(kept: &Kept, earlier: &[(String, KeptOut)]) -> Vec<(String, KeptOut)> {
    let before = |id: &str| earlier.iter().find(|(one, _)| one == id);
    let mut all: Vec<(String, KeptOut)> = kept
        .out
        .iter()
        .map(|(who, out)| {
            let mut one = said(&who.name, out);
            let known = before(&who.id).and_then(|(_, one)| one.why.clone());
            one.why = one.why.or(known);
            (who.id.clone(), one)
        })
        .collect();
    let gone = earlier
        .iter()
        .filter(|(id, _)| kept.out.iter().all(|(who, _)| who.id != *id));
    all.extend(gone.cloned());
    all
}

/// Each whose role was taken since the backup as `kept` has it, with whom of `earlier` it did not
/// find with that role any more.
pub(super) fn all_ended(kept: &Kept, earlier: &[RoleEnded]) -> Vec<RoleEnded> {
    let mut all = kept.role_ended.clone();
    let gone = earlier
        .iter()
        .filter(|one| kept.role_ended.iter().all(|now| now.name != one.name));
    all.extend(gone.cloned());
    all
}

/// Each account of `out` as an answer names it.
pub(super) fn named_out(out: &[(String, KeptOut)]) -> Vec<KeptOut> {
    out.iter().map(|(_, one)| one.clone()).collect()
}

/// What `kept` came to, `out` being everybody kept out, `role_ended` each without the role they had
/// and `untold` what could not be told of who left.
pub(super) fn came(
    untold: Option<String>,
    kept: &Kept,
    (out, role_ended): (&[(String, KeptOut)], &[RoleEnded]),
) -> HouseholdRestored {
    HouseholdRestored {
        kept_out: named_out(out),
        role_ended: role_ended.to_vec(),
        invite_again: kept.joined.iter().map(|one| one.name.clone()).collect(),
        household_untold: untold,
        household_noted: kept.said.clone(),
        older_password: kept
            .older
            .whose
            .iter()
            .map(|one| one.name.clone())
            .collect(),
        older_password_untold: kept.older.untold.clone(),
        household_back: Vec::new(),
        household_shut: None,
    }
}

/// What was done with the account `name` was kept out of for `out`.
pub(super) fn said(name: &str, out: &Out) -> KeptOut {
    let (how, again) = match out {
        Out::Removed => (KeptOutHow::Removed, None),
        Out::Untold(Untried::Outside { .. }) => (KeptOutHow::SwitchedOff, None),
        _ => (
            KeptOutHow::SwitchedOff,
            Some(format!("lemonfiber reissue {name}")),
        ),
    };
    let why = match out {
        Out::Untold(why) => Some(format!(
            "whether that account has a password could not be told: {why}"
        )),
        Out::Demoted => Some(
            "it administered the media server when the backup was made, and could not be made a \
             member's: what to do first is said beside this"
                .to_owned(),
        ),
        _ => None,
    };
    KeptOut {
        name: name.to_owned(),
        how,
        again,
        why,
    }
}

#[cfg(test)]
mod tests;
