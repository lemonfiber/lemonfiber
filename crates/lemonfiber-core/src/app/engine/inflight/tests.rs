use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use super::{in_flight, interrupting, stopped_beside};
use crate::app::Ctx;
use crate::config::{Protocols, Settings};
use crate::plugin::Installed;
use crate::ports::http::Http;
use crate::test_support::adapted::Adapted;
use crate::test_support::{a_context, env_without_password, nowhere, torrent, usenet};
use lemonfiber_fixtures::http::Fake;
use lemonfiber_fixtures::support::Reporting;

/// The forms an operator names, as the engine takes them.
fn named(forms: &[&str]) -> Vec<String> {
    forms.iter().map(|form| (*form).to_owned()).collect()
}

/// A context that can reach both download clients: each moved into its plugin where
/// `env_file` gives it somewhere to be recorded, and both protocols in play so a plan
/// holds both.
fn reaching(http: Arc<dyn Http>, env_file: Option<PathBuf>) -> Ctx {
    let settings = Settings {
        protocols: Protocols::both(),
        env_file,
        ..Settings::default()
    };
    usenet::reaching_beside_torrents(
        a_context()
            .settings(settings)
            .build()
            .with_patience(Duration::ZERO)
            .with_http(http),
    )
}

/// How many downloads a restart interrupts is said, and nothing where it interrupts none.
#[test]
fn a_restart_says_how_many_downloads_it_interrupts() {
    let said = |downloads| interrupting("guard starts again", downloads);

    assert_eq!(said(0), "guard starts again");
    assert!(said(1).ends_with(", which interrupts 1 download"));
    assert!(said(2).ends_with(", which interrupts 2 downloads"));
}

/// The whole reason this is safe to put on the teardown path: a form with no
/// download client in it does not go to the network to find that out.
#[tokio::test]
async fn a_form_holding_no_client_asks_nothing_at_all() {
    let fake = Fake::silent();
    let ctx = reaching(Arc::clone(&fake) as Arc<dyn Http>, None);

    let found = in_flight(&ctx, &named(&["search"]), &[]).await;

    assert!(found.is_empty());
    assert!(
        fake.requests().is_empty(),
        "a form with no download client made requests anyway"
    );
}

#[tokio::test]
async fn both_clients_say_what_they_are_working_on() {
    let fake = usenet::beside_torrents(&[torrent::carrying()], &[usenet::carrying()]);
    let env = env_without_password("in-flight");
    let ctx = reaching(Arc::clone(&fake) as Arc<dyn Http>, Some(env.to_path_buf()));

    let found = in_flight(&ctx, &named(&["dl"]), &[]).await;

    let names: Vec<&str> = found
        .iter()
        .map(|download| download.name.as_str())
        .collect();
    assert!(names.contains(&torrent::CARRIED), "{names:?}");
    assert!(names.contains(&usenet::CARRIED), "{names:?}");
}

/// Naming a finished download would be warning about work stopping cannot undo.
/// What is in flight is read through the dispatcher as the same answer, under its own kind.
#[tokio::test]
async fn what_is_in_flight_is_read_through_dispatch() {
    let fake = usenet::beside_torrents(&[torrent::carrying()], &[usenet::carrying()]);
    let env = env_without_password("in-flight-dispatched");
    let ctx = reaching(Arc::clone(&fake) as Arc<dyn Http>, Some(env.to_path_buf()));

    let direct = in_flight(&ctx, &named(&["dl"]), &[]).await;
    let read = crate::app::dispatch(
        crate::app::Command::InFlight {
            forms: named(&["dl"]),
            services: Vec::new(),
        },
        &ctx,
    )
    .await;

    assert!(!direct.is_empty());
    assert_eq!(
        read,
        Ok(crate::app::Outcome::InFlight(super::InFlightReport {
            downloads: direct
        }))
    );
}

/// Naming a download client asks that client alone, so a stop of one service is told only
/// what stopping it would interrupt.
#[tokio::test]
async fn naming_a_service_asks_that_client_alone() {
    let fake = usenet::beside_torrents(&[torrent::carrying()], &[usenet::carrying()]);
    let env = env_without_password("in-flight-named");
    let ctx = reaching(Arc::clone(&fake) as Arc<dyn Http>, Some(env.to_path_buf()));

    let found = in_flight(&ctx, &named(&["dl"]), &named(&[torrent::PLUGIN])).await;

    let names: Vec<&str> = found
        .iter()
        .map(|download| download.name.as_str())
        .collect();
    assert_eq!(names, vec![torrent::CARRIED]);
}

/// A torrent client a plugin of somebody else's brings, and the adapter in front of it.
const THEIRS: Adapted = Adapted {
    plugin: "their-torrents",
    adapter: "their-torrents-adapter",
    port: torrent::MOVED.port,
};

/// The client itself, which its adapter stands in front of.
const THEIR_CLIENT: &str = "their-torrents-client";

/// The torrent client's plugin as somebody else's, whose services join `forms`.
fn theirs(forms: &[&str]) -> Option<Installed> {
    torrent::moved().map(|mut installed| {
        THEIRS.plugin.clone_into(&mut installed.plugin);
        installed.forms = named(forms);
        for placed in &mut installed.services {
            placed.replaces = None;
            placed.service = if placed.service == torrent::ADAPTER {
                placed.fronts = Some(THEIR_CLIENT.to_owned());
                THEIRS.adapter.to_owned()
            } else {
                THEIR_CLIENT.to_owned()
            };
        }
        installed
    })
}

/// What a stop of `services` is told it interrupts, by name, where a plugin of somebody
/// else's joining `joins` is carrying a download.
async fn interrupted_beside_theirs(tag: &str, joins: &[&str], services: &[&str]) -> Vec<String> {
    use crate::ports::docker::{Health, Lifecycle};

    let env = env_without_password(tag);
    let settings = Settings {
        protocols: Protocols::both(),
        env_file: Some(env.to_path_buf()),
        ..Settings::default()
    };
    let answering = Fake::by_path(vec![torrent::transfers(&[torrent::carrying()])]);
    let mut ctx = a_context()
        .settings(settings)
        .build()
        .with_patience(Duration::ZERO)
        .with_http(answering as Arc<dyn Http>);
    ctx.seams.engine = Arc::new(
        Reporting::holding(&[THEIRS.adapter], Lifecycle::Running, Health::Healthy).forwarding(&[(
            THEIRS.adapter,
            "127.0.0.1",
            THEIRS.port,
            torrent::MOVED.contract(),
        )]),
    );
    if let Some(installed) = theirs(joins) {
        THEIRS.moved_in_as(&ctx, installed);
    }

    let read = crate::app::dispatch(
        crate::app::Command::InFlight {
            forms: Vec::new(),
            services: named(services),
        },
        &ctx,
    )
    .await;
    match read {
        Ok(crate::app::Outcome::InFlight(report)) => report
            .downloads
            .into_iter()
            .map(|download| download.name)
            .collect(),
        _ => Vec::new(),
    }
}

/// A plugin's own service is asked by its id, the client and the adapter in front of it
/// alike, as the reading of its removal names them.
#[tokio::test]
async fn naming_a_plugins_own_service_names_what_it_is_carrying() {
    for service in [THEIR_CLIENT, THEIRS.adapter] {
        let found = interrupted_beside_theirs("in-flight-theirs", &["dl"], &[service]).await;

        assert_eq!(found, vec![torrent::CARRIED], "{service}");
    }
}

/// A plugin naming only forms the stack no longer declares joins no plan, and a stop of its
/// services by name reaches them all the same.
#[tokio::test]
async fn a_plugin_whose_forms_are_gone_still_names_what_it_is_carrying() {
    let found =
        interrupted_beside_theirs("in-flight-formless", &["long-gone"], &[THEIR_CLIENT]).await;

    assert_eq!(found, vec![torrent::CARRIED]);
}

/// A stop of the whole stack activates no profile of a plugin whose forms are gone, so
/// it interrupts nothing there.
#[tokio::test]
async fn a_stop_of_everything_names_nothing_of_a_plugin_whose_forms_are_gone() {
    let joining = interrupted_beside_theirs("in-flight-whole", &["dl"], &[]).await;
    let formless = interrupted_beside_theirs("in-flight-whole-formless", &["long-gone"], &[]).await;

    assert_eq!(joining, vec![torrent::CARRIED]);
    assert!(formless.is_empty(), "{formless:?}");
}

/// Naming services none of which downloads asks nothing at all, as a form holding no
/// client does.
#[tokio::test]
async fn naming_services_holding_no_client_asks_nothing_at_all() {
    let fake = usenet::beside_torrents(&[torrent::carrying()], &[usenet::carrying()]);
    let env = env_without_password("in-flight-unnamed");
    let ctx = reaching(Arc::clone(&fake) as Arc<dyn Http>, Some(env.to_path_buf()));

    let found = in_flight(&ctx, &named(&["dl"]), &named(&["no-such-service"])).await;

    assert!(found.is_empty(), "{found:?}");
    assert!(
        fake.requests().is_empty(),
        "services holding no download client made requests anyway"
    );
}

#[tokio::test]
async fn a_download_that_has_finished_is_not_in_flight() {
    let fake = usenet::beside_torrents(&[torrent::finished()], &[]);
    let env = env_without_password("finished");
    let ctx = reaching(Arc::clone(&fake) as Arc<dyn Http>, Some(env.to_path_buf()));

    assert!(in_flight(&ctx, &named(&["dl"]), &[]).await.is_empty());
}

/// A client already on its way down cannot be asked, and a teardown blocked on
/// one that is not there would fire exactly when it is least wanted.
#[tokio::test]
async fn a_client_that_will_not_answer_contributes_nothing() {
    let ctx = reaching(Fake::silent(), None);

    assert!(in_flight(&ctx, &named(&["dl"]), &[]).await.is_empty());
}

#[tokio::test]
async fn a_stack_that_cannot_be_read_finds_nothing() {
    let settings = Settings {
        protocols: Protocols::both(),
        ..Settings::default()
    };
    let ctx = a_context()
        .over(nowhere())
        .settings(settings)
        .build()
        .with_http(Fake::silent());

    assert!(in_flight(&ctx, &named(&["dl"]), &[]).await.is_empty());
}

#[tokio::test]
async fn a_form_the_stack_does_not_declare_finds_nothing() {
    let ctx = reaching(Fake::silent(), None);

    assert!(in_flight(&ctx, &named(&["no-such-form"]), &[])
        .await
        .is_empty());
}

/// A plugin the bundle installs stops with the stack profile its bundle entry names,
/// so its clients are among those a teardown of that profile asks, and a
/// teardown of any other leaves it out.
#[test]
fn a_moved_plugin_is_stopped_with_the_profile_its_bundle_entry_names() {
    let mut ctx = a_context().build();
    let env = crate::test_support::env_without_password("in-flight-moved");
    ctx.settings.env_file = Some(env.to_path_buf());
    crate::test_support::media::moved_in(&ctx);
    let named: Vec<String> = crate::test_support::media::moved()
        .map(|installed| crate::plugin::profile_of(&installed))
        .into_iter()
        .collect();

    let stopping: Vec<String> = stopped_beside(&ctx, &named)
        .into_iter()
        .map(|installed| installed.plugin)
        .collect();

    assert_eq!(stopping, vec![crate::test_support::media::PLUGIN]);
    assert!(stopped_beside(&ctx, &["search".to_owned()]).is_empty());
}
