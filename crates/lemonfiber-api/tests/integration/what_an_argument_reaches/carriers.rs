//! Where each argument is carried in the command it reaches, and how to give one.

use super::acting::{
    exactly_what, AGE, ALLOWED, ARCHIVE, AT_THE_CAP, CAPABILITY, CARRIES, DOWNLOAD, FOLLOWED,
    HOURS, ITEM, KEPT, LIBRARY, MINUTES, MONTHLY, NARROWED, OFFER, PERIOD, POLICY, REASON, REMOVAL,
    SEASON, SHARE, UNRATED, WAITING, WARNED,
};
use lemonfiber_api::actions::{named, Arguments, Disturbing, Only, Refused, OFFERED};
use lemonfiber_core::app::plugins::Asked as Installing;
use lemonfiber_core::app::restore::{Consent as RestoreConsent, Kept};
use lemonfiber_core::app::Restarting;
use lemonfiber_core::app::{Answer, Asking, Chosen, Decision, Filling, Keeping, Linking};
use lemonfiber_core::app::{Command, MigrateAction, QualityAction, Setting, Waiting};
use lemonfiber_core::app::{Diagnosing, Gathering, Restoring, Teardown, Tracing};
use lemonfiber_core::app::{Inviting, LettingGo, Reissuing};
use lemonfiber_core::bundle::run::Wanted;
use lemonfiber_core::companion::Asked as Paired;
use lemonfiber_core::doctor::Narrowing;
use lemonfiber_core::ports::service::Unrated;
use lemonfiber_core::repair::run::Consent;
use lemonfiber_core::uninstall::Tier;
use lemonfiber_core::update::run::Underway;

mod plugins;
use plugins::{
    carries_approved, carries_credential, carries_declined, carries_inputs, carries_plugin,
    carries_recipe, carries_signers, carries_source, give_approved, give_credential, give_declined,
    give_inputs, give_plugin, give_recipe, give_signers, give_source,
};

mod filing;
use filing::{
    carries_filenames, carries_logs, carries_reveal, carries_severity, carries_tail, carries_text,
    carries_write, give_filenames, give_logs, give_reveal, give_severity, give_tail, give_text,
    give_write, selected,
};

mod holding;
use holding::{carries_item_id, carries_media_type, give_item_id, give_media_type};

mod automating;
use automating::{
    carries_filter, carries_hidden, carries_tracker, give_filter, give_hidden, give_tracker,
    replays_line,
};

mod running;
use running::{carries_at, carries_now, give_at, give_now};

mod settling;
use settling::{
    carries_key, carries_secret, carries_settings, carries_value, carries_values, give_key,
    give_secret, give_settings, give_value, give_values,
};

mod viewing;

/// One form named, which is what most of the rest are asked with.
pub(super) fn naming(form: &str) -> Arguments {
    Arguments {
        forms: vec![form.to_owned()],
        ..Arguments::default()
    }
}

/// What an action came to, or nothing where it was refused.
pub(super) fn command(action: &str, given: Arguments) -> Option<Command> {
    named(action, given).ok()
}

/// Why an action was refused, or nothing where it was not.
pub(super) fn refusal(action: &str, given: Arguments) -> Option<Refused> {
    named(action, given).err()
}

/// Whether the command has the forms it was given in it.
fn carries_forms(command: &Command) -> bool {
    if let Some(selecting) = selected(command) {
        return !selecting.forms.is_empty();
    }
    match command {
        Command::Up { forms, .. }
        | Command::Down(Teardown { forms, .. })
        | Command::Switch { forms, .. }
        | Command::Pull { forms }
        | Command::Watch { forms }
        | Command::Start { forms, .. }
        | Command::Halt(lemonfiber_core::app::Halting { forms, .. })
        | Command::Restart(Restarting { forms, .. })
        | Command::Hosting(Keeping::Install { forms, .. }) => !forms.is_empty(),
        _ => false,
    }
}

/// Whether the command has the wait it was asked for in it.
fn carries_wait(command: &Command) -> bool {
    matches!(
        command,
        Command::Down(Teardown {
            wait: Waiting::ForTheDownloads,
            ..
        }) | Command::Halt(lemonfiber_core::app::Halting {
            wait: Waiting::ForTheDownloads,
            ..
        }) | Command::ConfigSet(Setting {
            waiting: Waiting::ForTheDownloads,
            ..
        })
    ) || matches!(command, Command::Uninstall(asked) if asked.waiting == Waiting::ForTheDownloads)
        || matches!(command, Command::Update(asked) if asked.underway == Underway::Finishes)
}

/// Whether the command interrupts what is still coming down.
fn carries_interrupt(command: &Command) -> bool {
    matches!(command, Command::Update(asked) if asked.underway == Underway::Interrupted)
}

fn carries_services(command: &Command) -> bool {
    if let Some(selecting) = selected(command) {
        return !selecting.services.is_empty();
    }
    match command {
        Command::Start { services, .. }
        | Command::Halt(lemonfiber_core::app::Halting { services, .. })
        | Command::Restart(Restarting { services, .. }) => !services.is_empty(),
        _ => false,
    }
}

/// Whether the command has the quality it was given in it.
fn carries_preset(command: &Command) -> bool {
    matches!(
        command,
        Command::Quality(QualityAction::Set { .. }) | Command::QualityMusic { .. }
    )
}

/// Whether the command has the operator's agreement in it.
///
/// A bundle carries it inside what was asked for rather than beside it, because the
/// setting to be shown and the agreement to show it are one decision.
fn carries_agreement(command: &Command) -> bool {
    matches!(
        command,
        Command::ConfigSet(Setting {
            confirmed: true,
            ..
        }) | Command::Quality(QualityAction::Set { confirm: true, .. })
            | Command::QualityUpgrade { confirm: true }
            | Command::Forget { confirm: true }
            | Command::Invite(Inviting { confirm: true, .. })
            | Command::Reissue(Reissuing { confirm: true, .. })
            | Command::Migrate(MigrateAction::Act {
                confirmed: true,
                ..
            })
            | Command::Restore(Restoring {
                consent: RestoreConsent::Given { .. } | RestoreConsent::Standing,
                ..
            })
            | Command::Support(Gathering {
                wanted: Wanted {
                    confirmed: true,
                    ..
                },
                ..
            })
    ) || carries_a_yes(command)
        || matches!(command, Command::Uninstall(asked) if asked.confirm)
        || matches!(command, Command::Update(asked) if asked.confirm)
}

/// Whether a repairing run was told yes, in either of the two ways of saying it.
///
/// A repair carries the agreement inside the consent rather than beside it, because
/// what was agreed to and whether anything was are one decision. An offer is the
/// only shape that carries no yes, which is what makes it the offer.
fn carries_a_yes(command: &Command) -> bool {
    match command {
        Command::Repair { consent, .. } => !matches!(consent, Consent::Offer),
        _ => false,
    }
}

/// Whether the command has the check whose warning is being answered in it.
fn carries_check(command: &Command) -> bool {
    matches!(command, Command::Doctor(Diagnosing { accept: Some(check), .. }) if check == WARNED)
}

/// Whether the command was told to do the widened thing rather than the plain one.
///
/// A trace carries it as `searching`. The word buys the same thing at every door that
/// takes it — the widened form of a read, which reaches past this machine — and each
/// command holds it under its own name for that.
fn carries_disruption(command: &Command) -> bool {
    matches!(
        command,
        Command::Repair {
            disruptive: true,
            ..
        } | Command::Doctor(Diagnosing {
            disruptive: true,
            ..
        }) | Command::Trace(Tracing {
            searching: true,
            ..
        })
    )
}

/// Whether the command has what the consent was read in.
///
/// Each names its own half: a repair's yes names the offer it was read in, a
/// restore's names the listing.
fn carries_offer(command: &Command) -> bool {
    match command {
        Command::Repair {
            consent: Consent::Given { offer, .. },
            ..
        } => offer == OFFER,
        Command::Restore(Restoring {
            consent: RestoreConsent::Given { listing },
            ..
        }) => listing == OFFER,
        // Letting a download go and reclaiming room have no other way of saying yes at
        // all: the offer's own name is the agreement, so an offer dropped here is a
        // removal nobody could ask for — and one silently kept would be a removal
        // nobody read the cost or the list of.
        Command::StopSeeding(LettingGo {
            agreement: Some(named),
            ..
        })
        | Command::Space(lemonfiber_core::app::Reclaiming {
            agreement: Some(named),
            ..
        }) => named == OFFER,
        Command::Up {
            offer: Some(agreed),
            ..
        }
        | Command::Switch {
            offer: Some(agreed),
            ..
        } => agreed.offer == OFFER,
        // And the removal that reaches the library, where the offer's own name is the
        // only yes it takes: dropped, it is a removal nobody could ask for; kept
        // silently, one nobody read the cost of.
        Command::Uninstall(asked) => asked.agreement.as_deref() == Some(OFFER),
        // And taking somebody out of the household, reverting the operator's edits,
        // choosing what fills a capability, or giving or ending a grant of a credential,
        // where the offer's own name is the only yes: dropped, nothing could be done; kept
        // silently, one nobody read the cost of.
        Command::Remove { agreement, .. }
        | Command::Reset { agreement }
        | Command::Wiring(Linking::Fill(Filling { agreement, .. }))
        | Command::Credentials(
            Asking::Revoke { agreement, .. }
            | Asking::Grant { agreement, .. }
            | Asking::Rotate { agreement, .. },
        ) => agreement.as_deref() == Some(OFFER),
        // And standing in place of a setup, where the offer's own name is the only yes:
        // dropped, nothing could be stopped; kept silently, what stopped is something
        // nobody read the list of.
        Command::Migrate(MigrateAction::Replace { offer }) => offer.as_deref() == Some(OFFER),
        // And replacing the certificate phones pin, where the offer beside the password
        // is the only yes: dropped, nothing could be replaced; kept silently, a
        // replacement nobody read the cost of would lock every paired phone out.
        Command::Companion(Paired::Certificate { agreement, .. }) => {
            agreement.as_deref() == Some(OFFER)
        }
        Command::Settings(settling) => settling::agreed(settling),
        // And a plugin's install, update, removal, proof and run, the same way: the offer is the
        // only yes, so dropped none could act, and kept silently one would act on terms
        // nobody read.
        Command::Plugins(
            Installing::Install { consent, .. }
            | Installing::Update { consent, .. }
            | Installing::Remove { consent, .. }
            | Installing::Prove { consent, .. }
            | Installing::Run { consent, .. },
        ) => consent.agreement.as_deref() == Some(OFFER),
        // And the actions a key may call, where the offer is what the call is checked
        // against: dropped, a moved restart, pause or update would go ahead unseen.
        Command::Restart(Restarting { offer, .. })
        | Command::Downloads(lemonfiber_core::app::Downloading { offer, .. })
        | Command::Update(lemonfiber_core::update::run::Asked { offer, .. }) => {
            offer.as_deref() == Some(OFFER)
        }
        _ => false,
    }
}

/// Whether the command has the removal it was told to read in it.
fn carries_tier(command: &Command) -> bool {
    matches!(command, Command::Uninstall(asked) if asked.tier == Tier::Services)
}

/// Whether the command has the completed download it was told to stop seeding in it.
fn carries_download(command: &Command) -> bool {
    matches!(command, Command::StopSeeding(LettingGo { download, .. }) if download == DOWNLOAD)
}

fn give_download(given: &mut Arguments) {
    given.download = Some(DOWNLOAD.to_owned());
}

/// Whether the command has the repairs that were agreed to.
fn carries_agreed(command: &Command) -> bool {
    matches!(
        command,
        Command::Repair {
            consent: Consent::Given { repairs, .. },
            ..
        } if repairs.iter().any(|check| check == WARNED)
    )
}

/// Whether the command has the one service it was given in it.
fn carries_service(command: &Command) -> bool {
    matches!(command, Command::Backup { service: Some(_) })
        || matches!(command, Command::Update(asked) if asked.service.is_some())
        || matches!(command, Command::Wiring(Linking::Fill(filling)) if filling.service == "sonarr")
        || matches!(command, Command::Run { service, .. } if service == "sonarr")
}

/// Whether the command has the archive it was named in it, as a name rather than a
/// path — which is the whole of what a browser may ask to be read.
fn carries_archive(command: &Command) -> bool {
    matches!(command, Command::Restore(Restoring { archive: Kept::Named(name), .. }) if name == ARCHIVE)
}

/// Whether the command has the accepted re-point in it.
fn carries_repoint(command: &Command) -> bool {
    matches!(command, Command::Restore(Restoring { repoint: true, .. }))
}

fn give_forms(given: &mut Arguments) {
    given.forms = vec!["tv".to_owned()];
}

fn give_services(given: &mut Arguments) {
    given.services = vec!["sonarr".to_owned()];
}

fn give_wait(given: &mut Arguments) {
    given.wait = Waiting::ForTheDownloads;
}

fn give_interrupt(given: &mut Arguments) {
    given.interrupt = true.into();
}

fn give_preset(given: &mut Arguments) {
    given.preset = Some("balanced".to_owned());
}

fn give_agreement(given: &mut Arguments) {
    given.confirm = true;
}

fn give_service(given: &mut Arguments) {
    given.service = Some("sonarr".to_owned());
}

fn give_archive(given: &mut Arguments) {
    given.archive = Some(ARCHIVE.to_owned());
}

fn give_repoint(given: &mut Arguments) {
    given.repoint = true;
}

/// Whether the command has the one thing it was told to add in it.
fn carries_item(command: &Command) -> bool {
    matches!(command, Command::Walkthrough { item: Some(named) } if named == ITEM)
}

fn give_item(given: &mut Arguments) {
    given.item = Some(ITEM.to_owned());
}

/// Whether the command has the title it was told to follow in it.
fn carries_term(command: &Command) -> bool {
    matches!(command, Command::Trace(Tracing { term, .. }) if term == FOLLOWED)
}

fn give_term(given: &mut Arguments) {
    given.term = Some(FOLLOWED.to_owned());
}

/// Whether the command has the season the following was narrowed to in it.
fn carries_season(command: &Command) -> bool {
    matches!(
        command,
        Command::Trace(Tracing {
            season: Some(SEASON),
            ..
        })
    )
}

fn give_season(given: &mut Arguments) {
    given.season = Some(SEASON);
}

/// Whether the command has what the line may be shared as in it.
///
/// One test per field of the declaration rather than one for the whole of it: the
/// seven arrive together and are dropped one at a time, and a sweep that checked
/// only that *something* arrived would pass on a command that lost six of them.
/// Every field is compared against the exact text it was given, because what the
/// core does with these is read them — a value that arrived changed is a value that
/// went through somebody's idea of what it meant on the way.
fn shared(command: &Command) -> Option<&lemonfiber_core::app::BandwidthAsked> {
    match command {
        Command::Bandwidth(asked) => Some(asked),
        _ => None,
    }
}

fn carries_down(command: &Command) -> bool {
    shared(command).is_some_and(|asked| asked.down.as_deref() == Some(SHARE))
}

fn give_down(given: &mut Arguments) {
    given.down = Some(SHARE.to_owned());
}

fn carries_up(command: &Command) -> bool {
    shared(command).is_some_and(|asked| asked.up.as_deref() == Some(SHARE))
}

fn give_up(given: &mut Arguments) {
    given.up = Some(SHARE.to_owned());
}

fn carries_active(command: &Command) -> bool {
    shared(command).is_some_and(|asked| asked.active.as_deref() == Some(HOURS))
}

fn give_active(given: &mut Arguments) {
    given.active = Some(HOURS.to_owned());
}

fn carries_line(command: &Command) -> bool {
    shared(command).is_some_and(|asked| asked.line.as_deref() == Some(CARRIES))
        || replays_line(command)
}

fn give_line(given: &mut Arguments) {
    given.line = Some(CARRIES.to_owned());
}

fn carries_cap(command: &Command) -> bool {
    shared(command).is_some_and(|asked| asked.cap.as_deref() == Some(MONTHLY))
}

fn give_cap(given: &mut Arguments) {
    given.cap = Some(MONTHLY.to_owned());
}

fn carries_exceeded(command: &Command) -> bool {
    shared(command).is_some_and(|asked| asked.exceeded.as_deref() == Some(AT_THE_CAP))
}

fn give_exceeded(given: &mut Arguments) {
    given.exceeded = Some(AT_THE_CAP.to_owned());
}

fn carries_unrestricted_for(command: &Command) -> bool {
    shared(command).is_some_and(|asked| asked.unrestricted_for == Some(MINUTES))
}

fn give_unrestricted_for(given: &mut Arguments) {
    given.unrestricted_for = Some(MINUTES);
}

/// Whether the command has the libraries it was told they may open in it.
fn carries_libraries(command: &Command) -> bool {
    matches!(command, Command::Invite(Inviting { allowance, .. })
        if allowance.libraries.iter().any(|named| named == LIBRARY))
}

fn give_libraries(given: &mut Arguments) {
    given.libraries = vec![LIBRARY.to_owned()];
}

/// Whether the command has the age limit it was given in it, as the age it was given
/// as — the media server keeps an age, so there is nothing here to translate.
fn carries_age_limit(command: &Command) -> bool {
    matches!(command, Command::Invite(Inviting { allowance, .. }) if allowance.age_limit == Some(AGE))
}

fn give_age_limit(given: &mut Arguments) {
    given.age_limit = Some(AGE);
}

/// Whether the command has the choice about unrated content it was given in it.
///
/// The word given is the one a restriction does *not* default to, so a command that
/// dropped it and fell to the default cannot pass for one that carried it.
fn carries_unrated(command: &Command) -> bool {
    matches!(command, Command::Invite(Inviting { allowance, .. })
        if allowance.unrated == Some(Unrated::LetThrough))
}

fn give_unrated(given: &mut Arguments) {
    given.unrated = Some(UNRATED.to_owned());
}

/// Whether the command gives a one-time code beside the link.
fn carries_with_code(command: &Command) -> bool {
    matches!(
        command,
        Command::Invite(Inviting {
            with_code: true,
            ..
        }) | Command::Reissue(Reissuing {
            with_code: true,
            ..
        })
    )
}

fn give_with_code(given: &mut Arguments) {
    given.with_code = true;
}

/// Whether the command says that a device is lost.
fn carries_lost(command: &Command) -> bool {
    matches!(command, Command::Reissue(Reissuing { lost: true, .. }))
}

fn give_lost(given: &mut Arguments) {
    given.lost = true;
}

fn give_check(given: &mut Arguments) {
    given.check = Some(WARNED.to_owned());
}

/// Whether the command has the narrowing it was given in it.
fn carries_narrowing(command: &Command) -> bool {
    matches!(
        command,
        Command::Doctor(Diagnosing {
            narrowing: Narrowing::Check(id),
            ..
        }) if id == NARROWED
    ) || matches!(command, Command::Space(lemonfiber_core::app::Reclaiming { only, .. }) if only == &[NARROWED])
}

fn give_narrowing(given: &mut Arguments) {
    given.only = Some(Only::One(NARROWED.to_owned()));
}

fn give_disruption(given: &mut Arguments) {
    given.disruptive = Disturbing::Included;
}

// One at a time, like every other sweep. The action that takes them was given both
// already; an action that takes neither must be refused for the one being swept for
// rather than for its companion.
fn give_offer(given: &mut Arguments) {
    given.offer = Some(OFFER.to_owned());
}

fn give_agreed(given: &mut Arguments) {
    given.agreed = vec![WARNED.to_owned()];
}

/// Whether the command carries the policy it was given in it.
/// Whether the command names one of the commands this machine can keep running.
///
/// Both halves of the errand read the same way, because which one was named is the
/// same fact whichever direction it is being asked in — and an action that carried it
/// in one and dropped it in the other would be one that installed the guard and
/// removed the clock.
fn carries_kept(command: &Command) -> bool {
    matches!(
        command,
        Command::Hosting(Keeping::Install { .. } | Keeping::Remove { .. })
    )
}

fn carries_policy(command: &Command) -> bool {
    matches!(
        command,
        Command::Allowing(Chosen {
            policy: Some(_),
            ..
        })
    )
}

/// Whether the command carries the limit it was given in it.
///
/// One reading for both numbers, because neither is a limit on its own: the two arrive
/// as a pair or the translation refuses them, so what "arrived" means for either of
/// them is that the pair did.
fn carries_limit(command: &Command) -> bool {
    matches!(command, Command::Allowing(Chosen { quota: Some(_), .. }))
}

/// Whether the command carries the request it was told to rule on.
fn carries_request(command: &Command) -> bool {
    matches!(command, Command::Deciding(Decision { request, .. }) if request.to_string() == WAITING)
}

/// Whether the command carries the reason a request was turned down.
///
/// The reason is the variant rather than a field beside it, so a decision carrying one
/// is a decision that turned something down — which is what makes an approval unable to
/// carry one at all.
fn carries_reason(command: &Command) -> bool {
    matches!(
        command,
        Command::Deciding(Decision {
            answer: Answer::TurnedDown { reason },
            ..
        }) if reason == REASON
    ) || matches!(
        command,
        Command::Wiring(Linking::Fill(Filling { reason: Some(reason), .. })) if reason == REASON
    )
}

/// Whether the command has the capability a choice of filler is about.
fn carries_capability(command: &Command) -> bool {
    matches!(
        command,
        Command::Wiring(Linking::Fill(filling)) if filling.capability == CAPABILITY
    )
}

fn give_capability(given: &mut Arguments) {
    given.capability = Some(CAPABILITY.to_owned());
}

fn give_policy(given: &mut Arguments) {
    given.policy = Some(POLICY.to_owned());
}

fn give_kept(given: &mut Arguments) {
    given.kept = Some(KEPT.to_owned());
}

fn give_tier(given: &mut Arguments) {
    given.tier = Some(REMOVAL.to_owned());
}

// One field each, as every other giver here sets one. The action that takes them was
// handed both already, so overwriting one leaves the pair complete; an action that
// takes neither is given one, and is refused for the one it was given rather than for
// its companion.
fn give_requests(given: &mut Arguments) {
    given.requests = Some(ALLOWED);
}

fn give_days(given: &mut Arguments) {
    given.days = Some(PERIOD);
}

fn give_request(given: &mut Arguments) {
    given.request = Some(WAITING.to_owned());
}

fn give_reason(given: &mut Arguments) {
    given.reason = Some(REASON.to_owned());
}

/// One argument the carrier holds: its name, how to give it, and what it looks like
/// to have arrived on the command the action reached.
type Sweep = (&'static str, fn(&mut Arguments), fn(&Command) -> bool);

/// Every argument the carrier holds: how to give it, and what it looks like to have
/// arrived.
///
/// One row per argument rather than one test per argument, because the rule is one
/// thing: an action may accept an argument only if the command it reaches has
/// somewhere to put it, and must refuse it by that name otherwise.
pub(super) const SWEEPS: [Sweep; 79] = [
    ("forms", give_forms, carries_forms),
    ("services", give_services, carries_services),
    ("wait", give_wait, carries_wait),
    ("interrupt", give_interrupt, carries_interrupt),
    ("service", give_service, carries_service),
    ("key", give_key, carries_key),
    ("secret", give_secret, carries_secret),
    ("value", give_value, carries_value),
    ("values", give_values, carries_values),
    ("settings", give_settings, carries_settings),
    ("preset", give_preset, carries_preset),
    ("media_type", give_media_type, carries_media_type),
    ("item_id", give_item_id, carries_item_id),
    ("archive", give_archive, carries_archive),
    ("at", give_at, carries_at),
    ("now", give_now, carries_now),
    ("repoint", give_repoint, carries_repoint),
    ("write", give_write, carries_write),
    ("logs", give_logs, carries_logs),
    ("filenames", give_filenames, carries_filenames),
    ("reveal", give_reveal, carries_reveal),
    ("tail", give_tail, carries_tail),
    ("severity", give_severity, carries_severity),
    ("text", give_text, carries_text),
    ("only", give_narrowing, carries_narrowing),
    ("check", give_check, carries_check),
    ("disruptive", give_disruption, carries_disruption),
    ("offer", give_offer, carries_offer),
    ("agreed", give_agreed, carries_agreed),
    ("confirm", give_agreement, carries_agreement),
    ("item", give_item, carries_item),
    ("libraries", give_libraries, carries_libraries),
    ("age_limit", give_age_limit, carries_age_limit),
    ("unrated", give_unrated, carries_unrated),
    ("with_code", give_with_code, carries_with_code),
    ("lost", give_lost, carries_lost),
    ("term", give_term, carries_term),
    ("season", give_season, carries_season),
    ("download", give_download, carries_download),
    ("policy", give_policy, carries_policy),
    ("requests", give_requests, carries_limit),
    ("days", give_days, carries_limit),
    ("request", give_request, carries_request),
    ("reason", give_reason, carries_reason),
    ("capability", give_capability, carries_capability),
    ("plugin", give_plugin, carries_plugin),
    ("credential", give_credential, carries_credential),
    ("recipe", give_recipe, carries_recipe),
    ("source", give_source, carries_source),
    ("signers", give_signers, carries_signers),
    ("approved", give_approved, carries_approved),
    ("declined", give_declined, carries_declined),
    ("inputs", give_inputs, carries_inputs),
    ("tier", give_tier, carries_tier),
    ("kept", give_kept, carries_kept),
    ("down", give_down, carries_down),
    ("up", give_up, carries_up),
    ("active", give_active, carries_active),
    ("line", give_line, carries_line),
    ("tracker", give_tracker, carries_tracker),
    ("filter", give_filter, carries_filter),
    ("hidden", give_hidden, carries_hidden),
    ("cap", give_cap, carries_cap),
    ("exceeded", give_exceeded, carries_exceeded),
    (
        "unrestricted_for",
        give_unrestricted_for,
        carries_unrestricted_for,
    ),
    ("device", viewing::give_device, viewing::carries_device),
    ("id", viewing::give_title, viewing::carries_title),
    (
        "position",
        viewing::give_position,
        viewing::carries_position,
    ),
    ("ended", viewing::give_ended, viewing::carries_ended),
    ("stream", viewing::give_stream, viewing::carries_stream),
    ("stop", viewing::give_stop, viewing::carries_stop),
    ("pass", viewing::give_pass, viewing::carries_pass),
    (
        "language",
        viewing::give_language,
        viewing::carries_language,
    ),
    ("code", viewing::give_code, viewing::carries_code),
    ("kind", viewing::give_kind, viewing::carries_kind),
    ("unit", viewing::give_unit, viewing::carries_unit),
    ("seasons", viewing::give_seasons, viewing::carries_seasons),
    ("found", viewing::give_found, viewing::carries_found),
    (
        "backends",
        viewing::give_backends,
        viewing::carries_backends,
    ),
];

/// Every offered action given one argument on top of what it takes, gathering what
/// is wrong.
///
/// An action that takes the argument already had it and is unchanged; one that does
/// not is being given something its command cannot carry, and must say so. Taking it
/// and dropping it is what this exists to catch, and dropping it is invisible from
/// outside — the request is carried out, as something else.
pub(super) fn swept(
    argument: &str,
    give: fn(&mut Arguments),
    carries: fn(&Command) -> bool,
) -> Vec<String> {
    let mut wrong: Vec<String> = Vec::new();
    for action in OFFERED {
        let mut given = exactly_what(action);
        give(&mut given);
        match named(action, given) {
            Ok(command) if carries(&command) => {}
            Ok(command) => {
                wrong.push(format!(
                    "{action} took {argument} and dropped it: {command:?}"
                ));
            }
            Err(Refused::Unwanted {
                argument: named, ..
            }) if named == argument => {}
            // Refused by name for the other reason there is: it and something the
            // action already holds name two different requests. That refusal names
            // both of them, and either half is this argument being refused rather
            // than dropped, which is the whole of what this sweeps for.
            Err(Refused::Together {
                argument: named,
                alongside,
                ..
            }) if named == argument || alongside == argument => {}
            Err(refused) => {
                wrong.push(format!(
                    "{action} was refused for something else: {refused:?}"
                ));
            }
        }
    }
    wrong
}
