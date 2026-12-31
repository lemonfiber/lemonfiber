use std::sync::Arc;

use lemonfiber_fixtures::support::{Recording, Reporting};
use lemonfiber_manifest::container::{SecretOf, Value};

use super::changing::{agreed, code, machine, running, Machine};
use crate::config::store;
use crate::credential::{Propagation, Reach};
use crate::model::SecretFrom;
use crate::plugin::Installed;
use crate::ports::docker::{Health, Lifecycle};
use crate::ports::process::{Failure, Output};
use crate::settings::restarting::Unrestarted;
use crate::settings::Resolved;

pub(super) const CROSSING: &str = "LIBRARY_CURATE_TV_API_KEY";

/// `installed` recorded as the one plugin installed on `machine`.
pub(super) fn registered(machine: &Machine, installed: Installed) {
    let mut register = crate::plugin::Register::empty();
    assert!(register.record(installed).is_ok());
    assert!(std::fs::write(
        machine.env.with_file_name(crate::config::paths::PLUGINS),
        serde_json::to_string(&register).unwrap_or_default()
    )
    .is_ok());
}

fn crossed(name: &str, engine: Reporting) -> (Machine, [Installed; 1]) {
    let machine = machine(name, engine);
    crate::test_support::recorded_as(&machine.env, CROSSING, "replacement-key");
    (machine, [crate::test_support::a_crossing_reader()])
}

fn trusted(machine: &Machine, installed: &[Installed]) -> Resolved {
    let manifest = machine.ctx.stack.checked_manifest(machine.ctx.today()).ok();
    Resolved::trusting(
        &machine.ctx,
        manifest.as_ref(),
        installed,
        &crate::test_support::first_party("reader"),
    )
}

async fn reached(machine: &Machine, installed: &[Installed], setting: &str) -> Vec<Propagation> {
    crate::settings::run::reached(
        &machine.ctx,
        setting,
        installed,
        &trusted(machine, installed),
    )
    .await
}

fn answering(machine: &mut Machine, answer: Result<Output, Failure>) {
    machine.ctx.seams.runner = Arc::new(Recording::answering(answer));
}

fn failed(reached: &[Propagation], saying: &str) -> bool {
    reached.len() == 2
        && reached.iter().filter(|one| one.consumer == "reader").all(
            |one| matches!(&one.reach, Reach::Failed { detail } if detail.why().contains(saying)),
        )
}

#[tokio::test]
async fn replacing_a_crossing_credential_regenerates_and_restarts_what_reads_it() {
    let (machine, installed) = crossed("crossed", running(&["reader"]));

    let reached_now = reached(&machine, &installed, CROSSING).await;
    let elsewhere = reached(&machine, &installed, "LIBRARY_CURATE_MOVIES_API_KEY").await;

    assert_eq!(reached_now.len(), 2);
    assert!(reached_now
        .iter()
        .any(|one| one.consumer == "reader" && one.reach == Reach::Updated));
    assert!(reached_now.iter().any(|one| one.consumer == "reader-worker"
        && one.reach
            == Reach::Pending {
                detail: "lemonfiber up --service reader-worker".to_owned()
            }));
    assert!(elsewhere.is_empty());
    let file = machine.env.with_file_name("env").join("reader.env");
    assert!(std::fs::read_to_string(file)
        .is_ok_and(|text| text.contains("SONARR_KEY=") && text.contains("replacement-key")));
    assert!(machine.runner.seen().iter().any(
        |argv| argv.iter().any(|word| word == "up") && argv.iter().any(|word| word == "reader")
    ));
}

#[tokio::test]
async fn a_reader_that_is_not_running_takes_the_replacement_when_it_next_starts() {
    let (machine, installed) = crossed("crossed-stopped", running(&[]));

    let reached_now = reached(&machine, &installed, CROSSING).await;

    assert!(reached_now.iter().all(|one| one.reach
        == Reach::Pending {
            detail: format!("lemonfiber up --service {}", one.consumer)
        }));
    assert!(machine.runner.seen().is_empty());
}

#[tokio::test]
async fn a_reader_that_may_run_on_the_old_value_is_named_as_not_reached() {
    let (machine, installed) = crossed("crossed-unread", Reporting::absent());

    let reached_now = reached(&machine, &installed, CROSSING).await;

    assert_eq!(reached_now.len(), 2);
    assert!(
        reached_now
            .iter()
            .all(|one| matches!(&one.reach, Reach::Failed { detail }
            if detail.why().contains("it may still run on the old value")
                && detail.why().contains(&format!("lemonfiber up --service {}", one.consumer)))),
        "{reached_now:?}"
    );
    assert!(machine.runner.seen().is_empty());
}

#[tokio::test]
async fn a_reader_the_engine_would_not_recreate_is_named_as_not_reached() {
    let (mut refused, installed) = crossed("crossed-refused", running(&["reader"]));
    answering(
        &mut refused,
        Ok(Output {
            status: Some(1),
            stdout: String::new(),
            stderr: "no such image".to_owned(),
        }),
    );
    let (mut missing, _) = crossed("crossed-missing", running(&["reader"]));
    answering(
        &mut missing,
        Err(Failure::NotFound {
            program: "docker".to_owned(),
        }),
    );

    assert!(failed(
        &reached(&refused, &installed, CROSSING).await,
        "no such image"
    ));
    assert!(failed(
        &reached(&missing, &installed, CROSSING).await,
        "docker was not found"
    ));
}

#[tokio::test]
async fn a_secrets_file_that_cannot_be_written_is_named_and_nothing_restarts() {
    let (machine, installed) = crossed("crossed-unwritten", running(&["reader"]));
    unwritable_files(&machine);

    let reached_now = reached(&machine, &installed, CROSSING).await;

    assert_eq!(reached_now.len(), 2);
    assert!(reached_now
        .iter()
        .all(|one| matches!(one.reach, Reach::Failed { .. })));
    assert!(machine.runner.seen().is_empty());
}

#[tokio::test]
async fn a_rotation_reaches_nothing_where_no_plugin_reads_it_or_the_record_will_not_read() {
    let (machine, _) = crossed("crossed-untrusted", running(&["reader"]));
    assert!(crate::settings::run::crossed(&machine.ctx, CROSSING)
        .await
        .is_empty());
    let kept = crate::app::plugins::kept_at(&machine.ctx).unwrap_or_default();
    assert!(std::fs::write(kept, "{ not json").is_ok());
    assert!(crate::settings::run::crossed(&machine.ctx, CROSSING)
        .await
        .is_empty());
}

#[tokio::test]
async fn a_granted_secret_is_listed_as_granted_held_where_it_may_cross_and_withheld_otherwise() {
    let (machine, installed) = crossed("crossed-listed", running(&[]));
    let manifest = machine.ctx.stack.checked_manifest(machine.ctx.today()).ok();
    let readers = manifest
        .as_ref()
        .map(|manifest| crate::settings::readers::readers(manifest, &installed, &|_| None))
        .unwrap_or_default();
    let listed = |resolved: &Resolved| {
        super::super::listing::secrets(&machine.ctx, &readers, None, &installed, resolved)
            .into_iter()
            .find(|one| one.name == "reader:sonarr-key")
            .map(|one| (one.from, one.held))
    };

    let trusted_now = listed(&trusted(&machine, &installed));
    let untrusted = listed(&Resolved::of(&machine.ctx, manifest.as_ref(), &installed));

    assert_eq!(trusted_now, Some((Some(SecretFrom::Granted), true)));
    assert_eq!(untrusted, Some((Some(SecretFrom::Granted), false)));
}

#[tokio::test]
async fn a_change_with_nowhere_to_record_it_is_refused() {
    let mut machine = machine("nowhere", running(&[]));
    machine.ctx.settings.env_file = None;
    machine.ctx.settings.stack_dir = None;

    let refused = agreed(&machine.ctx, "domain", Some("home.lan")).await;

    assert_eq!(code(&refused), Some("CONFIG-3"));
    assert!(crate::filed_stack(&machine.ctx).is_ok());
}

#[tokio::test]
async fn a_restart_over_a_stack_that_cannot_be_read_says_why_and_runs_nothing() {
    let machine = machine("unread-stack", running(&["komga"]));
    let mut unread = machine.ctx.clone();
    unread.stack = crate::test_support::nowhere();

    let said = super::super::restarting::restarted(&unread, &["komga".to_owned()]).await;

    assert!(said.is_some_and(|said| !said.why().is_empty()));
    assert!(machine.runner.seen().is_empty());
}

#[tokio::test]
async fn whether_a_started_service_came_up_over_a_stack_that_cannot_be_read_is_refused() {
    let machine = machine("unread-started", running(&["komga"]));
    let mut unread = machine.ctx.clone();
    unread.stack = crate::test_support::nowhere();

    let brought = super::super::restarting::brought_up(&unread, &[], &["komga".to_owned()]).await;

    assert!(
        matches!(&brought, Err(Unrestarted::Refused(because))
            if because.starts_with("whether they came up could not be asked: ")),
        "{brought:?}"
    );
    assert!(machine.runner.seen().is_empty());
}

#[tokio::test(start_paused = true)]
async fn a_restarted_service_that_never_becomes_healthy_is_named_with_why() {
    let machine = machine(
        "unrisen",
        Reporting::holding(&["komga"], Lifecycle::Running, Health::Unhealthy)
            .recreating_after(1, "komga"),
    );

    let said = super::super::restarting::restarted(&machine.ctx, &["komga".to_owned()]).await;

    let unrisen = format!(
        "komga did not come up: it did not become healthy within {} seconds",
        crate::patience::RESTART.longest().as_secs()
    );
    assert!(
        said.as_ref()
            .is_some_and(|said| said.why().starts_with(&unrisen)),
        "{said:?}"
    );
}

#[tokio::test]
async fn a_secret_no_installed_plugin_declares_is_read_from_the_store() {
    let (machine, _) = crossed("store-held", running(&[]));
    let mut readers = crate::settings::readers::Readers::default();
    readers.secrets.insert(
        "gluetun:wireguard-key".to_owned(),
        vec![crate::model::Reader {
            service: "gluetun".to_owned(),
            variable: "WIREGUARD_PRIVATE_KEY".to_owned(),
            default: None,
            met: true,
            needs: std::collections::BTreeMap::new(),
        }],
    );
    let resolved = Resolved::of(&machine.ctx, None, &[]);

    let listed = super::super::listing::secrets(&machine.ctx, &readers, None, &[], &resolved);

    assert!(listed
        .iter()
        .all(|one| one.name == "gluetun:wireguard-key" && !one.held && one.from.is_none()));
    assert_eq!(listed.len(), 1);
}

/// A stack part's key of a curator is listed as the curator's, granted to it, rather than
/// as a value of the part's own held in the secret store.
#[tokio::test]
async fn a_stack_parts_crossing_key_is_listed_as_granted() {
    let (machine, _) = crossed("assembled-granted", running(&[]));
    let manifest = crate::test_support::crossing_stack();
    let readers = manifest
        .as_ref()
        .map(|manifest| crate::settings::readers::readers(manifest, &[], &|_| None))
        .unwrap_or_default();
    let resolved = Resolved::of(&machine.ctx, manifest.as_ref(), &[]);

    let listed =
        super::super::listing::secrets(&machine.ctx, &readers, manifest.as_ref(), &[], &resolved);

    let granted = listed.iter().find(|one| one.name == "unpackerr:tv-key");
    assert_eq!(granted.map(|one| one.from), Some(Some(SecretFrom::Granted)));
}

/// A crossing key the operator sets by hand over the one recorded is written into every
/// file that reads it at once, as a rotation's is, so no reader keeps the value it
/// replaced.
#[tokio::test]
async fn a_crossing_key_set_by_hand_rewrites_every_file_that_reads_it() {
    let machine = machine("set-by-hand", running(&[]));
    registered(&machine, crate::test_support::a_trusted_crossing_reader());
    crate::test_support::recorded_as(&machine.env, CROSSING, "the-replaced-key");
    let file = machine.env.with_file_name("env").join("reader.env");
    assert!(store::write(&file, "SONARR_KEY=the-replaced-key\n").is_ok());

    let set = crate::app::configuring::set(
        &machine.ctx,
        crate::app::Setting::to(CROSSING, "set-by-hand").typed(),
    )
    .await;

    assert!(set.is_ok(), "{set:?}");
    assert!(std::fs::read_to_string(&file).is_ok_and(
        |text| !text.contains("the-replaced-key") && text.contains("SONARR_KEY=set-by-hand")
    ));
}

/// A machine holding `komga:token` as `put-back`, read by a secrets file still holding the
/// value an undone change gave it and handed to an adapter in its `upstream.json`, with
/// the undo that put it back carried out.
fn put_back(name: &str) -> (Machine, crate::app::recover::Carried) {
    let machine = machine(name, Reporting::absent());
    let mut holder = crate::test_support::a_placed("holder", &[], None);
    holder.fields.env.insert(
        "TOKEN".to_owned(),
        Value::Secret(SecretOf {
            secret: "token".to_owned(),
            within: None,
        }),
    );
    let mut adapter = crate::test_support::a_placed("komga-adapter", &[], None);
    adapter
        .upstream
        .insert("api_token".to_owned(), "token".to_owned());
    registered(
        &machine,
        crate::test_support::an_installed("komga", vec![holder, adapter]),
    );
    let secrets = crate::settings::secrets_at(&machine.ctx).unwrap_or_default();
    let keeping = [crate::settings::Keeping {
        name: "komga:token",
        value: "put-back",
        from: crate::settings::Source::Recipe,
        at: 1,
    }];
    assert!(crate::settings::kept(
        &secrets,
        &keeping,
        &lemonfiber_fixtures::ports::Chance::cycling(),
        &|_| Ok(())
    )
    .is_ok());
    assert!(store::write(&holder_file(&machine), "TOKEN=undone\n").is_ok());
    let carried = crate::app::recover::Carried {
        done: vec![crate::journal::Undo {
            target: "komga:token".to_owned(),
            action: crate::journal::Action::Rehold {
                name: "komga:token".to_owned(),
                earlier: None,
                kept: None,
                filed: None,
            },
        }],
        ..crate::app::recover::Carried::default()
    };
    (machine, carried)
}

/// The secrets file the holder reads beneath `machine`.
fn holder_file(machine: &Machine) -> std::path::PathBuf {
    machine.env.with_file_name("env").join("holder.env")
}

/// The adapter's `upstream.json` beneath `machine`.
fn handed(machine: &Machine) -> std::path::PathBuf {
    crate::plugin::configuration(&stack_of(machine), "komga-adapter")
        .join(lemonfiber_contract::adapter::UPSTREAM_FILE)
}

/// A secret an undo puts back is written into every file that reads it, so no reader keeps
/// the value the undone change gave it.
#[tokio::test]
async fn a_secret_put_back_by_an_undo_reaches_every_file_that_reads_it() {
    let (machine, carried) = put_back("reheld");

    let reheld = crate::app::recover::reheld(&machine.ctx, &carried, None);

    assert!(reheld.is_ok(), "{reheld:?}");
    assert!(std::fs::read_to_string(holder_file(&machine))
        .is_ok_and(|text| text.contains("TOKEN=put-back") && !text.contains("undone")));
    assert!(
        std::fs::read_to_string(handed(&machine))
            .is_ok_and(|text| text == r#"{"api_token":"put-back"}"#),
        "and the adapter is handed it in its upstream.json"
    );
}

/// A secret an undo puts back that cannot reach the adapter handed it is refused, saying
/// the value changed all the same.
#[tokio::test]
async fn a_secret_put_back_that_cannot_reach_its_adapter_is_refused() {
    let (machine, carried) = put_back("reheld-unhanded");
    assert!(std::fs::create_dir_all(handed(&machine).join("in-the-way")).is_ok());

    let reheld = crate::app::recover::reheld(&machine.ctx, &carried, None);

    assert!(refused_as_unreached(reheld.err()));
}

/// Where `machine` writes its stack.
fn stack_of(machine: &Machine) -> std::path::PathBuf {
    crate::app::project::directory(&machine.ctx).unwrap_or_default()
}

/// A secret the operator enters by hand is written into the file that reads it at once,
/// and putting the change back writes the earlier one in again.
#[tokio::test]
async fn an_entered_secret_and_its_undo_each_reach_the_file_that_reads_it() {
    let machine = machine("entered", Reporting::absent());
    let mut holder = crate::test_support::a_placed("holder", &[], None);
    holder.fields.env.insert(
        "WG".to_owned(),
        Value::Secret(SecretOf {
            secret: "wireguard-key".to_owned(),
            within: None,
        }),
    );
    registered(
        &machine,
        crate::test_support::an_installed("gluetun", vec![holder]),
    );
    let file = machine.env.with_file_name("env").join("holder.env");
    let holds = |value: &str| {
        std::fs::read_to_string(&file).is_ok_and(|text| text == format!("WG={value}\n"))
    };
    let entered = |value: &'static str| {
        crate::app::configuring::set(
            &machine.ctx,
            crate::app::Setting::to(crate::credential::VPN_PRIVATE_KEY, value).typed(),
        )
    };

    let secrets = crate::settings::secrets_at(&machine.ctx).unwrap_or_default();
    let recipe = [crate::settings::Keeping {
        name: "gluetun:wireguard-key",
        value: "recipe-key",
        from: crate::settings::Source::Recipe,
        at: 1,
    }];
    assert!(crate::settings::kept(
        &secrets,
        &recipe,
        &lemonfiber_fixtures::ports::Chance::cycling(),
        &|_| Ok(())
    )
    .is_ok());

    let rehearsing = machine.ctx.clone().rehearsing();
    let rehearsed = crate::app::configuring::set(
        &rehearsing,
        crate::app::Setting::to(crate::credential::VPN_PRIVATE_KEY, "entered-key").typed(),
    )
    .await;
    assert!(
        rehearsed
            .as_ref()
            .ok()
            .and_then(|report| report.consequence.as_deref())
            .is_some_and(|said| said.contains("what runs could not be read")
                && said.contains("lemonfiber up --service holder")),
        "{rehearsed:?}"
    );

    let answered = entered("entered-key").await;
    assert!(
        answered.as_ref().is_ok_and(|report| report
            .consumers
            .iter()
            .any(|one| one.consumer == "holder"
                && matches!(&one.reach, Reach::Failed { detail }
                    if detail.why().contains("it may still run on the old value")))),
        "{answered:?}"
    );
    assert!(holds("entered-key"));
    let last =
        crate::app::recover::journal_at(&machine.env.with_file_name(crate::config::paths::JOURNAL))
            .ok()
            .and_then(|journal| journal.changes().last().map(|change| change.at))
            .unwrap_or_default();
    let undone = crate::app::putting_back::undo(
        &machine.ctx,
        Some(last),
        &crate::app::putting_back::Agreed::Unasked,
    )
    .await;

    assert!(undone.is_ok(), "{undone:?}");
    assert!(holds("recipe-key"));
}

/// A crossing key an undo puts back is written into every file that reads it, so no reader
/// keeps the value the undone change gave it.
#[tokio::test]
async fn a_crossing_key_put_back_by_an_undo_reaches_every_file_that_reads_it() {
    let machine = machine("restored", Reporting::absent());
    registered(&machine, crate::test_support::a_trusted_crossing_reader());
    crate::test_support::recorded_as(&machine.env, CROSSING, "put-back");
    let file = machine.env.with_file_name("env").join("reader.env");
    assert!(store::write(&file, "SONARR_KEY=undone\n").is_ok());
    let carried = crate::app::recover::Carried {
        done: vec![crate::journal::Undo {
            target: CROSSING.to_owned(),
            action: crate::journal::Action::Restore {
                key: CROSSING.to_owned(),
                value: Some("put-back".to_owned()),
                wrote: "undone".to_owned(),
            },
        }],
        ..crate::app::recover::Carried::default()
    };

    let reheld = crate::app::recover::reheld(&machine.ctx, &carried, None);

    assert!(reheld.is_ok(), "{reheld:?}");
    assert!(std::fs::read_to_string(&file)
        .is_ok_and(|text| text.contains("SONARR_KEY=put-back") && !text.contains("undone")));
}

/// Where the files that read them live, under `machine`, made a file so none can be written.
pub(super) fn unwritable_files(machine: &Machine) {
    assert!(std::fs::write(machine.env.with_file_name("env"), "not a directory").is_ok());
}

/// Whether `refused` says a file reading the changed value could not be written, and that
/// the value changed all the same.
pub(super) fn refused_as_unreached(refused: Option<Box<crate::error::Problem>>) -> bool {
    refused.is_some_and(|problem| {
        problem.code == crate::error::codes::config::CONFIG_NOT_WRITTEN
            && problem.meaning == crate::settings::files::UNREACHED
    })
}

/// A crossing key set by hand that cannot reach a file that reads it is refused, saying
/// why, rather than reported set while a reader keeps the value it replaced.
#[tokio::test]
async fn a_crossing_key_set_by_hand_that_cannot_reach_its_reader_is_refused() {
    let machine = machine("set-unwritten", running(&[]));
    registered(&machine, crate::test_support::a_trusted_crossing_reader());
    crate::test_support::recorded_as(&machine.env, CROSSING, "recorded");
    unwritable_files(&machine);

    let set = crate::app::configuring::set(
        &machine.ctx,
        crate::app::Setting::to(CROSSING, "set-by-hand").typed(),
    )
    .await;

    assert!(refused_as_unreached(set.err()));
}

/// A crossing key an undo puts back that cannot reach a file that reads it is refused,
/// saying why.
#[tokio::test]
async fn a_crossing_key_put_back_that_cannot_reach_its_reader_is_refused() {
    let machine = machine("restored-unwritten", Reporting::absent());
    registered(&machine, crate::test_support::a_trusted_crossing_reader());
    crate::test_support::recorded_as(&machine.env, CROSSING, "put-back");
    unwritable_files(&machine);
    let carried = crate::app::recover::Carried {
        done: vec![crate::journal::Undo {
            target: CROSSING.to_owned(),
            action: crate::journal::Action::Restore {
                key: CROSSING.to_owned(),
                value: Some("put-back".to_owned()),
                wrote: "undone".to_owned(),
            },
        }],
        ..crate::app::recover::Carried::default()
    };

    let reheld = crate::app::recover::reheld(&machine.ctx, &carried, None);

    assert!(refused_as_unreached(reheld.err()));
}

/// What entering `value` for the credential of a service held as [`CROSSING`] comes to.
async fn entering(
    machine: &Machine,
    value: &str,
) -> Result<crate::model::ConfigReport, Box<crate::error::Problem>> {
    crate::app::configuring::set(
        &machine.ctx,
        crate::app::Setting::to(CROSSING, value).agreed(true),
    )
    .await
}

/// What the secret store of `machine` holds under [`CROSSING`].
fn crossing_of(machine: &Machine) -> Option<String> {
    crate::app::targets::stored_secret(&machine.ctx, CROSSING)
}

#[tokio::test]
async fn a_service_credential_is_not_replaced_by_hand_where_what_runs_cannot_be_read() {
    let (mut machine, _) = crossed("typed-unread", Reporting::absent());

    for rehearsing in [true, false] {
        machine.ctx.dry_run = rehearsing;
        let answered = entering(&machine, "typed").await;

        let refusal = answered
            .ok()
            .and_then(|report| report.review)
            .and_then(|review| review.refusal)
            .map(|why| why.why())
            .unwrap_or_default();
        assert!(refusal.contains("what runs could not be read"), "{refusal}");
        assert_eq!(crossing_of(&machine).as_deref(), Some("replacement-key"));
    }
}

#[tokio::test]
async fn a_service_credential_typed_by_hand_is_not_put_back_where_what_runs_cannot_be_read() {
    let (mut machine, _) = crossed("typed-undone", running(&[]));
    machine.ctx.seams.clock = lemonfiber_fixtures::ports::Stopped::into_today(60);
    assert!(entering(&machine, "typed").await.is_ok());
    assert_eq!(crossing_of(&machine).as_deref(), Some("typed"));
    let last =
        crate::app::recover::journal_at(&machine.env.with_file_name(crate::config::paths::JOURNAL))
            .ok()
            .and_then(|journal| journal.changes().last().map(|change| change.at));
    machine.ctx.seams.engine = Arc::new(Reporting::absent());

    let refused = crate::app::putting_back::undo(
        &machine.ctx,
        last,
        &crate::app::putting_back::Agreed::Unasked,
    )
    .await
    .err();

    assert!(
        refused
            .as_ref()
            .is_some_and(|problem| format!("{problem:?}").contains("what runs could not be read")),
        "{refused:?}"
    );
    assert_eq!(crossing_of(&machine).as_deref(), Some("typed"));
}

/// What changing [`CROSSING`] to `value` over the web, with `offer`, was reviewed as.
async fn reviewed(
    machine: &Machine,
    value: &str,
    offer: Option<String>,
) -> Option<crate::reconfigure::Review> {
    crate::app::configuring::set(
        &machine.ctx,
        crate::app::Setting::to(CROSSING, value).offered(offer),
    )
    .await
    .ok()
    .and_then(|report| report.review)
}

/// The review of a credential names each running service that reads it, and its offer covers
/// them: where another one runs by the time it is sent back, nothing is written and the
/// review comes anew.
#[tokio::test]
async fn an_offer_no_longer_fits_once_another_service_would_be_restarted() {
    let (mut machine, _) = crossed("offered", running(&[]));
    registered(&machine, crate::test_support::a_trusted_crossing_reader());

    let quiet = reviewed(&machine, "typed", None).await;
    let first = quiet.as_ref().and_then(|review| review.offer.clone());
    assert!(first.is_some(), "{quiet:?}");
    assert!(quiet.is_some_and(|review| review.findings.restarts.is_empty()));

    machine.ctx.seams.engine = Arc::new(running(&["reader"]));
    let anew = reviewed(&machine, "typed", first.clone()).await;
    let second = anew.as_ref().and_then(|review| review.offer.clone());
    assert!(second.is_some() && second != first, "{anew:?}");
    assert!(
        anew.as_ref().is_some_and(
            |review| review.stance == crate::reconfigure::Stance::Pending
                && review.findings.restarts == ["reader"]
        ),
        "{anew:?}"
    );
    assert_eq!(crossing_of(&machine).as_deref(), Some("replacement-key"));

    let applied = reviewed(&machine, "typed", second).await;
    assert!(
        applied
            .as_ref()
            .is_some_and(crate::reconfigure::Review::writes),
        "{applied:?}"
    );
    assert_eq!(crossing_of(&machine).as_deref(), Some("typed"));
}

/// The offer covers the value entered and the one it replaces.
#[tokio::test]
async fn an_offer_for_one_value_agrees_to_no_other() {
    let (machine, _) = crossed("offered-value", running(&[]));

    let first = reviewed(&machine, "typed", None)
        .await
        .and_then(|review| review.offer);
    assert!(first.is_some());
    let other = reviewed(&machine, "another", first.clone()).await;
    assert!(
        other
            .as_ref()
            .is_some_and(|review| !review.writes() && review.offer != first),
        "{other:?}"
    );

    crate::test_support::recorded_as(&machine.env, CROSSING, "changed-since");
    let since = reviewed(&machine, "typed", first).await;
    assert!(since.is_some_and(|review| !review.writes()));
    assert_eq!(crossing_of(&machine).as_deref(), Some("changed-since"));
}

/// A credential the secret store alone holds is reviewed as one that is replaced, withheld,
/// and the one it already holds as nothing to do.
#[tokio::test]
async fn a_credential_kept_in_the_secret_store_is_reviewed_as_replaced() {
    let (machine, _) = crossed("replaced", running(&[]));

    let review = reviewed(&machine, "typed", None).await;
    assert_eq!(
        review.and_then(|review| review.change.from).as_deref(),
        Some(store::REDACTED)
    );

    let same = reviewed(&machine, "replacement-key", None).await;
    assert_eq!(
        same.map(|review| review.stance),
        Some(crate::reconfigure::Stance::Unchanged)
    );
}
