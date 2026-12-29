use std::sync::Arc;

use super::{here, Here};
use crate::app::engine::halted;
use crate::app::Ctx;
use crate::autostart::run::{load, save};
use crate::config::{Protocols, Settings};
use crate::ports::docker::{Health, Lifecycle};
use crate::stack::compose::Action;
use crate::test_support::{a_context, Holds as _, Reporting};

/// A machine whose engine is `engine` and whose last start named `forms`, or that never
/// started any.
fn machine(name: &str, forms: Option<&[&str]>, engine: Reporting) -> Ctx {
    machine_with(name, forms, engine, Protocols::both())
}

fn machine_with(
    name: &str,
    forms: Option<&[&str]>,
    engine: Reporting,
    protocols: Protocols,
) -> Ctx {
    let dir = crate::app::fixtures::scratch(name);
    let _ = std::fs::remove_dir_all(dir.to_path_buf());
    let settings = Settings {
        env_file: Some(dir.join(".env")),
        protocols,
        ..Settings::default()
    };
    let ctx = a_context()
        .holding(dir)
        .engine(Arc::new(engine))
        .settings(settings)
        .build();
    crate::test_support::adapted::parts_recorded(&ctx);
    if let Some(forms) = forms {
        let named: Vec<String> = forms.iter().map(|form| (*form).to_owned()).collect();
        let mut returning = load(&ctx);
        returning.started(&named);
        save(&ctx, &returning);
    }
    ctx
}

fn holding(services: &[&str]) -> Reporting {
    Reporting::holding(services, Lifecycle::Running, Health::Healthy)
}

async fn read(ctx: &Ctx) -> Here {
    let watched = crate::seed::run::read_watched(ctx).map(|(watched, _)| watched);
    assert!(watched.is_ok(), "{watched:?}");
    let watched = watched.unwrap_or_else(|_| unreachable!("asserted to be read above"));
    let read = here(ctx, &watched).await;
    assert!(read.is_ok(), "{read:?}");
    read.unwrap_or_default()
}

/// Which of `services` are in the stack here.
fn among<'a>(here: &Here, services: &[&'a str]) -> Vec<&'a str> {
    services
        .iter()
        .copied()
        .filter(|service| here.holds(service))
        .collect()
}

#[tokio::test]
async fn a_service_no_started_form_holds_is_not_in_the_stack_here() {
    let ctx = machine("here-library", Some(&["library"]), holding(&[]));
    let here = read(&ctx).await;
    assert_eq!(
        among(&here, &["jellyfin", "navidrome", "sonarr", "prowlarr"]),
        ["jellyfin", "navidrome"]
    );
    assert_eq!(here.unread, None);
}

#[tokio::test]
async fn a_start_naming_no_form_puts_every_service_in_the_stack_here() {
    let ctx = machine("here-every", Some(&[]), holding(&[]));
    let services = ["jellyfin", "sonarr", "prowlarr"];
    assert_eq!(among(&read(&ctx).await, &services), services);
}

#[tokio::test]
async fn where_nothing_was_ever_started_only_a_container_puts_a_service_in_the_stack_here() {
    let ctx = machine("here-never", None, holding(&["sonarr"]));
    assert_eq!(
        among(&read(&ctx).await, &["jellyfin", "sonarr", "prowlarr"]),
        ["sonarr"]
    );
}

#[tokio::test]
async fn a_form_started_beside_another_keeps_what_the_first_one_runs() {
    let ctx = machine("here-beside", Some(&["library"]), holding(&["sonarr"]));
    assert_eq!(
        among(&read(&ctx).await, &["jellyfin", "sonarr", "radarr"]),
        ["jellyfin", "sonarr"]
    );
}

#[tokio::test]
async fn a_container_lemonfiber_stopped_puts_nothing_in_and_a_stopped_form_s_service_stays() {
    let engine = Reporting::holding(&["sonarr", "jellyfin"], Lifecycle::Exited, Health::None);
    let ctx = machine("here-stopped", Some(&["library"]), engine.exiting(0));
    let stopped = vec!["sonarr".to_owned(), "jellyfin".to_owned()];
    halted::after(&ctx, &Action::Stop(stopped.clone()), &stopped).await;
    assert_eq!(
        among(&read(&ctx).await, &["jellyfin", "sonarr"]),
        ["jellyfin"]
    );
}

#[tokio::test]
async fn a_service_the_configuration_leaves_out_of_its_form_is_not_in_the_stack_here() {
    let usenet = Protocols {
        torrent: false,
        usenet: true,
    };
    let ctx = machine_with("here-narrowed", Some(&["dl"]), holding(&[]), usenet);
    assert_eq!(
        among(&read(&ctx).await, &["sabnzbd", "qbittorrent", "gluetun"]),
        ["sabnzbd"]
    );
}

#[tokio::test]
async fn an_engine_that_does_not_answer_leaves_what_the_started_forms_hold_and_says_so() {
    let ctx = machine("here-unread", Some(&["library"]), Reporting::absent());
    let here = read(&ctx).await;
    assert_eq!(among(&here, &["jellyfin", "sonarr"]), ["jellyfin"]);
    assert!(here.unread.is_some());
}

#[tokio::test]
async fn a_part_its_form_holds_that_was_never_installed_is_not_in_the_stack_here() {
    let ctx = machine("here-uninstalled", Some(&["library"]), holding(&[]));
    if let Some(kept) = crate::app::plugins::kept_at(&ctx) {
        let _ = std::fs::remove_file(kept);
    }
    assert!(among(&read(&ctx).await, &["jellyfin", "navidrome", "caddy"]).is_empty());
}

#[tokio::test]
async fn a_service_waiting_for_what_only_the_operator_gives_is_in_the_stack_here() {
    let ctx = machine("here-waiting", Some(&["dl"]), holding(&[]));
    let waits = crate::seed::run::read_watched(&ctx)
        .is_ok_and(|(_, fillers)| fillers.service("gluetun").is_none());
    assert!(waits, "gluetun waits for its tunnel here");
    assert_eq!(among(&read(&ctx).await, &["gluetun"]), ["gluetun"]);
}
