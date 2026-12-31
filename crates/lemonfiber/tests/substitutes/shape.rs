//! `substitutes.toml` held to its shape against the bundle and the workflow, and the
//! checkout the job makes of an arm's substitute held to what the arm says it is.

use std::collections::BTreeSet;
use std::path::Path;

use super::{
    bundled_at, downloading, fills, installed_by_no_arm, live, pinned_in, read, read_with, root,
    strings, Pinned, APPLIED, ARM, ASKING, BUNDLE, CLAIMABLE, CURATES, FURTHER, GUARDS, NAMED,
    OFFERED, ORIGINS, SERVES, SOURCES, TREE, WORKFLOW,
};

/// Whether `revision` is a full commit, written as git writes it.
fn full_commit(revision: &str) -> bool {
    revision.len() == 40
        && revision
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

#[test]
fn every_arm_stands_a_substitute_in_for_what_the_bundle_fills_the_capability_with() {
    let read = read_with(&root().join(BUNDLE));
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
                || ASKING.contains(&one.capability.as_str())
                || downloading(&one.capability).is_some()
                || one.capability == GUARDS
                || one.capability == SOURCES,
            "{one:?}"
        );
        let minted: BTreeSet<&str> = one.minted.iter().map(String::as_str).collect();
        assert_eq!(
            minted.len(),
            one.minted.len(),
            "{one:?}: a secret is minted twice"
        );
        assert!(
            minted.is_empty() || one.capability == GUARDS,
            "{one:?}: only an egress guard's arm starts a peer that mints a secret"
        );
        assert_eq!(
            one.media_type.is_none(),
            FURTHER.contains(&one.capability.as_str()),
            "{one:?}: an arm names a media type where its capability's filler files media"
        );
        assert_ne!(one.plugin, one.other(), "{one:?}");
        assert_ne!(
            one.stands_in_for.is_some(),
            one.runs_beside.is_some(),
            "{one:?}: an arm stands in for one plugin or runs beside one"
        );
        let shelved = one
            .media_type
            .as_deref()
            .is_some_and(|media| lemonfiber_core::door::SHELF_MEDIA.contains(&media));
        assert_eq!(
            one.runs_beside.is_some(),
            one.capability == SERVES && shelved,
            "{one:?}: a media server runs beside another where it serves nothing watched"
        );
        if pinned_in(&bundle, "offered", one.other()).is_some() {
            assert!(
                lemonfiber_core::filling::ASKED_BY_THE_CORE.contains(&one.capability.as_str()),
                "{one:?}: only what the core asks is stood in for where the bundle offers it"
            );
            assert!(one.with.is_none(), "{one:?}");
        } else {
            assert!(
                fills(&bundle, one.other()).contains(&one.capability.as_str()),
                "{one:?}"
            );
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
        if lemonfiber_contract::capabilities::AWAITING_A_BUNDLED_CLAIMANT
            .contains(&one.capability.as_str())
        {
            assert!(
                bundled_at(&bundle, &one.plugin).is_some()
                    || pinned_in(&bundle, "offered", &one.plugin).is_some(),
                "{one:?}: a part stands in for a capability no bundled part declares only where \
                 the bundle ships or offers it"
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
    let read = read_with(&root().join(BUNDLE));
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

/// Whether `manifest` declares the secret `id` as one only the operator holds, which
/// lemonfiber does not mint.
fn held_by_the_operator(manifest: &toml::Value, id: &str) -> bool {
    manifest
        .get("secret")
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten()
        .find(|secret| secret.get("id").and_then(toml::Value::as_str) == Some(id))
        .is_some_and(|secret| secret.get("minted").and_then(toml::Value::as_bool) != Some(true))
}

#[test]
fn a_minted_secret_is_one_the_plugin_declares_and_lemonfiber_does_not_mint() {
    let manifest: Result<toml::Value, _> = toml::from_str(
        r#"
        [[secret]]
        id = "private-key"
        of = "guard"
        [[secret]]
        id = "control-key"
        of = "guard"
        minted = true
        "#,
    );
    assert!(manifest.is_ok(), "{manifest:?}");
    let Ok(manifest) = manifest else {
        return;
    };
    assert!(held_by_the_operator(&manifest, "private-key"));
    assert!(!held_by_the_operator(&manifest, "control-key"));
    assert!(!held_by_the_operator(&manifest, "preshared-key"));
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
        for id in &one.minted {
            assert!(
                held_by_the_operator(&manifest, id),
                "{arm}: {} declares no secret {id} only the operator holds",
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
fn every_exporter_the_bundle_declares_is_scraped_by_an_arm() {
    let declared = live::metered::in_the_bundle();
    assert!(!declared.is_empty(), "the bundle declares no exporter");
    let scraped: BTreeSet<String> = APPLIED
        .iter()
        .flat_map(|(_, part)| part.metered())
        .map(str::to_owned)
        .collect();
    assert_eq!(scraped, declared);
}

#[test]
fn a_plugin_is_installed_by_no_arm_until_one_names_it() {
    let read = read_with(&root().join(BUNDLE));
    assert!(read.is_ok(), "{read:?}");
    let Ok((mut pinned, bundle)) = read else {
        return;
    };
    for id in installed_by_no_arm(&pinned, &bundle) {
        assert!(
            pinned_in(&bundle, "offered", &id).is_some(),
            "{id} is not offered"
        );
        assert!(
            pinned
                .substitute
                .iter()
                .all(|one| one.plugin != id && one.other() != id),
            "an arm installs {id}"
        );
    }
    let before = installed_by_no_arm(&pinned, &bundle);
    pinned.substitute.clear();
    let without_arms = installed_by_no_arm(&pinned, &bundle);
    assert!(without_arms.len() > before.len(), "{without_arms:?}");
    assert!(before.iter().all(|id| without_arms.contains(id)));
}

#[test]
fn one_step_of_the_workflow_installs_every_offered_plugin() {
    let written = std::fs::read_to_string(root().join(WORKFLOW)).unwrap_or_default();
    let workflow: serde_norway::Value = serde_norway::from_str(&written).unwrap_or_default();
    let installing = workflow
        .get("jobs")
        .and_then(serde_norway::Value::as_mapping)
        .into_iter()
        .flat_map(|jobs| jobs.values())
        .filter_map(|job| job.get("steps")?.as_sequence())
        .flatten()
        .filter(|step| {
            step.get("env")
                .is_some_and(|env| env.get(OFFERED).is_some())
        })
        .count();
    assert_eq!(installing, 1, "{WORKFLOW}");
}
