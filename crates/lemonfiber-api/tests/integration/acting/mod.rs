//! What both halves of the action tests are built from.
//!
//! A shared module rather than a copy in each file: these settle what an action is
//! given and what each argument looks like, and two copies of that would answer the
//! same question differently the first time one of them was updated.

pub(crate) use lemonfiber_api::actions::{
    named, Arguments, Handed, Only, Refused, TAKES_AGREED, TAKES_AGREEMENT, TAKES_ALLOWANCE,
    TAKES_ANNOUNCE_FILTER, TAKES_APPROVALS, TAKES_APPROVED, TAKES_ARCHIVE, TAKES_BACKENDS,
    TAKES_BUNDLING, TAKES_CAPABILITY, TAKES_CHECK, TAKES_CODE, TAKES_CONSENT, TAKES_CREDENTIAL,
    TAKES_DECLINED, TAKES_DEVICE, TAKES_DISRUPTION, TAKES_DOWNLOAD, TAKES_ENABLED, TAKES_FILTER,
    TAKES_FORMS, TAKES_HIDDEN, TAKES_INTERRUPTING, TAKES_ITEM, TAKES_ITEM_ID, TAKES_KEPT,
    TAKES_KEY, TAKES_LANGUAGE, TAKES_LINE, TAKES_LOST, TAKES_MEDIA_TYPE, TAKES_NAME,
    TAKES_NARROWING, TAKES_NOW, TAKES_PASSWORD, TAKES_PLUGIN, TAKES_POLICY, TAKES_PRESET,
    TAKES_PROGRESS, TAKES_REASON, TAKES_RECIPE, TAKES_REQUEST, TAKES_REVISION, TAKES_RUN,
    TAKES_SECRET, TAKES_SELECTING, TAKES_SERVICE, TAKES_SERVICES, TAKES_SETTINGS, TAKES_SHARING,
    TAKES_SOURCE, TAKES_TERM, TAKES_TIER, TAKES_TITLE, TAKES_TRACKER, TAKES_UNSEEN, TAKES_VALUE,
    TAKES_VALUES, TAKES_WAITING, TAKES_WISH, TAKES_WITH_CODE,
};
pub(crate) use lemonfiber_core::app::Command;
use lemonfiber_core::instant::Instant;
pub(crate) use std::collections::BTreeSet;
pub(crate) use std::sync::Arc;

/// Nothing named, which is what most actions are asked with.
pub(crate) fn nothing() -> Arguments {
    Arguments::default()
}

/// One form named, which is what most of the rest are asked with.
pub(crate) fn naming(form: &str) -> Arguments {
    Arguments {
        forms: vec![form.to_owned()],
        ..Arguments::default()
    }
}

/// What an action came to, or nothing where it was refused.
pub(crate) fn command(action: &str, given: Arguments) -> Option<Command> {
    named(action, given).ok()
}

/// Why an action was refused, or nothing where it was not.
pub(crate) fn refusal(action: &str, given: Arguments) -> Option<Refused> {
    named(action, given).err()
}

// ── What the table says each action takes ────────────────────────────────────

/// The one setting an action that `takers` lists is given, and none for any other.
fn settings_for(action: &str, takers: &[&str]) -> impl Iterator<Item = String> {
    takers
        .contains(&action)
        .then(|| "gluetun:countries".to_owned())
        .into_iter()
}

/// `value` alone where an action takes it, and nothing where it does not.
fn listed(taken: bool, value: &str) -> Vec<String> {
    taken.then(|| value.to_owned()).into_iter().collect()
}

/// Exactly what the table says this action takes, and nothing else.
///
/// Built from the same lists the translation refuses by, so the arguments under
/// test and the arguments the rule governs cannot come apart. A carrier holding
/// everything any action could need is what hid this: the one sweep shaped to
/// catch a dropped argument named `forms`, `key`, `value` and `preset`, and never
/// sent `services` or `confirm`.
pub(crate) fn exactly_what(action: &str) -> Arguments {
    let takes = |takers: &[&str]| takers.contains(&action);
    Arguments {
        signers: Vec::new(),
        declined: listed(takes(TAKES_DECLINED), DECLINE),
        forms: listed(takes(TAKES_FORMS), "tv"),
        services: listed(takes(TAKES_SERVICES) && !takes(TAKES_WAITING), "sonarr"),
        wait: takes(TAKES_WAITING).into(),
        interrupt: (takes(TAKES_INTERRUPTING) && !takes(TAKES_WAITING)).into(),
        service: takes(TAKES_SERVICE).then(|| "sonarr".to_owned()),
        key: takes(TAKES_KEY).then(|| "DATA_ROOT".to_owned()),
        secret: takes(TAKES_SECRET).then(|| "vpn:private-key".to_owned()),
        value: takes(TAKES_VALUE).then(|| Handed("/srv".to_owned())),
        values: settings_for(action, TAKES_VALUES)
            .map(|setting| (setting, "Belgium".to_owned()))
            .collect(),
        settings: settings_for(action, TAKES_SETTINGS).collect(),
        credential: takes(TAKES_CREDENTIAL).then(|| CREDENTIAL.to_owned()),
        preset: takes(TAKES_PRESET).then(|| "balanced".to_owned()),
        media_type: takes(TAKES_MEDIA_TYPE).then(|| "tv".to_owned()),
        archive: takes(TAKES_ARCHIVE).then(|| ARCHIVE.to_owned()),
        at: takes(TAKES_RUN).then_some(STAMP),
        name: takes(TAKES_NAME).then(|| "ana".to_owned()),
        repoint: takes(TAKES_ARCHIVE),
        write: takes(TAKES_BUNDLING),
        logs: takes(TAKES_BUNDLING).then_some(LOGS),
        tail: takes(TAKES_SELECTING).then_some(LOGS),
        severity: takes(TAKES_SELECTING).then(|| "error".to_owned()),
        text: takes(TAKES_SELECTING).then(|| "disk".to_owned()),
        filenames: takes(TAKES_BUNDLING).into(),
        reveal: listed(takes(TAKES_BUNDLING), "INDEXER_KEY"),
        only: takes(TAKES_NARROWING).then(|| Only::One(NARROWED.to_owned())),
        check: takes(TAKES_CHECK).then(|| WARNED.to_owned()),
        disruptive: takes(TAKES_DISRUPTION).into(),
        offer: (takes(TAKES_CONSENT) && action != "up").then(|| OFFER.to_owned()),
        agreed: listed(takes(TAKES_AGREED), WARNED),
        confirm: takes(TAKES_AGREEMENT),
        now: takes(TAKES_NOW).into(),
        item: takes(TAKES_ITEM).then(|| ITEM.to_owned()),
        libraries: listed(takes(TAKES_ALLOWANCE), LIBRARY),
        age_limit: takes(TAKES_ALLOWANCE).then_some(AGE),
        unrated: takes(TAKES_ALLOWANCE).then(|| UNRATED.to_owned()),
        with_code: takes(TAKES_WITH_CODE).into(),
        lost: takes(TAKES_LOST).into(),
        term: takes(TAKES_TERM).then(|| FOLLOWED.to_owned()),
        season: takes(TAKES_TERM).then_some(SEASON),
        download: takes(TAKES_DOWNLOAD).then(|| DOWNLOAD.to_owned()),
        policy: takes(TAKES_POLICY).then(|| POLICY.to_owned()),
        // Both halves or neither: one alone is half a limit, which the translation
        // refuses — so an action given only one would be refused for the argument it
        // was *not* given, and every sweep over it would read as something else.
        requests: takes(TAKES_POLICY).then_some(ALLOWED),
        days: takes(TAKES_POLICY).then_some(PERIOD),
        request: takes(TAKES_REQUEST).then(|| WAITING.to_owned()),
        reason: takes(TAKES_REASON).then(|| REASON.to_owned()),
        capability: takes(TAKES_CAPABILITY).then(|| CAPABILITY.to_owned()),
        plugin: takes(TAKES_PLUGIN).then(|| PLUGIN.to_owned()),
        recipe: takes(TAKES_RECIPE).then(|| RECIPE.to_owned()),
        source: takes(TAKES_SOURCE).then(|| SOURCE.to_owned()),
        approved: listed(takes(TAKES_APPROVALS) && action != "up", APPROVAL),
        inputs: listed(takes(TAKES_APPROVED), INPUT)
            .into_iter()
            .map(Handed)
            .collect(),
        backends: listed(takes(TAKES_BACKENDS), "home-ntfy"),
        kept: takes(TAKES_KEPT).then(|| KEPT.to_owned()),
        tier: takes(TAKES_TIER).then(|| REMOVAL.to_owned()),
        unseen: takes(TAKES_UNSEEN).then(|| OFFER.to_owned()),
        down: takes(TAKES_SHARING).then(|| SHARE.to_owned()),
        up: takes(TAKES_SHARING).then(|| SHARE.to_owned()),
        active: takes(TAKES_SHARING).then(|| HOURS.to_owned()),
        line: takes(TAKES_LINE).then(|| CARRIES.to_owned()),
        tracker: takes(TAKES_TRACKER).then(|| TRACKER.to_owned()),
        filter: takes(TAKES_FILTER).then(|| FILTER.to_owned()),
        hidden: takes(TAKES_HIDDEN).then_some(true),
        announce_filter: takes(TAKES_ANNOUNCE_FILTER).then(filtered),
        revision: takes(TAKES_REVISION).then(|| REVISION.to_owned()),
        enabled: takes(TAKES_ENABLED).then_some(true),
        cap: takes(TAKES_SHARING).then(|| MONTHLY.to_owned()),
        exceeded: takes(TAKES_SHARING).then(|| AT_THE_CAP.to_owned()),
        unrestricted_for: takes(TAKES_SHARING).then_some(MINUTES),
        device: takes(TAKES_DEVICE).then(|| DEVICE.to_owned()),
        id: takes(TAKES_TITLE).then(|| TITLE.to_owned()),
        position: takes(TAKES_PROGRESS).then_some(POSITION),
        kind: takes(TAKES_WISH).then(|| WISHED_KIND.to_owned()),
        unit: None,
        found: takes(TAKES_WISH).then(|| FOUND.to_owned()),
        seasons: if takes(TAKES_WISH) {
            vec![SEASON]
        } else {
            Vec::new()
        },
        // Left as the plainer of the two answers; the sweep gives the other.
        ended: None,
        // Each names a request of its own beside the channel, the browser or the title
        // the action already holds, so the sweep gives them.
        stream: None,
        stop: None,
        pass: None,
        item_id: takes(TAKES_ITEM_ID)
            .then(|| lemonfiber_core::ports::service::CuratorId::from(ITEM_ID)),
        language: takes(TAKES_LANGUAGE).then(|| "en".to_owned()),
        code: takes(TAKES_CODE).then(|| Handed("123456".to_owned())),
        password: takes(TAKES_PASSWORD).then(|| Handed("a password".to_owned())),
        // Never handed here: a rehearsal is carried on the run rather than on the
        // command, so it changes no command these sweeps could compare.
        dry_run: false.into(),
    }
}

/// The curator's own id for the one item a subtitle fetch is for.
pub(crate) const ITEM_ID: i64 = 7;

/// The id a player keeps for the device a grant opens a session for.
pub(crate) const DEVICE: &str = "a-phone-2468";

/// A title a player reports progress on.
pub(crate) const TITLE: &str = "0123456789abcdef0123456789abcdef";

/// How far into it, in seconds.
pub(crate) const POSITION: u64 = 1234;

/// The kind of title a member asks for, as a page of their search names it.
pub(crate) const WISHED_KIND: &str = "tv";

/// The token a page of a member's search vouched for the title with.
pub(crate) const FOUND: &str = "1794186000.6f1d0c2a9b8e7d6c5b4a39281706f5e4";

/// A capability a choice of filler is about.
pub(crate) const CAPABILITY: &str = "indexer.search";

/// A plugin an update or a removal acts on.
pub(crate) const PLUGIN: &str = "komga";

/// A credential granted to a third-party plugin, by the setting the credentials read lists
/// it under.
pub(crate) const CREDENTIAL: &str = "SONARR_API_KEY";

/// A demand recipe the plugin is asked to run.
pub(crate) const RECIPE: &str = "rescan";

/// Where a plugin comes from: a directory on the machine.
pub(crate) const SOURCE: &str = "./plugins/komga";

/// A value a recipe would carry elsewhere, approved as the reading lists it.
pub(crate) const APPROVAL: &str = "token@metadata.example.org";

/// A grant declined in an install or update, as `setting@plugin`.
pub(crate) const DECLINE: &str = "SONARR_API_KEY@komga";

/// A value given for a recipe's input, written as its name and its value.
pub(crate) const INPUT: &str = "claim=1234";

/// A backup name, as one is written under.
pub(crate) const ARCHIVE: &str = "lemonfiber-full-1700000000.tar.gz";

/// The stamp a history entry carries, as a run is named by.
pub(crate) const STAMP: Instant = Instant::from_seconds(1_700_000_000);

/// A log window that is not the one a bundle takes when nothing is asked for, so a
/// command carrying the default cannot pass for one carrying what was given.
pub(crate) const LOGS: u32 = 12;

/// One thing to walk end to end, named the way somebody would say it.
pub(crate) const ITEM: &str = "Sintel";

/// One show to follow, named the way somebody would say it. Not the same words as the
/// thing a walk is given, so a command carrying one cannot pass for one carrying the
/// other — which is the mistake the two arguments are apart to prevent.
pub(crate) const FOLLOWED: &str = "The Expanse";

/// A season to narrow a followed show to, and not the first, so a command that dropped
/// it and defaulted cannot pass for one that carried it.
pub(crate) const SEASON: u32 = 2;

/// A check by the name a finding gives it — the one a warning is answered for, and
/// the one a repair is agreed to for.
pub(crate) const WARNED: &str = "vpn.unprotected";

/// A check to narrow a run to. Not the one a warning is answered for, so a command
/// carrying the narrowing cannot pass for one carrying the accepted check.
pub(crate) const NARROWED: &str = "vpn.killswitch";

/// An offer, as one names itself. Not one any real offer would produce, so consent
/// carrying it can only have come from here.
pub(crate) const OFFER: &str = "0f0f0f0f";

/// One library an invitation may be narrowed to, named the way a media server names
/// one rather than by the identifier it tells them apart by.
pub(crate) const LIBRARY: &str = "Films";

/// One age a limit may be given as. Not nought, so a command carrying a limit cannot
/// pass for one carrying none.
pub(crate) const AGE: u32 = 12;

/// What to do about unrated content, as a request body writes it. The word that is
/// *not* what a restriction defaults to, so a command carrying the choice cannot pass
/// for one carrying the default.
pub(crate) const UNRATED: &str = "allow";

/// One completed download, as a client and the disk account both name it. Not the
/// words a walk or a trace is given, so a command carrying this cannot pass for one
/// carrying either of those.
pub(crate) const DOWNLOAD: &str = "A.Show.S01E01.1080p";

/// A policy, as a request body writes it. The one that lives inside a limit, so the
/// limit beside it is not an argument the translation could drop without noticing.
pub(crate) const POLICY: &str = "within-a-limit";

/// The long-running command a hosting action names, as one is named.
///
/// The guard rather than the clock, because the guard is the one that also takes
/// the forms it stops — so the sweep over `forms` is driven against an action that
/// genuinely carries them rather than against one that would drop them.
pub(crate) const KEPT: &str = "watch";

/// The removal an uninstall is asked about here.
///
/// The one that reaches the containers rather than the one that reaches the library:
/// what these sweeps are about is which argument lands where, and naming the library
/// would put the destructive one in every case that has nothing to do with it.
pub(crate) const REMOVAL: &str = "services";

/// How many requests a period allows. Not one, so a command carrying it cannot pass
/// for one carrying a figure anything might have defaulted to.
pub(crate) const ALLOWED: u32 = 5;

/// How long that period is. Not seven, so the two numbers cannot be swapped without
/// a case noticing.
pub(crate) const PERIOD: u32 = 30;

/// One waiting request, by the reference the household list names it with: an ask the
/// core keeps, so a command carrying it cannot pass for one carrying a bare number.
pub(crate) const WAITING: &str = "music-7";

/// Why a request was turned down, in the operator's own words.
pub(crate) const REASON: &str = "there is no room this month";

/// A share of the line, as an operator writes one. Not a figure and not a round
/// half, so a command carrying it cannot pass for one carrying a default.
pub(crate) const SHARE: &str = "37%";

/// The household's hours, as an operator writes them. Not the ones this product
/// would ever choose for anybody, so a command carrying them can only have been
/// given them.
pub(crate) const HOURS: &str = "06:30-22:45";

/// What a line carries, both directions. Lopsided, because a home connection is,
/// and a command that folded the two into one would come back symmetrical.
pub(crate) const CARRIES: &str = "60MiB/6MiB";
/// The tracker a replayed announce line arrived on.
pub(crate) const TRACKER: &str = "IPTorrents";
/// The filter a replayed announce line is held against.
pub(crate) const FILTER: &str = "films";

/// A month's allowance, as an operator writes one.
pub(crate) const MONTHLY: &str = "1TiB";

/// What is to happen at that allowance. Not the middle answer, so a command that
/// dropped it and fell back cannot pass for one that carried it.
pub(crate) const AT_THE_CAP: &str = "pause";

/// How long the limits may be lifted for. Not an hour, so a command carrying it
/// cannot pass for one carrying a round default.
pub(crate) const MINUTES: u64 = 37;

/// The revision an announce filter was read at.
pub(crate) const REVISION: &str = "7";

/// The announce filter an action is given whole.
pub(crate) fn filtered() -> lemonfiber_core::app::DraftedFilter {
    lemonfiber_core::app::DraftedFilter {
        name: FILTER.to_owned(),
        enabled: true,
        trackers: vec![TRACKER.to_owned()],
        destination: "Films".to_owned(),
        limit: Some(lemonfiber_core::app::DraftedLimit {
            grabs: 5.into(),
            per: "day".to_owned(),
        }),
        wants: lemonfiber_core::ports::service::AnnounceWants::default(),
        priority: 0,
    }
}
