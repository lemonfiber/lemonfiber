//! A service held back for what only the operator holds fills no capability while it
//! waits, and the act that gives the last of it offers it as any other filler.

use std::collections::BTreeMap;

use lemonfiber_plugin::Manifest;

use super::super::waiting::waiting;
use crate::model::{Waiting, Wanted};
use crate::plugin::Installed;

const SOURCING: &str = r#"
schema_version = 1

[plugin]
id          = "sourcing"
name        = "Sourcing"
version     = "1.0.0"
description = "Serves a tracker's releases to the indexer search"
without_it  = "The tracker stays out of every search"
upstream    = "https://example.invalid"
license     = "MIT"
forms       = ["library"]

[[service]]
id          = "tracker"
name        = "Tracker"
image       = "example.invalid/tracker"
digest      = "sha256:4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945"
tag         = "1.0.0"
criticality = "optional"
config_path = "/config"

[[service]]
id          = "tracker-adapter"
name        = "Tracker adapter"
image       = "example.invalid/tracker-adapter"
digest      = "sha256:4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945"
tag         = "1.0.0"
criticality = "optional"
listens     = 8080
provides    = ["indexer.source"]
speaks      = ["indexer.source@1"]
fronts      = "tracker"
upstream    = { key = { secret = "key" } }

[service.env]
LOOKUP     = { setting = "sourcing:lookup", default = "off", one_of = ["off", "on"] }
LOOKUP_KEY = { secret = "lookup-key" }

[[secret]]
id            = "key"
of            = "tracker-adapter"
why           = "The key copied from the tracker"
recorded_with = "tk_recorded"

[[secret]]
id    = "lookup-key"
of    = "tracker-adapter"
why   = "Your own key for the lookup"
needs = { "sourcing:lookup" = ["on"] }

[[secret]]
id  = "session"
of  = "tracker"
why = "The session the tracker's first run hands back"
"#;

/// The adapter.
const ADAPTER: &str = "tracker-adapter";

/// The key it is handed in its `upstream`, as the secret store names it.
const KEY: &str = "sourcing:key";

fn sourcing() -> Vec<Installed> {
    Manifest::from_toml(SOURCING)
        .iter()
        .map(Installed::of)
        .collect()
}

/// What of the plugin's services waits, where the settings hold what `recorded` lists and
/// the secrets `held` names hold a value.
fn waits(recorded: &[(&str, &str)], held: &[&str]) -> Vec<Waiting> {
    let ctx = crate::test_support::a_context().build();
    let Ok(manifest) = ctx.stack.checked_manifest(ctx.today()) else {
        unreachable!("the stack reads");
    };
    let recorded: BTreeMap<&str, &str> = recorded.iter().copied().collect();
    waiting(
        &manifest,
        &sourcing(),
        &|name| recorded.get(name).map(|value| (*value).to_owned()),
        &|name| held.contains(&name),
    )
    .into_iter()
    .filter(|one| one.service.starts_with("tracker"))
    .collect()
}

#[test]
fn an_adapter_handed_a_stood_in_key_only_in_upstream_waits_for_it_and_nothing_unsourced_holds_back()
{
    assert_eq!(sourcing().len(), 1, "the plugin reads");
    let adapter_waits = vec![Waiting {
        service: ADAPTER.to_owned(),
        wants: vec![Wanted::Secret {
            secret: KEY.to_owned(),
        }],
    }];

    assert_eq!(waits(&[], &[]), adapter_waits);
    assert_eq!(waits(&[("sourcing:lookup", "on")], &[]), adapter_waits);
    assert_eq!(waits(&[], &[KEY]), Vec::new());
    assert_eq!(waits(&[("sourcing:lookup", "on")], &[KEY]), Vec::new());
}

/// Whether the seed offers the adapter among who fills each ask on `machine`.
fn offered(machine: &super::changing::Machine) -> bool {
    crate::seed::run::settled_fillers(&machine.ctx)
        .is_some_and(|fillers| fillers.services().any(|one| one.id == ADAPTER))
}

#[tokio::test]
async fn a_source_held_back_is_offered_once_given_its_key_and_held_back_again_once_it_is_taken() {
    let machine = super::changing::holding("offering", super::changing::running(&[]), SOURCING);
    let at = crate::settings::secrets_at(&machine.ctx).unwrap_or_default();

    assert!(
        !offered(&machine),
        "a source waiting for its key is offered"
    );
    assert!(
        crate::seed::run::settled_fillers(&machine.ctx)
            .is_some_and(|fillers| fillers.services().any(|one| one.id == "tracker"))
    );

    let keeping = [crate::settings::Keeping {
        name: KEY,
        value: "tk_given",
        from: crate::settings::Source::Operator,
        at: 1,
    }];
    assert!(
        crate::settings::kept(
            &at,
            &keeping,
            &lemonfiber_fixtures::ports::Chance::cycling(),
            &|_| Ok(())
        )
        .is_ok()
    );

    assert!(offered(&machine), "a source given its key is not offered");

    assert!(super::super::secrets::forgotten(&at, "sourcing").is_ok());

    assert!(
        !offered(&machine),
        "a source whose key was taken is offered"
    );
}
