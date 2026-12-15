//! The substitutes each named capability is proved by, as `substitutes.toml` pins them.
//!
//! Run as it is, it holds the file to its shape: every arm names one of those capabilities,
//! a substitute other than the plugin the bundle fills that capability with, or than one
//! the bundle carries none of for a capability only the core asks, and a pin a checkout
//! can be made at. Run by the substitutes job with `SUBSTITUTE_ARM` naming one arm,
//! `SUBSTITUTE_TREE` a checkout of its origin at its revision and, where the bundle
//! carries no plugin the arm stands in for, `SUBSTITUTE_OUTSIDE_TREE` a checkout of that
//! one, it holds each checkout to what the arm says it is.

mod live;
mod withheld;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// The arm the job runs, where it runs one.
const ARM: &str = "SUBSTITUTE_ARM";

/// Where the job checked the arm's substitute out.
const TREE: &str = "SUBSTITUTE_TREE";

/// Where the job checked out the plugin the arm stands in for, where the bundle carries
/// none.
const OUTSIDE_TREE: &str = "SUBSTITUTE_OUTSIDE_TREE";

/// The capabilities a substitute proves.
const NAMED: [&str; 4] = [SERVES, SEARCHES, CURATES, live::IDENTIFIES];

/// The capability an indexer fills.
const SEARCHES: &str = lemonfiber_contract::capabilities::indexer::search::CAPABILITY;

/// The further capabilities an arm proves, each as those [`NAMED`] are proved, none of
/// whose fillers files media, so an arm proving one names no media type.
const FURTHER: [&str; 5] = [SOLVES, FRONTS, SHOWS, SYNCS, WATCHES];

/// The capability a proxy fills.
const FRONTS: &str = lemonfiber_contract::capabilities::proxy::front::CAPABILITY;

/// The capability a dashboard fills.
const SHOWS: &str = lemonfiber_contract::capabilities::dashboard::show::CAPABILITY;

/// The capability a quality sync fills.
const SYNCS: &str = lemonfiber_contract::capabilities::quality::sync::CAPABILITY;

/// The capability the outside watcher fills.
const WATCHES: &str = lemonfiber_contract::capabilities::status::watch::CAPABILITY;

/// The part each capability the core applies a table to is proved through.
const APPLIED: [(&str, &live::applied::Part); 4] = [
    (FRONTS, &live::applied::FRONTED),
    (SHOWS, &live::applied::SHOWN),
    (SYNCS, &live::applied::SYNCED),
    (WATCHES, &live::applied::WATCHED),
];

/// The capability a challenge solver fills.
const SOLVES: &str = lemonfiber_contract::capabilities::indexer::proxy::CAPABILITY;

/// The download capabilities an arm proves, each as those [`NAMED`] are proved, with the
/// downloads its arm runs with.
const DOWNLOADS: [(&str, &live::Downloads); 2] = [
    ("download.usenet", &live::USENET),
    ("download.torrent", &live::TORRENT),
];

/// The workflow that runs every arm, from the workspace's root.
const WORKFLOW: &str = ".github/workflows/substitutes.yml";

/// The capability a media server fills.
const SERVES: &str = lemonfiber_manifest::container::MEDIA_SERVE;

/// The capability whose substitute may run unclaimed.
const CLAIMABLE: &str = SERVES;

/// The forms a media server standing in is started with where no household request is run
/// for its media type: the library alone.
const SERVING_ALONE: &[&str] = &["library"];

/// Where every first-party plugin's repository lives, before its id.
const ORIGINS: &str = "https://github.com/lemonfiber-plugins/";

/// One arm, as the file pins it.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Substitute {
    arm: String,
    capability: String,
    plugin: String,
    origin: String,
    revision: String,
    stands_in_for: String,
    media_type: Option<String>,
    claimed: bool,
    #[serde(default)]
    settings: BTreeMap<String, String>,
    with: Option<String>,
    outside: Option<Outside>,
}

/// Where the plugin an arm stands in for is pinned, where the bundle carries none.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Outside {
    origin: String,
    revision: String,
}

/// One curator the bundle pins, run live through its own request flow.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Curator {
    arm: String,
    plugin: String,
    origin: String,
    revision: String,
    media_type: String,
}

/// The file.
#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Pinned {
    schema: u32,
    substitute: Vec<Substitute>,
    #[serde(default)]
    curator: Vec<Curator>,
}

impl Pinned {
    /// Every arm's name, a substitute's and a curator's.
    fn arms(&self) -> Vec<&str> {
        self.substitute
            .iter()
            .map(|one| one.arm.as_str())
            .chain(self.curator.iter().map(|one| one.arm.as_str()))
            .collect()
    }
}

/// The capability a curator arm proves.
const CURATES: &str = "library.curate";

impl Substitute {
    /// It put in place, given the settings the file names for it.
    fn substitution(&self) -> live::Substitution {
        live::Substitution {
            plugin: self.plugin.clone(),
            capability: self.capability.clone(),
            also: Vec::new(),
            stands_in_for: self.stands_in_for.clone(),
            settings: self
                .settings
                .iter()
                .map(|(setting, value)| (setting.clone(), value.clone()))
                .collect(),
            outside: self.outside.as_ref().map(|_| live::Outside {
                substitute: checkout(TREE),
                stands_in_for: checkout(OUTSIDE_TREE),
            }),
        }
    }
}

/// The checkout the job names in `variable`, or none where it names none.
fn checkout(variable: &str) -> PathBuf {
    std::env::var(variable)
        .map(PathBuf::from)
        .unwrap_or_default()
}

/// Each test that runs an arm, by what the arm stands in for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Runner {
    /// A curator the bundle pins, through its own media's household request.
    Curator,
    /// A curator standing in for the bundle's.
    Curating,
    /// A media server standing in, its upstream claimed.
    Serving,
    /// A media server standing in whose upstream is claimed against an account outside the
    /// house, run unclaimed.
    ServingUnclaimed,
    /// An identity source standing in.
    Identifying,
    /// A challenge solver standing in.
    Solving,
    /// A download client standing in.
    Downloading,
    /// An indexer standing in.
    Searching,
    /// A curator standing in beside a download client standing in.
    Together,
    /// A part the core applies a table to standing in.
    Applied,
}

/// Each runner, with the test it is.
const RUNNERS: [(Runner, &str); 10] = [
    (
        Runner::Curator,
        "a_curator_arm_carries_a_household_request_to_a_grab_and_undoes_it",
    ),
    (
        Runner::Curating,
        "a_curator_standing_in_carries_a_household_request_to_a_grab_and_undoes_it",
    ),
    (
        Runner::Serving,
        "a_media_server_standing_in_holds_a_title_written_into_the_library_it_was_furnished_and_undoes_it",
    ),
    (
        Runner::ServingUnclaimed,
        "a_media_server_claimed_outside_the_house_is_installed_unclaimed_and_read_as_held_by_nobody",
    ),
    (
        Runner::Identifying,
        "an_identity_source_standing_in_holds_the_member_whose_request_reaches_a_grab_and_undoes_it",
    ),
    (
        Runner::Solving,
        "a_solver_standing_in_is_told_to_the_indexer_and_fetches_only_pages_outside",
    ),
    (
        Runner::Downloading,
        "a_download_client_standing_in_takes_a_household_requests_grab_and_is_paused_and_resumed",
    ),
    (
        Runner::Searching,
        "an_indexer_standing_in_carries_a_household_request_to_a_grab_and_undoes_it",
    ),
    (
        Runner::Together,
        "a_curator_and_a_download_client_standing_in_together_carry_a_request_to_the_clients_queue_and_undo_it",
    ),
    (
        Runner::Applied,
        "a_part_standing_in_serves_the_table_the_core_applies_to_it_and_undoes_it",
    ),
];

impl Substitute {
    /// The test that runs it, or nothing where no test does.
    fn runner(&self) -> Option<Runner> {
        if self.with.is_some() {
            return (self.capability == CURATES).then_some(Runner::Together);
        }
        match self.capability.as_str() {
            SERVES if self.claimed => Some(Runner::Serving),
            SERVES => Some(Runner::ServingUnclaimed),
            CURATES => Some(Runner::Curating),
            live::IDENTIFIES => Some(Runner::Identifying),
            SOLVES => Some(Runner::Solving),
            SEARCHES => Some(Runner::Searching),
            other if downloading(other).is_some() => Some(Runner::Downloading),
            other if applying(other).is_some() => Some(Runner::Applied),
            _ => None,
        }
    }
}

/// The downloads an arm proving `capability` runs with, where it is a download capability.
fn downloading(capability: &str) -> Option<&'static live::Downloads> {
    DOWNLOADS
        .iter()
        .find(|(one, _)| *one == capability)
        .map(|(_, downloads)| *downloads)
}

/// The part an arm proving `capability` is proved through, where the core applies a table
/// to its filler.
fn applying(capability: &str) -> Option<&'static live::applied::Part> {
    APPLIED
        .iter()
        .find(|(one, _)| *one == capability)
        .map(|(_, part)| *part)
}

/// The arm the job runs and the substitute it pins, where `runner` runs it, or nothing
/// where the job runs no such arm.
///
/// # Panics
///
/// Where the file does not read.
fn ran_by(runner: Runner) -> Option<(String, Substitute)> {
    let arm = std::env::var(ARM).ok()?;
    let pinned = read::<Pinned>(&root().join("substitutes.toml"));
    assert!(pinned.is_ok(), "{pinned:?}");
    let one = pinned
        .ok()?
        .substitute
        .into_iter()
        .find(|one| one.arm == arm && one.runner() == Some(runner))?;
    Some((arm, one))
}

/// The arm the job runs and the substitute it pins, where `runner` runs it, and the
/// household request run for its media type, or nothing where the job runs no such arm.
///
/// # Panics
///
/// Where the file does not read, or no household request is run for the arm's media type.
fn standing_in(runner: Runner) -> Option<(String, Substitute, &'static live::Asked)> {
    let (arm, one) = ran_by(runner)?;
    let asked = live::ASKED
        .iter()
        .find(|asked| Some(asked.media) == one.media_type.as_deref());
    assert!(asked.is_some(), "{one:?}");
    Some((arm, one, asked?))
}

/// The workspace's root, where the file is.
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The TOML document at `path`, read as `T`, or why it does not read.
fn read<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T, String> {
    let written =
        std::fs::read_to_string(path).map_err(|why| format!("{}: {why}", path.display()))?;
    toml::from_str(&written).map_err(|why| format!("{}: {why}", path.display()))
}

/// The pins, and the document at `beside`, both read.
fn read_with(beside: &Path) -> Result<(Pinned, toml::Value), String> {
    Ok((read(&root().join("substitutes.toml"))?, read(beside)?))
}

/// The strings the array at `key` of `table` holds.
fn strings<'a>(table: &'a toml::Value, key: &str) -> Vec<&'a str> {
    table
        .get(key)
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(toml::Value::as_str)
        .collect()
}

/// The capabilities the bundle's plugin `id` fills by default.
fn fills<'a>(bundle: &'a toml::Value, id: &str) -> Vec<&'a str> {
    bundle
        .get("plugin")
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten()
        .filter(|plugin| plugin.get("id").and_then(toml::Value::as_str) == Some(id))
        .flat_map(|plugin| strings(plugin, "fills"))
        .collect()
}

/// The revision the bundle pins its plugin `id` at.
fn bundled_at<'a>(bundle: &'a toml::Value, id: &str) -> Option<&'a str> {
    pinned_in(bundle, "plugin", id)
}

/// The revision the bundle's `table` pins the plugin `id` at.
fn pinned_in<'a>(bundle: &'a toml::Value, table: &str, id: &str) -> Option<&'a str> {
    bundle
        .get(table)
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten()
        .find(|plugin| plugin.get("id").and_then(toml::Value::as_str) == Some(id))
        .and_then(|plugin| plugin.get("revision"))
        .and_then(toml::Value::as_str)
}

/// Whether `revision` is a full commit, written as git writes it.
fn full_commit(revision: &str) -> bool {
    revision.len() == 40
        && revision
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

#[test]
fn every_arm_stands_a_substitute_in_for_what_the_bundle_fills_the_capability_with() {
    let read = read_with(&root().join("assets/plugins/bundle/bundle.toml"));
    assert!(read.is_ok(), "{read:?}");
    let Ok((pinned, bundle)) = read else {
        return;
    };
    assert_eq!(pinned.schema, 1);
    let mut arms = BTreeSet::new();
    for one in &pinned.substitute {
        assert!(arms.insert(one.arm.as_str()), "{} is named twice", one.arm);
        assert!(
            NAMED.contains(&one.capability.as_str())
                || FURTHER.contains(&one.capability.as_str())
                || downloading(&one.capability).is_some(),
            "{one:?}"
        );
        assert_eq!(
            one.media_type.is_none(),
            FURTHER.contains(&one.capability.as_str()),
            "{one:?}: an arm names a media type where its capability's filler files media"
        );
        assert_ne!(one.plugin, one.stands_in_for, "{one:?}");
        match &one.outside {
            None => assert!(
                fills(&bundle, &one.stands_in_for).contains(&one.capability.as_str()),
                "{one:?}"
            ),
            Some(outside) => {
                assert!(
                    bundled_at(&bundle, &one.stands_in_for).is_none()
                        && pinned_in(&bundle, "offered", &one.stands_in_for).is_none(),
                    "{one:?}: the bundle carries {}",
                    one.stands_in_for
                );
                assert!(
                    lemonfiber_core::filling::ASKED_BY_THE_CORE_ALONE
                        .contains(&one.capability.as_str()),
                    "{one:?}: only what the core alone asks is filled outside the bundle"
                );
                assert_eq!(
                    outside.origin,
                    format!("{ORIGINS}{}", one.stands_in_for),
                    "{one:?}"
                );
                assert!(full_commit(&outside.revision), "{one:?}");
                assert!(one.with.is_none(), "{one:?}");
            }
        }
        assert_eq!(one.origin, format!("{ORIGINS}{}", one.plugin), "{one:?}");
        assert!(full_commit(&one.revision), "{one:?}");
        assert!(
            one.arm
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte == b'-'),
            "{one:?}"
        );
        assert!(one.claimed || one.capability == CLAIMABLE, "{one:?}");
        if let Some(offered) = pinned_in(&bundle, "offered", &one.plugin) {
            assert_eq!(
                offered, one.revision,
                "{one:?}: the bundle offers it at {offered}"
            );
        }
        if let Some(with) = &one.with {
            let beside = pinned.substitute.iter().find(|other| &other.arm == with);
            assert!(
                one.capability == CURATES
                    && beside
                        .is_some_and(|other| other.with.is_none()
                            && downloading(&other.capability).is_some()),
                "{one:?}: {with} is not the arm of a download client standing in alone"
            );
        }
    }
}

#[test]
fn every_curator_arm_runs_a_curator_the_bundle_pins_at_its_pin() {
    let read = read_with(&root().join("assets/plugins/bundle/bundle.toml"));
    assert!(read.is_ok(), "{read:?}");
    let Ok((pinned, bundle)) = read else {
        return;
    };
    let arms = pinned.arms();
    let named: BTreeSet<&str> = arms.iter().copied().collect();
    assert_eq!(named.len(), arms.len(), "an arm is named twice: {arms:?}");
    for one in &pinned.curator {
        assert!(fills(&bundle, &one.plugin).contains(&CURATES), "{one:?}");
        assert_eq!(
            bundled_at(&bundle, &one.plugin),
            Some(one.revision.as_str()),
            "{one:?}"
        );
        assert_eq!(one.origin, format!("{ORIGINS}{}", one.plugin), "{one:?}");
        assert!(
            live::ASKED
                .iter()
                .any(|asked| asked.media == one.media_type),
            "{one:?}: no household request is run for {}",
            one.media_type
        );
    }
}

#[test]
fn a_revision_is_a_full_commit_and_nothing_else() {
    assert!(full_commit(&"0a".repeat(20)));
    for revision in [
        "0a".repeat(19),
        "0A".repeat(20),
        "g".repeat(40),
        "main".to_owned(),
    ] {
        assert!(!full_commit(&revision), "{revision}");
    }
}

/// The values a service of `manifest` takes the setting `setting` as, none naming every
/// value, or nothing where no service takes it.
fn taking<'a>(manifest: &'a toml::Value, setting: &str) -> Option<Vec<&'a str>> {
    manifest
        .get("service")
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|service| service.get("env").and_then(toml::Value::as_table))
        .flat_map(|env| env.values())
        .find(|variable| variable.get("setting").and_then(toml::Value::as_str) == Some(setting))
        .map(|variable| strings(variable, "one_of"))
}

#[test]
fn a_setting_is_taken_as_the_values_a_service_names_for_it() {
    let manifest: Result<toml::Value, _> = toml::from_str(
        r#"
        [[service]]
        id = "upstream"
        [[service]]
        id = "adapter"
        [service.env]
        LOOKUP = { setting = "plugin:lookup", default = "off", one_of = ["off", "on"] }
        WAIT = { setting = "plugin:wait", default = "60" }
        KEY = { secret = "key" }
        "#,
    );
    assert!(manifest.is_ok(), "{manifest:?}");
    let Ok(manifest) = manifest else {
        return;
    };
    assert_eq!(taking(&manifest, "plugin:lookup"), Some(vec!["off", "on"]));
    assert_eq!(taking(&manifest, "plugin:wait"), Some(Vec::new()));
    assert_eq!(taking(&manifest, "plugin:key"), None);
}

#[test]
fn the_arm_the_job_runs_is_the_substitute_its_checkout_holds() {
    let (Ok(arm), Ok(tree)) = (std::env::var(ARM), std::env::var(TREE)) else {
        return;
    };
    let read = read_with(&Path::new(&tree).join("plugin.toml"));
    assert!(read.is_ok(), "{arm}: {read:?}");
    let Ok((pinned, manifest)) = read else {
        return;
    };
    if let Some(one) = pinned.substitute.iter().find(|one| one.arm == arm) {
        for (setting, value) in &one.settings {
            let taken = taking(&manifest, setting);
            assert!(
                taken
                    .as_ref()
                    .is_some_and(|values| values.is_empty() || values.contains(&value.as_str())),
                "{arm}: {} takes {setting} = {value:?} as {taken:?}",
                one.plugin
            );
        }
    }
    let one = pinned
        .substitute
        .iter()
        .find(|one| one.arm == arm)
        .map(|one| {
            (
                one.plugin.as_str(),
                one.capability.as_str(),
                one.media_type.as_deref(),
            )
        })
        .or_else(|| {
            pinned
                .curator
                .iter()
                .find(|one| one.arm == arm)
                .map(|one| (one.plugin.as_str(), CURATES, Some(one.media_type.as_str())))
        });
    assert!(one.is_some(), "substitutes.toml has no arm {arm}");
    let Some((plugin, capability, media_type)) = one else {
        return;
    };
    assert_eq!(
        manifest
            .get("plugin")
            .and_then(|plugin| plugin.get("id"))
            .and_then(toml::Value::as_str),
        Some(plugin),
        "{arm}"
    );
    let providing = manifest
        .get("service")
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten()
        .find(|service| strings(service, "provides").contains(&capability));
    assert!(
        providing.is_some(),
        "{arm}: no service of {plugin} provides {capability}"
    );
    let files = providing.map(|service| strings(service, "media_types"));
    assert!(
        files.as_ref().is_some_and(|files| match media_type {
            Some(media_type) => files.is_empty() || files.contains(&media_type),
            None => files.is_empty(),
        }),
        "{arm}: {plugin} files {files:?}, not {media_type:?}"
    );
    if let Some(one) = pinned
        .substitute
        .iter()
        .find(|one| one.arm == arm && one.outside.is_some())
    {
        stood_in_for(&arm, one);
    }
}

/// The checkout of the plugin `one` stands in for, where the bundle carries none, held to
/// being that plugin and providing the capability `one` proves.
///
/// # Panics
///
/// Where the checkout holds no manifest, or one of another plugin or not providing it.
fn stood_in_for(arm: &str, one: &Substitute) {
    let outside = read::<toml::Value>(&checkout(OUTSIDE_TREE).join("plugin.toml"));
    assert!(outside.is_ok(), "{arm}: {outside:?}");
    let Ok(outside) = outside else {
        return;
    };
    assert_eq!(
        outside
            .get("plugin")
            .and_then(|plugin| plugin.get("id"))
            .and_then(toml::Value::as_str),
        Some(one.stands_in_for.as_str()),
        "{arm}"
    );
    assert!(
        outside
            .get("service")
            .and_then(toml::Value::as_array)
            .into_iter()
            .flatten()
            .any(|service| strings(service, "provides").contains(&one.capability.as_str())),
        "{arm}: no service of {} provides {}",
        one.stands_in_for,
        one.capability
    );
}

#[test]
fn the_workflow_runs_one_job_for_every_arm_and_no_other() {
    let pinned = read::<Pinned>(&root().join("substitutes.toml"));
    let written = std::fs::read_to_string(root().join(WORKFLOW));
    assert!(pinned.is_ok() && written.is_ok(), "{pinned:?} {written:?}");
    let (Ok(pinned), Ok(written)) = (pinned, written) else {
        return;
    };
    let workflow: Result<serde_norway::Value, _> = serde_norway::from_str(&written);
    assert!(workflow.is_ok(), "{workflow:?}");
    let Ok(workflow) = workflow else {
        return;
    };
    let mut run: Vec<&str> = workflow
        .get("jobs")
        .and_then(|jobs| jobs.get("arm"))
        .and_then(|arm| arm.get("strategy"))
        .and_then(|strategy| strategy.get("matrix"))
        .and_then(|matrix| matrix.get("arm"))
        .and_then(serde_norway::Value::as_sequence)
        .into_iter()
        .flatten()
        .filter_map(serde_norway::Value::as_str)
        .collect();
    let mut arms = pinned.arms();
    run.sort_unstable();
    arms.sort_unstable();
    assert_eq!(run, arms);
}

#[test]
fn a_curator_arm_carries_a_household_request_to_a_grab_and_undoes_it() {
    let Ok(arm) = std::env::var(ARM) else {
        return;
    };
    let pinned = read::<Pinned>(&root().join("substitutes.toml"));
    assert!(pinned.is_ok(), "{pinned:?}");
    let Ok(pinned) = pinned else {
        return;
    };
    let Some(curator) = pinned.curator.iter().find(|one| one.arm == arm) else {
        return;
    };
    let asked = live::ASKED
        .iter()
        .find(|asked| asked.media == curator.media_type);
    assert!(asked.is_some(), "{curator:?}");
    let Some(asked) = asked else {
        return;
    };
    live::run(&scratch(&arm), asked, &live::USENET, &[]);
}

#[test]
fn a_curator_standing_in_carries_a_household_request_to_a_grab_and_undoes_it() {
    let Some((arm, one, asked)) = standing_in(Runner::Curating) else {
        return;
    };
    live::run(&scratch(&arm), asked, &live::USENET, &[one.substitution()]);
}

/// The media-serving arm the job runs, where `runner` runs it, with the forms its stack is
/// started with.
///
/// # Panics
///
/// Where the file does not read, or the arm names no media type.
fn serving(runner: Runner) -> Option<(String, Substitute, &'static [&'static str])> {
    let (arm, one) = ran_by(runner)?;
    assert!(one.media_type.is_some(), "{one:?}");
    let forms = live::ASKED
        .iter()
        .find(|asked| Some(asked.media) == one.media_type.as_deref())
        .map_or(SERVING_ALONE, |asked| asked.forms);
    Some((arm, one, forms))
}

#[test]
fn a_media_server_standing_in_holds_a_title_written_into_the_library_it_was_furnished_and_undoes_it(
) {
    let Some((arm, one, forms)) = serving(Runner::Serving) else {
        return;
    };
    let Some(media) = one.media_type.as_deref() else {
        return;
    };
    live::serving::run(&scratch(&arm), media, forms, &one.substitution());
}

#[test]
fn a_media_server_claimed_outside_the_house_is_installed_unclaimed_and_read_as_held_by_nobody() {
    let Some((arm, _, forms)) = serving(Runner::ServingUnclaimed) else {
        return;
    };
    let tree = std::env::var(TREE);
    assert!(tree.is_ok(), "{arm} names no checkout in {TREE}");
    let Ok(tree) = tree else {
        return;
    };
    live::serving::unclaimed(&scratch(&arm), forms, Path::new(&tree));
}

#[test]
fn an_identity_source_standing_in_holds_the_member_whose_request_reaches_a_grab_and_undoes_it() {
    let Some((arm, one, asked)) = standing_in(Runner::Identifying) else {
        return;
    };
    live::run(&scratch(&arm), asked, &live::USENET, &[one.substitution()]);
}

#[test]
fn a_solver_standing_in_is_told_to_the_indexer_and_fetches_only_pages_outside() {
    let Some((arm, one)) = ran_by(Runner::Solving) else {
        return;
    };
    live::solving::run(&scratch(&arm), &one.substitution());
}

/// The directory `arm` runs its stack beneath, emptied of any earlier run's.
fn scratch(arm: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("lemonfiber-arm-{arm}"));
    let _ = std::fs::remove_dir_all(&root);
    root
}

#[test]
fn a_download_client_standing_in_takes_a_household_requests_grab_and_is_paused_and_resumed() {
    let Some((arm, one, asked)) = standing_in(Runner::Downloading) else {
        return;
    };
    let downloads = downloading(&one.capability);
    assert!(downloads.is_some(), "{one:?}");
    let Some(downloads) = downloads else {
        return;
    };
    live::run(&scratch(&arm), asked, downloads, &[one.substitution()]);
}

#[test]
fn a_curator_and_a_download_client_standing_in_together_carry_a_request_to_the_clients_queue_and_undo_it(
) {
    let Some((arm, one, asked)) = standing_in(Runner::Together) else {
        return;
    };
    let pinned = read::<Pinned>(&root().join("substitutes.toml"));
    let beside = pinned.ok().and_then(|pinned| {
        pinned
            .substitute
            .into_iter()
            .find(|other| Some(&other.arm) == one.with.as_ref())
    });
    let downloads = beside
        .as_ref()
        .and_then(|other| downloading(&other.capability));
    assert!(downloads.is_some(), "{one:?}: {beside:?}");
    let (Some(beside), Some(downloads)) = (beside, downloads) else {
        return;
    };
    live::run(
        &scratch(&arm),
        asked,
        downloads,
        &[one.substitution(), beside.substitution()],
    );
}

#[test]
fn a_part_standing_in_serves_the_table_the_core_applies_to_it_and_undoes_it() {
    let Some((arm, one)) = ran_by(Runner::Applied) else {
        return;
    };
    let part = applying(&one.capability);
    assert!(part.is_some(), "{one:?}");
    let Some(part) = part else {
        return;
    };
    live::applied::run(&scratch(&arm), part, &one.substitution());
}

#[test]
fn an_indexer_standing_in_carries_a_household_request_to_a_grab_and_undoes_it() {
    let Some((arm, one, asked)) = standing_in(Runner::Searching) else {
        return;
    };
    live::run(&scratch(&arm), asked, &live::USENET, &[one.substitution()]);
}

/// The body of the test `name` in this file, up to the next test, or nothing where it has
/// none.
fn body_of<'a>(written: &'a str, name: &str) -> Option<&'a str> {
    let (_, from) = written.split_once(&format!("fn {name}("))?;
    Some(from.split("#[test]").next().unwrap_or(from))
}

#[test]
fn every_arm_the_workflow_runs_is_run_by_a_test_that_takes_it() {
    let pinned = read::<Pinned>(&root().join("substitutes.toml"));
    let written = std::fs::read_to_string(root().join(file!()));
    assert!(pinned.is_ok() && written.is_ok(), "{pinned:?} {written:?}");
    let (Ok(pinned), Ok(written)) = (pinned, written) else {
        return;
    };
    let unrun: Vec<&str> = pinned
        .substitute
        .iter()
        .filter(|one| one.runner().is_none())
        .map(|one| one.arm.as_str())
        .collect();
    assert!(unrun.is_empty(), "no test runs {unrun:?}");
    for (runner, name) in RUNNERS {
        let taking = body_of(&written, name);
        let selected = if runner == Runner::Curator {
            "pinned.curator".to_owned()
        } else {
            format!("(Runner::{runner:?})")
        };
        assert!(
            taking.is_some_and(|body| body.contains(selected.as_str())),
            "{runner:?}: no test {name} takes its arm by {selected}"
        );
    }
}
