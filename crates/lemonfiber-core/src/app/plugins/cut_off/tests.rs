use std::sync::Arc;

use lemonfiber_fixtures::support::{refused, spoke, Keyed, Recording, Reporting};

use super::{lock_of, noted, opened, running, said, stopped};
use crate::app::plugins::tests::proving;
use crate::app::{Ctx, ALREADY_WORKING};
use crate::error::codes::life::UNCLAIMED_RUNNING;
use crate::error::codes::plugin::UNRECORDED;
use crate::plugin::Installed;
use crate::ports::docker::{Health, Lifecycle};
use crate::ports::Runner;
use crate::seed::State;
use crate::settings::before::{Begun, Stood};
use crate::test_support::{a_placed, an_installed};

/// The plugin whose install was cut off, which this build carries.
const PLUGIN: &str = "audiobookshelf";

/// Its service, whose id the stack has one of its own of.
const SERVICE: &str = "audiobookshelf";

/// What an install of [`PLUGIN`] records.
fn installed() -> Installed {
    an_installed(PLUGIN, vec![a_placed(SERVICE, &[], Some(80))])
}

/// A machine whose engine runs [`SERVICE`], where an install of it kept `record` and got no
/// further.
fn cut_off(name: &str, runner: Arc<dyn Runner>, record: &[u8]) -> Ctx {
    let mut ctx = proving(name, runner, lemonfiber_fixtures::http::Fake::silent());
    ctx.seams.engine = Arc::new(Reporting::holding(
        &[SERVICE],
        Lifecycle::Running,
        Health::Healthy,
    ));
    let at = crate::settings::before::record_of(&ctx, PLUGIN).unwrap_or_default();
    assert!(std::fs::create_dir_all(at.parent().unwrap_or(&at)).is_ok());
    assert!(std::fs::write(&at, record).is_ok());
    ctx
}

/// [`installed`] as its install keeps it.
fn kept() -> Vec<u8> {
    recorded(None)
}

/// The record of an install of [`PLUGIN`] that found `stood` in its place.
fn recorded(stood: Option<Vec<Stood>>) -> Vec<u8> {
    let begun = Begun {
        installed: Installed {
            installed_at: Some(crate::instant::Instant::from_seconds(100)),
            ..installed()
        },
        stood,
    };
    serde_json::to_vec(&begun).unwrap_or_default()
}

/// The container `id` that ran as [`SERVICE`] before a move.
fn before(id: &str) -> Vec<Stood> {
    vec![Stood {
        id: id.to_owned(),
        service: SERVICE.to_owned(),
        ran: true,
    }]
}

/// A runner that refuses `verb` and nothing else.
fn refusing(verb: &str) -> Arc<Recording> {
    let refused = crate::ports::process::Output {
        status: Some(1),
        stdout: String::new(),
        stderr: "it is in use".to_owned(),
    };
    Arc::new(Recording::answering(Ok(spoke(""))).but(verb, refused))
}

fn recording() -> Arc<Recording> {
    Arc::new(Recording::answering(Ok(spoke(""))))
}

#[tokio::test]
async fn an_install_cut_off_is_stopped_and_said_with_what_installs_it_again() {
    let runner = recording();
    let ctx = cut_off("cut-off", runner.clone(), &kept());

    let said = stopped(&ctx).await.unwrap_or_default();

    assert!(runner.ran("stop"), "{:?}", runner.seen());
    assert!(
        matches!(
            said.first().map(|one| (one.connection.as_str(), &one.state)),
            Some(("audiobookshelf kept stopped", State::LeftOff { reason }))
                if reason.contains("lemonfiber plugin install audiobookshelf")
        ),
        "{said:?}"
    );
}

/// **An install that still runs is never taken for one that was cut off**, whatever process it
/// runs in: it holds its lock, and lets go of it however it ends.
#[tokio::test(start_paused = true)]
async fn an_install_that_still_runs_is_left_alone() {
    let runner = recording();
    let ctx = cut_off("cut-off-running", runner.clone(), &kept());
    let holding = running(&ctx, PLUGIN).await;
    assert!(holding.is_ok(), "{holding:?}");

    assert!(stopped(&ctx).await.is_ok_and(|said| said.is_empty()));
    assert!(!runner.ran("stop"), "{:?}", runner.seen());
    assert_eq!(
        running(&ctx, PLUGIN).await.err().map(|one| one.code),
        Some(ALREADY_WORKING),
        "a second install of it waits, and is refused"
    );

    drop(holding);
    assert!(stopped(&ctx).await.is_ok_and(|said| said.len() == 1));
    assert!(runner.ran("stop"));
}

#[tokio::test]
async fn a_record_that_cannot_be_read_refuses_and_changes_nothing() {
    let runner = recording();
    let ctx = cut_off("cut-off-unread", runner.clone(), b"{");

    assert_eq!(
        stopped(&ctx).await.err().map(|one| one.code),
        Some(UNRECORDED)
    );
    let said = said(&ctx).await;
    assert!(
        matches!(
            said.first().map(|one| &one.state),
            Some(State::Failed { .. })
        ),
        "{said:?}"
    );
    let seeded = crate::seed::run::seed(&ctx, false).await;
    assert_eq!(seeded.err().map(|one| one.code), Some(UNRECORDED));
    let up = crate::app::engine::lifecycle(&ctx, &[], &crate::stack::compose::Action::Up).await;
    assert_eq!(up.err().map(|one| one.code), Some(UNRECORDED));
    assert!(runner.seen().is_empty(), "{:?}", runner.seen());
}

/// A lock that cannot be opened says nothing of whether the install runs.
#[tokio::test]
async fn an_install_nothing_can_tell_of_refuses() {
    let ctx = cut_off("cut-off-untold", recording(), &kept());
    let at = lock_of(&ctx, PLUGIN).unwrap_or_default();
    let beside = at.parent().map(std::path::Path::to_path_buf);
    let beside = beside.unwrap_or_default();
    assert!(std::fs::create_dir_all(beside.parent().unwrap_or(&beside)).is_ok());
    assert!(std::fs::write(&beside, "a file").is_ok());

    let refused = stopped(&ctx).await.err().map(|one| one.code);

    #[cfg(unix)]
    assert_eq!(refused, Some(UNRECORDED));
    #[cfg(not(unix))]
    let _ = refused;
    assert!(running(&ctx, PLUGIN).await.is_err());
}

#[tokio::test]
async fn an_install_cut_off_that_would_not_stop_refuses_with_why() {
    let runner = Keyed::answering(vec![("stop", Ok(refused("no")))], Ok(spoke("")));
    let ctx = cut_off("cut-off-unstopped", runner, &kept());

    let refusal = stopped(&ctx).await.err();

    assert_eq!(
        refusal.as_ref().map(|one| one.code),
        Some(UNCLAIMED_RUNNING)
    );
    assert!(refusal
        .and_then(|one| one.detail)
        .is_some_and(|why| why.contains("would not stop it")),);
}

#[tokio::test]
async fn an_install_the_register_holds_was_not_cut_off() {
    let runner = recording();
    let ctx = cut_off("cut-off-registered", runner.clone(), &kept());
    let mut register = crate::plugin::Register::empty();
    assert!(register.record(installed()).is_ok());
    let kept = crate::app::targets::beside_env(&ctx, crate::config::paths::PLUGINS);
    assert!(crate::app::record::keep(kept.as_deref(), &register).is_ok());

    assert!(stopped(&ctx).await.is_ok_and(|said| said.is_empty()));
    assert!(!runner.ran("stop"));
}

#[tokio::test]
async fn a_rehearsal_stops_nothing() {
    let runner = recording();
    let ctx = cut_off("cut-off-rehearsed", runner.clone(), &kept()).rehearsing();

    assert!(stopped(&ctx).await.is_ok_and(|said| said.is_empty()));
    assert!(runner.seen().is_empty());
}

/// An install named from a source lemonfiber was given is installed again from there.
#[test]
fn the_command_names_the_source_it_was_installed_from() {
    let mut one = installed();
    one.from = "./audiobookshelf".to_owned();
    assert_eq!(
        super::command(&one),
        "lemonfiber plugin install ./audiobookshelf"
    );
    one.signed = "a key".to_owned();
    assert_eq!(
        super::command(&one),
        "lemonfiber plugin install audiobookshelf"
    );
}

/// **Where the filesystem keeps no lock, what an install left is refused**, and never taken for
/// dead; installing it again on one that keeps them settles it.
#[tokio::test]
async fn an_install_on_a_filesystem_that_keeps_no_lock_is_never_taken_for_dead() {
    let runner = recording();
    let ctx = cut_off("cut-off-unlocked", runner.clone(), &kept());
    let at = lock_of(&ctx, PLUGIN).unwrap_or_default();
    let unkept = opened(&at).and_then(|file| noted(&file, false));
    assert!(unkept.is_ok(), "{unkept:?}");

    let refusal = stopped(&ctx).await.err();

    assert_eq!(refusal.as_ref().map(|one| one.code), Some(UNRECORDED));
    assert!(refusal
        .and_then(|one| one.detail)
        .is_some_and(|why| why.contains("keeps no lock")));
    assert!(runner.seen().is_empty(), "{:?}", runner.seen());

    drop(running(&ctx, PLUGIN).await);
    assert!(stopped(&ctx).await.is_ok_and(|said| said.len() == 1));
}

/// A record that cannot be read names what installs the plugin again only where that is known:
/// where this build carries it, or where the record says where it came from.
#[test]
fn what_writes_a_record_anew_names_only_a_source_that_is_known() {
    let ctx = cut_off("cut-off-source", recording(), b"{");
    let said = |plugin: &str| super::again(&ctx, plugin).detail;
    assert_eq!(
        said(PLUGIN).as_deref(),
        Some("lemonfiber plugin install audiobookshelf")
    );
    assert_eq!(said("a-strangers"), None);

    let ctx = cut_off("cut-off-sourced", recording(), &kept());
    let named = super::again(&ctx, PLUGIN).detail;
    assert_eq!(named, Some(super::command(&installed())));
}

/// A move that was cut off changes nothing where the engine does not say what stands, or does not
/// take away the new one made beside the one from before; one it does not start again is said.
#[tokio::test]
async fn a_move_cut_off_that_cannot_be_undone_is_said() {
    let record = recorded(Some(before("id-audiobookshelf")));
    let mut unheard = cut_off("cut-off-moved-absent", recording(), &record);
    unheard.seams.engine = Arc::new(Reporting::absent());
    let refused = stopped(&unheard).await.err().map(|one| one.code);
    assert_eq!(refused, Some(UNCLAIMED_RUNNING));

    let beside = recorded(Some(before("another")));
    let mut kept = cut_off("cut-off-moved-kept", refusing("rm"), &beside);
    let made = Reporting::holding(&[SERVICE], Lifecycle::Created, Health::Healthy);
    let mut held = crate::ports::docker::Engine::list(&made, "lemonfiber")
        .await
        .unwrap_or_default();
    let mut stood = held.clone();
    for one in &mut stood {
        one.id = "another".to_owned();
    }
    held.extend(stood);
    kept.seams.engine = Arc::new(Reporting::of(held));
    let refused = stopped(&kept).await.err().map(|one| one.code);
    assert_eq!(refused, Some(UNCLAIMED_RUNNING));

    let mut resting = cut_off("cut-off-moved-unstarted", refusing("start"), &record);
    resting.seams.engine = Arc::new(Reporting::holding(
        &[SERVICE],
        Lifecycle::Exited,
        Health::Healthy,
    ));
    let told = said(&resting).await;
    assert!(
        matches!(told.first().map(|one| &one.state), Some(State::Failed { detail })
            if detail.contains("could not be started again")),
        "{told:?}"
    );
    let again = super::moving::told(&resting);
    assert!(again.is_empty(), "it is said once: {again:?}");
}

/// A move made over one that was cut off keeps what stood before the first; nothing is known of
/// one whose record does not read, and what stands is asked of the engine where none was cut off.
#[tokio::test]
async fn a_move_over_one_cut_off_keeps_what_stood_before_the_first() {
    let mut would = installed();
    for placed in &mut would.services {
        placed.replaces = Some(SERVICE.to_owned());
    }
    let first = cut_off(
        "cut-off-stood",
        recording(),
        &recorded(Some(before("the-first"))),
    );
    let kept = super::moving::stood(&first, &would).await;
    assert_eq!(kept, Some(before("the-first")));

    let unread = cut_off("cut-off-stood-unread", recording(), b"{");
    assert_eq!(super::moving::stood(&unread, &would).await, None);

    let at = crate::settings::before::record_of(&first, PLUGIN).unwrap_or_default();
    assert!(std::fs::remove_file(at).is_ok());
    let now = super::moving::stood(&first, &would).await;
    assert_eq!(now, Some(before("id-audiobookshelf")));

    let mut rehearsing = first;
    rehearsing.dry_run = true;
    assert!(super::moving::told(&rehearsing).is_empty());
}

/// One from before the move that lemonfiber stopped itself since stays stopped.
#[tokio::test]
async fn a_service_stopped_on_purpose_since_its_move_was_cut_off_stays_stopped() {
    let runner = recording();
    let record = recorded(Some(before("id-audiobookshelf")));
    let mut ctx = cut_off("cut-off-moved-halted", runner.clone(), &record);
    ctx.seams.engine = Arc::new(Reporting::holding(
        &[SERVICE],
        Lifecycle::Exited,
        Health::Healthy,
    ));
    let at = crate::app::targets::beside_env(&ctx, crate::config::paths::HALTED);
    let halted = r#"{"services":{"audiobookshelf":["id-audiobookshelf"]}}"#;
    assert!(std::fs::write(at.unwrap_or_default(), halted).is_ok());

    assert!(stopped(&ctx).await.is_ok_and(|said| said.is_empty()));

    assert!(!runner.ran("start"), "{:?}", runner.seen());
}
