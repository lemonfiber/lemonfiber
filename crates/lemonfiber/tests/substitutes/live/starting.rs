//! An arm's stack set up and first started as an operator starts it: set up with the
//! household tier on the address the household reaches, the settings the arm names and
//! Trackarr's announce URL where its forms run Trackarr given first, brought up, seeded,
//! and each substitution put in place, seeded again and proved.

use super::core::{offer_in, strings_under, Core, Ran};
use super::door::Behind;
use super::{bridged, data_location, ports_held, step, trees, Substitution, APPLIED};

/// A stack this build sets up beneath `root` and starts with `forms`, given the protocol
/// it fetches over, its household tier published on the address the household reaches it
/// at and on loopback rather than on every interface, which the runner's own listeners
/// share, seeded, and each of
/// `substitutions` put in place once it is first seeded, seeded again and each one's
/// adapters proved, the household's address held each time to being answered by the media
/// server behind it. Nothing where the household has no address to reach it at.
///
/// # Panics
///
/// At the first step that does not come to what it should, naming it and what was said.
pub(super) fn started(
    root: &std::path::Path,
    forms: &[&str],
    protocol: &str,
    substitutions: &[Substitution],
) -> Option<Core> {
    started_with(root, (forms, &[]), protocol, substitutions)
}

/// The setting Trackarr waits for until the operator gives it: the address peers outside
/// the machine announce to.
const ANNOUNCE_URL: &str = "trackarr:announce-url";

/// The port Trackarr's tracker answers announces on.
const TRACKER_PORT: u16 = 6969;

/// Whether `forms` hold the profile the stack runs Trackarr in, as the stack this build
/// embeds declares both.
fn runs_trackarr(forms: &[&str]) -> bool {
    let stack: toml::Table = toml::from_str(lemonfiber_bundled::STACK).unwrap_or_default();
    let listed = |table: &str| {
        stack
            .get(table)
            .and_then(toml::Value::as_array)
            .cloned()
            .unwrap_or_default()
    };
    let profile = listed("service")
        .iter()
        .find(|service| service.get("id").and_then(toml::Value::as_str) == Some("trackarr"))
        .and_then(|service| service.get("profile")?.as_str().map(str::to_owned));
    assert!(profile.is_some(), "the stack runs no trackarr");
    listed("form").iter().any(|form| {
        forms.contains(
            &form
                .get("id")
                .and_then(toml::Value::as_str)
                .unwrap_or_default(),
        ) && form
            .get("profiles")
            .and_then(toml::Value::as_array)
            .is_some_and(|profiles| {
                profiles
                    .iter()
                    .any(|one| one.as_str() == profile.as_deref())
            })
    })
}

/// The VPN as setup is told of it: what the egress guard the bundle ships asks for, each
/// as `NAME=VALUE`. It is not debugged, since it holds the guard's key.
pub(super) struct Told {
    /// Each setting.
    pub(super) settings: Vec<String>,
    /// The one secret.
    pub(super) secret: String,
}

/// As [`started`], with each of `settings` given its value beside the household's address
/// before the stack is first started, and Trackarr's announce URL where the forms run it.
///
/// # Panics
///
/// At the first step that does not come to what it should, naming it and what was said.
pub(super) fn started_with(
    root: &std::path::Path,
    (forms, settings): (&[&str], &[(&str, &str)]),
    protocol: &str,
    substitutions: &[Substitution],
) -> Option<Core> {
    let ours = Core::beneath(root);
    started_by(ours, root, (forms, settings, true), protocol, substitutions)
}

/// As [`started_with`], by the lemonfiber `core` runs: where it is not `ours`, this build, its
/// household tier stays on every interface, it is given no announce URL and the household's
/// address is not asked, since a release may do none of these.
///
/// # Panics
///
/// At the first step that does not come to what it should, naming it and what was said.
pub(super) fn started_by(
    core: Core,
    root: &std::path::Path,
    asked: (&[&str], &[(&str, &str)], bool),
    protocol: &str,
    substitutions: &[Substitution],
) -> Option<Core> {
    let (forms, _, ours) = asked;
    let core = brought_up(core, root, asked, protocol, None)?;
    substituted(&core, substitutions);
    if ours && !substitutions.is_empty() {
        household_answered(&core, forms, &trees(substitutions));
    }
    Some(core)
}

/// As [`started_by`], nothing substituted, with the VPN on and its guard given what `vpn`
/// holds at setup, or declined where it is nothing.
///
/// # Panics
///
/// At the first step that does not come to what it should, naming it and what was said.
pub(super) fn brought_up(
    core: Core,
    root: &std::path::Path,
    (forms, settings, ours): (&[&str], &[(&str, &str)], bool),
    protocol: &str,
    vpn: Option<&Told>,
) -> Option<Core> {
    let media = data_location(root);
    let media = media.to_string_lossy();
    let guarded = vpn.is_some().to_string();
    let mut setup = vec![
        "setup",
        "--yes",
        "--protocols",
        protocol,
        "--data-location",
        &media,
        "--library",
        "docker",
        "--vpn",
        &guarded,
        "--household",
        "true",
        "--autostart",
        "false",
    ];
    let mut withheld = Vec::new();
    if let Some(told) = vpn {
        for setting in &told.settings {
            setup.extend(["--vpn-setting", setting.as_str()]);
        }
        setup.extend(["--vpn-secret", told.secret.as_str()]);
        withheld.push(told.secret.as_str());
        withheld.extend(told.secret.split_once('=').map(|(_, value)| value));
    }
    let set_up = core.withholding(&setup, "", &withheld);
    assert!(
        strings_under(&set_up.said, "outcome")
            .iter()
            .any(|outcome| outcome == APPLIED),
        "setup was not applied:\n{}",
        set_up.printed
    );
    if ours {
        waits_for_a_yes(&core, &set_up);
    }
    let household = bridged();
    assert!(household.is_some(), "no address the household reaches");
    let household = household?;
    let announced = format!("http://{household}:{TRACKER_PORT}/announce");
    let announcing = (ours && runs_trackarr(forms)).then_some((ANNOUNCE_URL, announced.as_str()));
    let addressed: Vec<String> =
        std::iter::once((lemonfiber_manifest::container::LAN_HOST, household.as_str()))
            .chain(announcing)
            .chain(settings.iter().copied())
            .map(|(setting, value)| format!("{setting}={value}"))
            .collect();
    let mut set = vec!["settings", "set"];
    set.extend(addressed.iter().map(String::as_str));
    step(&core.agreed(&set), "the household's address");
    if ours {
        let key = lemonfiber_core::config::LAN_BIND_KEY;
        step(
            &core.agreed(&["config", "set", key, household.as_str()]),
            "the household tier on the household's address",
        );
    }
    let mut up = vec!["up"];
    up.extend(forms);
    let started = core.approved_installs(&up);
    assert!(
        started.succeeded,
        "up failed:\n{}\nwhat holds the host's ports:\n{}",
        started.printed,
        ports_held()
    );
    step(&core.run(&["seed"], ""), "seed");
    if ours {
        household_answered(&core, forms, &[]);
    }
    Some(core)
}

/// The form setup starts.
const SETS_UP: &str = "tv";

/// Hold a setup nobody was there to agree in, on a machine that never ran a part, to the
/// answer `up` gives of the same form: the offer that waits for a yes, and the code.
///
/// # Panics
///
/// Where setup names no offer, or another, or ends with another code.
fn waits_for_a_yes(core: &Core, set_up: &Ran) {
    let up = core.run(&["up", SETS_UP], "");
    let offered = offer_in(&set_up.said);
    assert!(
        offered.is_some(),
        "setup names no offer:\n{}",
        set_up.printed
    );
    assert_eq!(offered, offer_in(&up.said), "{}", set_up.printed);
    assert!(!set_up.succeeded, "{}", set_up.printed);
    assert_eq!(set_up.code, up.code, "{}", set_up.printed);
}

/// Hold the household's address of the stack `core` runs with `forms` to being answered by the
/// media server behind it, each substitute put in place checked out at one of `trees`. Nothing
/// where none of `forms` runs the guard.
///
/// # Panics
///
/// Where it is not, with what was answered last.
pub(super) fn household_answered(core: &Core, forms: &[&str], trees: &[std::path::PathBuf]) {
    if let Some(behind) = Behind::of(core, forms, trees) {
        behind.answers();
    }
}

/// Each of `substitutions` put in place in the seeded stack of `core`, which is then seeded
/// again and each one's adapters proved.
///
/// # Panics
///
/// At the first step that does not come to what it should, naming it and what was said.
pub(super) fn substituted(core: &Core, substitutions: &[Substitution]) {
    for substitution in substitutions {
        let made = substitution.made(core);
        assert!(made.is_ok(), "{made:?}");
    }
    if !substitutions.is_empty() {
        step(&core.run(&["seed"], ""), "seed after the substitutions");
    }
    for substitution in substitutions {
        step(
            &core.agreed(&["plugin", "prove", &substitution.plugin]),
            "conformance",
        );
    }
}
