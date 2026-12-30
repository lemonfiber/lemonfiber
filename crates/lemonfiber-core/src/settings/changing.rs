use std::collections::BTreeMap;

use futures_util::future::OptionFuture;

use crate::app::plugins::writing;
use crate::app::Ctx;
use crate::config::paths::SETTINGS;
use crate::device_keys::run::makers_changed;
use crate::error::codes::setting::{ALREADY_HOLDS, OWNER_SET_UP, SETTINGS_MOVED};
use crate::error::{Diagnose, Problem, Remedy, State};
use crate::instant::Instant;
use crate::journal::{Change, Kind};
use crate::model::{
    Owner, ReaderDefault, SettingChange, SettingDefault, SettingMove, SettingsReport, Unsettled,
    Waiting,
};
use crate::plugin::Installed;

use super::readers::{self, Readers};
use super::recorded::Recorded;
use super::{fences, legacy, own, restarting, Resolved};

pub(super) const REFUSING: writing::Refusing = writing::Refusing {
    moved: SETTINGS_MOVED,
    unwritten: crate::error::codes::config::CONFIG_NOT_WRITTEN,
};

const OFFERED: [&str; 6] = [
    "the change itself",
    "what it holds now",
    "the entries it regenerates",
    "the services it restarts",
    "the services it starts",
    "the defaults it falls back to",
];

pub(super) struct Asked<'a> {
    pub(super) changing: BTreeMap<&'a str, Option<&'a str>>,
    pub(super) agreement: Option<&'a str>,
}

pub(super) async fn changed(ctx: &Ctx, asked: &Asked<'_>) -> Result<SettingsReport, Box<Problem>> {
    let manifest = ctx
        .stack
        .checked_manifest(ctx.today())
        .map_err(|err| Box::new(err.problem()))?;
    let register = crate::app::plugins::read(ctx)?;
    let installed = register.installed();
    let recorded = Recorded::of(ctx);
    let held = |name: &str| recorded.value(name).map(str::to_owned);
    let readers = readers::readers(&manifest, installed, &held);
    let scheduled = crate::scheduled::all(Some(&manifest), installed);
    for (setting, value) in &asked.changing {
        named(ctx, setting, &readers)?;
        if let Some(value) = value {
            fences::valued(setting, value)?;
            fences::timed(&scheduled, setting, value)?;
            fences::opens(&readers, setting, value)?;
            fences::answers(&readers, setting, value)?;
        }
    }
    let changing: BTreeMap<&str, Option<&str>> = asked
        .changing
        .iter()
        .filter(|(setting, value)| recorded.value(setting) != **value)
        .map(|(setting, value)| (*setting, *value))
        .collect();
    if changing.is_empty() {
        return Err(Box::new(already(&asked.changing)));
    }
    if let Some(value) = changing.get(crate::plex_link::SETTING) {
        let was = held(crate::plex_link::SETTING);
        if crate::plex_link::crosses_owner(was.as_deref(), *value) && set_up(ctx, &manifest).await {
            return Err(Box::new(owner_set_up()));
        }
    }
    let outside = super::choosing::outside(&manifest, installed, &changing, &held);
    if !outside.is_empty() {
        return Err(Box::new(super::choosing::refused(&outside)));
    }
    let settings = moves(ctx, (&manifest, installed), &changing, &held);
    let regenerates = regenerating(
        ctx,
        &manifest,
        &changing,
        (&readers, held(crate::plex_link::SETTING).as_deref()),
    );
    let after = Resolved::of(ctx, Some(&manifest), installed).changed(&changing);
    let chosen = crate::app::targets::chosen_fillers(ctx);
    let overwrites = writing::regenerated(ctx, &manifest, &register, &chosen, &after)?;
    let waiting = super::run::waiting_after(ctx, &manifest, installed, &changing);
    let (starts, deferred) = starting(ctx, (&manifest, installed), &regenerates, &waiting).await;
    let (restarts, unread) = restarting::reading(ctx, &unstarted(&regenerates, &starts)).await;
    let standing = offer(&settings, &regenerates, &restarts, &starts);
    let mut change = SettingChange {
        settings,
        regenerates,
        restarts,
        starts,
        deferred,
        applied: false,
        agreement: standing.clone(),
        unrestarted: unread,
        proved: Vec::new(),
        stopped: Vec::new(),
        unstopped: Vec::new(),
        unchecked: Vec::new(),
        unasked: None,
        waiting,
        claimed: Vec::new(),
    };
    let addressed = [change.restarts.clone(), change.starts.clone()].concat();
    let rehearsed = crate::app::engine::first::rehearsed(ctx, &addressed).await;
    (change.claimed, change.proved, change.unasked) =
        (rehearsed.claimed, rehearsed.proved, rehearsed.unasked);
    let Some(answered) = asked.agreement else {
        return Ok(only_read(ctx, &manifest, installed, change).await);
    };
    let moved = crate::agreement::differs(answered, &standing, &OFFERED);
    if !moved.is_empty() {
        return Err(Box::new(offer_moved(&changing, &moved, &change)));
    }
    if ctx.dry_run {
        return Ok(only_read(ctx, &manifest, installed, change).await);
    }
    let overwrites =
        writing::networked(ctx, &manifest, &register, &chosen, after, overwrites).await?;
    let unsettled = written(ctx, &mut change, &changing, &overwrites).await?;
    let guards = crate::app::plugins::guarding::taken(ctx, &manifest).await;
    Ok(SettingsReport {
        unsettled: crate::seed::run::left(unsettled, guards.iter()),
        guards,
        ..super::listing::report(ctx, &manifest, installed, Some(change))
    })
}

/// What `change` would come to, with each guard it would move, and nothing written.
async fn only_read(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
    installed: &[Installed],
    change: SettingChange,
) -> SettingsReport {
    SettingsReport {
        guards: crate::app::plugins::guarding::rehearsed(ctx, manifest).await,
        ..super::listing::report(ctx, manifest, installed, Some(change))
    }
}

/// Write `change`: journalled, recorded, the entries it regenerates overwritten, and what
/// reads it restarted. Answers each step after it that did not come through.
async fn written(
    ctx: &Ctx,
    change: &mut SettingChange,
    changing: &BTreeMap<&str, Option<&str>>,
    overwrites: &[writing::Overwrite],
) -> Result<Vec<Unsettled>, Box<Problem>> {
    let (Some(env), Some(paths)) = (
        ctx.settings.env_file.as_deref(),
        crate::app::targets::layout(ctx),
    ) else {
        return Err(Box::new(crate::config::store::Failure::Nowhere.problem()));
    };
    writing::unmoved(overwrites, REFUSING)?;
    let stamp = ctx.stamp();
    let mut journal: Vec<Change> = change
        .settings
        .iter()
        .map(|one| journalled(one, stamp))
        .collect();
    journal.extend(
        overwrites
            .iter()
            .map(|overwrite| overwrite.journalled(super::OPERATION, stamp)),
    );
    crate::app::recover::journalled(&paths.journal(), &journal)
        .map_err(|failure| Box::new(failure.problem()))?;
    super::store::recorded(&env.with_file_name(SETTINGS), changing)
        .map_err(|failure| Box::new(failure.problem()))?;
    writing::overwritten(ctx, overwrites, REFUSING)?;
    let trusting = change.settings.iter().filter(|one| {
        [
            super::own::DEVICE_KEY_APPS,
            super::own::DEVICE_KEY_AUTHENTICATORS,
        ]
        .contains(&one.setting.as_str())
    });
    for list in trusting {
        makers_changed(
            ctx,
            &list.setting,
            list.was.as_deref(),
            list.value.as_deref(),
        )
        .await?;
    }
    let unsettled = followed(ctx, changing).await;
    let seeded = if changing.contains_key(crate::plex_link::SETTING) {
        Box::pin(crate::seed::run::seeded(ctx, false)).await.ok()
    } else {
        None
    };
    change.applied = true;
    let addressed = [change.restarts.clone(), change.starts.clone()].concat();
    let (unrestarted, mut first) = restarting::first_started(ctx, &addressed).await;
    change.unrestarted = restarting::both(change.unrestarted.take(), unrestarted);
    if let Some(seeded) = seeded {
        first.unclaimed.extend(seeded.stopped);
        first.unstopped.extend(seeded.unstopped);
    }
    crate::app::engine::first::refused(&first)?;
    (
        change.claimed,
        change.proved,
        change.stopped,
        change.unstopped,
    ) = (first.claimed, first.proved, first.stopped, first.unstopped);
    change.unasked = first.unasked;
    change.unchecked = first.unchecked;
    Ok(unsettled)
}

/// Bring what is made from a setting `changing` moves in step with it: the dashboard's panels
/// with the search, the indexers a cross-seed tool is handed with those left out, the proxy's
/// routes with the domain, and the outside watcher's monitors
/// with the domain and the household's host. Answers each that did not come through.
async fn followed(ctx: &Ctx, changing: &BTreeMap<&str, Option<&str>>) -> Vec<Unsettled> {
    let mut unsettled = Vec::new();
    if changing.contains_key(super::own::DASHBOARD_SEARCH) {
        unsettled.extend(crate::seed::run::reshown(ctx).await);
    }
    if changing.contains_key(super::own::CROSS_SEED_EXCLUDED) {
        unsettled.extend(
            Box::pin(crate::seed::run::rehanded(ctx))
                .await
                .into_iter()
                .flatten(),
        );
    }
    let domain = changing.contains_key(super::own::DOMAIN);
    if domain {
        unsettled.extend(crate::seed::run::rerouted(ctx).await);
    }
    if domain || changing.contains_key(crate::config::HOUSEHOLD_HOST_SETTING) {
        unsettled.extend(crate::seed::run::rewatched(ctx).await);
    }
    unsettled
}

fn named(ctx: &Ctx, setting: &str, readers: &Readers) -> Result<(), Box<Problem>> {
    let held = super::Stores::of(ctx).secrets.value(setting).is_some();
    if held || readers.secrets.contains_key(setting) {
        return Err(Box::new(fences::secret(setting)));
    }
    fences::settings_takes(setting, readers.settings.contains_key(setting))
}

fn journalled(one: &SettingMove, stamp: Instant) -> Change {
    Change {
        at: stamp,
        operation: super::OPERATION.to_owned(),
        target: one.setting.clone(),
        kind: Kind::Setting {
            name: one.setting.clone(),
            previous: one.was.clone(),
            current: one.value.clone(),
            filed: None,
            default: Some(one.default.clone()),
        },
    }
}

/// Each setting `changing` moves, with what it held under `held` and the default it falls
/// back to with the change in place.
fn moves(
    ctx: &Ctx,
    (manifest, installed): (&lemonfiber_manifest::Manifest, &[crate::plugin::Installed]),
    changing: &BTreeMap<&str, Option<&str>>,
    held: &dyn Fn(&str) -> Option<String>,
) -> Vec<SettingMove> {
    let after = |name: &str| match changing.get(name) {
        Some(value) => value.map(str::to_owned),
        None => held(name),
    };
    let reading_after = readers::readers(manifest, installed, &after);
    changing
        .iter()
        .map(|(setting, value)| SettingMove {
            setting: (*setting).to_owned(),
            was: held(setting),
            value: value.map(str::to_owned),
            consequence: consequence(ctx, &reading_after, setting, *value),
            default: fallback(setting, &reading_after),
        })
        .collect()
}

/// What `setting` falls back to under `readers`: the core's own default for one of its
/// settings that has one, or else what the readers whose `needs` are met declare.
fn fallback(setting: &str, readers: &Readers) -> SettingDefault {
    if readers::whose(setting) == Owner::Core {
        if let Some(value) = super::own::unset(setting).and_then(super::own::Unset::written) {
            return SettingDefault::Core { value };
        }
    }
    let reading = readers
        .settings
        .get(setting)
        .map(Vec::as_slice)
        .unwrap_or_default();
    let declared: std::collections::BTreeSet<Option<&str>> = reading
        .iter()
        .filter(|reader| reader.met)
        .map(|reader| reader.default.as_deref())
        .collect();
    match declared.into_iter().collect::<Vec<_>>().as_slice() {
        [] | [None] => SettingDefault::Nothing,
        [Some(value)] => SettingDefault::Declared {
            value: (*value).to_owned(),
        },
        _ => SettingDefault::PerReader {
            readers: reading
                .iter()
                .map(|reader| ReaderDefault {
                    service: reader.service.clone(),
                    variable: reader.variable.clone(),
                    default: reader.default.clone(),
                    met: reader.met,
                })
                .collect(),
        },
    }
}

fn consequence(ctx: &Ctx, readers: &Readers, setting: &str, value: Option<&str>) -> Option<String> {
    if let Some(openings) = readers.openings.get(setting) {
        let on = value.is_some_and(crate::config::reads_as_on);
        return Some(super::opening::meaning(openings, on));
    }
    if readers.answering.contains(setting) {
        return super::answering::noted(readers, setting, value);
    }
    if setting == crate::plex_link::SETTING {
        return crate::plex_link::consequence(value);
    }
    if setting == own::BROWSER_PUSH {
        return (value.and_then(|value| own::switched(setting, value).ok()) == Some(true))
            .then(|| own::BROWSER_PUSH_NOTE.to_owned());
    }
    if setting == own::MEMBER_HISTORY {
        return (value.and_then(|value| own::switched(setting, value).ok()) == Some(false))
            .then(|| own::MEMBER_HISTORY_NOTE.to_owned());
    }
    if crate::outbound::behalf::switched(setting).is_some() {
        let register = crate::app::plugins::read(ctx).ok()?;
        return crate::outbound::behalf::consequence(register.installed(), setting, value);
    }
    let key = legacy::setting_key(setting)?;
    let held = ctx
        .settings
        .env_file
        .as_deref()
        .and_then(|env| crate::config::store::read(env).ok())
        .map(|file| legacy::overlaid(ctx, file))
        .unwrap_or_default();
    crate::app::configuring::consequence(ctx, &held, key, value.unwrap_or_default())
}

/// The services whose entries `changing` writes anew: each reading a setting it moves, and
/// the gate and the request service where `PLEX_LINK_MODE` moves into or out of `fronted`
/// from `linked`.
fn regenerating(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
    changing: &BTreeMap<&str, Option<&str>>,
    (readers, linked): (&Readers, Option<&str>),
) -> Vec<String> {
    let mut regenerates = readers::services(
        &changing
            .keys()
            .filter_map(|setting| readers.settings.get(*setting))
            .flatten()
            .cloned()
            .collect::<Vec<_>>(),
    );
    if let Some(value) = changing.get(crate::plex_link::SETTING) {
        let fillers = crate::app::targets::fillers_here(ctx, manifest);
        regenerates.extend(crate::plex_link::regenerating(&fillers, linked, *value));
        regenerates.sort();
        regenerates.dedup();
    }
    regenerates
}

/// Whether the request service says it is already set up; not where there is none or it
/// cannot be asked, since one that never answered was never set up by lemonfiber.
async fn set_up(ctx: &Ctx, manifest: &lemonfiber_manifest::Manifest) -> bool {
    let fillers = crate::app::targets::fillers_here(ctx, manifest);
    let asked = crate::app::targets::request_service(&fillers)
        .map(|asked| crate::app::targets::requests_as_owner(ctx, asked));
    let requests = OptionFuture::from(asked).await.flatten();
    let initialized = OptionFuture::from(requests.as_ref().map(|one| one.initialized())).await;
    initialized.is_some_and(|answer| answer.unwrap_or(false))
}

/// The refusal of entering or leaving `owner` for a request service already set up.
fn owner_set_up() -> Problem {
    Problem::new(
        OWNER_SET_UP,
        format!(
            "{} cannot enter or leave owner for a request service already set up",
            crate::plex_link::SETTING
        ),
        "The request service keeps the Plex account it was set up with as its owner, and \
         lemonfiber never sets it up again, so nothing was changed.",
        Remedy::new("Keep the mode, or move between managed and fronted, which share an owner"),
    )
    .in_state(State::Guided)
}

/// Each service of `installed` a proof its plugin owes is asked of, among `regenerates` and
/// waiting for nothing in `waiting`: the act changing what it reads starts it and asks
/// those proofs again.
fn owed_again(installed: &[Installed], regenerates: &[String], waiting: &[Waiting]) -> Vec<String> {
    installed
        .iter()
        .flat_map(Installed::owing)
        .filter(|service| regenerates.contains(service))
        .filter(|service| !waiting.iter().any(|still| still.service == *service))
        .collect()
}

/// What a change leaving `waiting` held back starts: each service it releases that a
/// running form holds, and each it regenerates that is owed a proof; and each it releases
/// that no running form holds, which the next start of such a form starts.
async fn starting(
    ctx: &Ctx,
    (manifest, installed): (&lemonfiber_manifest::Manifest, &[Installed]),
    regenerates: &[String],
    waiting: &[Waiting],
) -> (Vec<String>, Vec<String>) {
    let before = super::run::waiting(ctx, manifest, installed);
    let (formed, deferred) =
        super::forming::parted(ctx, manifest, installed, released(&before, waiting)).await;
    (
        [formed, owed_again(installed, regenerates, waiting)].concat(),
        deferred,
    )
}

/// Each of `services` not among `starts`.
fn unstarted(services: &[String], starts: &[String]) -> Vec<String> {
    services
        .iter()
        .filter(|service| !starts.contains(service))
        .cloned()
        .collect()
}

/// Every service `before` holds back that `after` no longer does.
pub(super) fn released(before: &[Waiting], after: &[Waiting]) -> Vec<String> {
    before
        .iter()
        .filter(|held| !after.iter().any(|still| still.service == held.service))
        .map(|held| held.service.clone())
        .collect()
}

fn offer(
    moves: &[SettingMove],
    regenerates: &[String],
    restarts: &[String],
    starts: &[String],
) -> String {
    let asked: Vec<&str> = moves
        .iter()
        .flat_map(|one| {
            [
                one.setting.as_str(),
                one.value.as_deref().unwrap_or_default(),
            ]
        })
        .collect();
    let was: Vec<&str> = moves
        .iter()
        .map(|one| one.was.as_deref().unwrap_or_default())
        .collect();
    let regenerates: Vec<&str> = regenerates.iter().map(String::as_str).collect();
    let restarts: Vec<&str> = restarts.iter().map(String::as_str).collect();
    let starts: Vec<&str> = starts.iter().map(String::as_str).collect();
    let defaults: Vec<String> = moves
        .iter()
        .map(|one| serde_json::to_string(&one.default).unwrap_or_default())
        .collect();
    let defaults: Vec<&str> = defaults.iter().map(String::as_str).collect();
    crate::agreement::parted(&[&asked, &was, &regenerates, &restarts, &starts, &defaults])
}

/// The names of `changing`'s settings, as one phrase.
fn listed(changing: &BTreeMap<&str, Option<&str>>) -> String {
    changing.keys().copied().collect::<Vec<_>>().join(" and ")
}

fn already(asked: &BTreeMap<&str, Option<&str>>) -> Problem {
    let settings = listed(asked);
    let holds = if asked.len() > 1 { "hold" } else { "holds" };
    let summary = if asked.values().any(Option::is_some) {
        format!("{settings} already {holds} that")
    } else {
        format!("{settings} {holds} no value of yours to take away")
    };
    Problem::new(
        ALREADY_HOLDS,
        summary,
        "Nothing was changed, and nothing needed to be.",
        Remedy::new("See what each setting holds").with_detail("lemonfiber settings"),
    )
    .in_state(State::Guided)
}

fn offer_moved(
    changing: &BTreeMap<&str, Option<&str>>,
    moved: &[&str],
    standing: &SettingChange,
) -> Problem {
    let setting = listed(changing);
    let refusal = Problem::new(
        SETTINGS_MOVED,
        format!("That change was agreed to against a different reading of {setting}"),
        format!(
            "Since it was read, {} changed, so nothing was changed. Agreeing to it now would \
             be agreeing to something nobody saw.",
            moved.join(" and ")
        ),
        Remedy::new("Read the change again, and answer the name it prints")
            .with_detail(format!("the offer standing now is {}", standing.agreement)),
    )
    .in_state(State::Guided);
    match &standing.unrestarted {
        Some(unread) => refusal.with_detail(unread),
        None => refusal,
    }
}

#[cfg(test)]
mod defaults;
