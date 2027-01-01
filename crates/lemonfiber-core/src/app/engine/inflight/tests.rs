use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use super::{
    Because, Clients, InFlightReport, Unread, coming_down, in_flight, interrupting,
    said_interrupting, stopped_beside,
};
use crate::app::Ctx;
use crate::config::{Protocols, Settings};
use crate::dashboard::Protocol;
use crate::ports::docker::{Health, Lifecycle};
use crate::ports::http::Http;
use crate::test_support::{a_context, env_without_password, nowhere, torrent, usenet};
use lemonfiber_fixtures::heard::Heard;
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

    assert!(found.quiet());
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
        .downloads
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

    assert!(!direct.quiet());
    assert_eq!(read, Ok(crate::app::Outcome::InFlight(direct)));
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
        .downloads
        .iter()
        .map(|download| download.name.as_str())
        .collect();
    assert_eq!(names, vec![torrent::CARRIED]);
}

/// What a stop of `services` is told it interrupts, by name, where a plugin of somebody
/// else's joining `joins` is carrying a download.
async fn interrupted_beside_theirs(tag: &str, joins: &[&str], services: &[&str]) -> Vec<String> {
    let env = env_without_password(tag);
    let settings = Settings {
        protocols: Protocols::both(),
        env_file: Some(env.to_path_buf()),
        ..Settings::default()
    };
    let answering = Fake::by_path(vec![torrent::transfers(&[torrent::carrying()])]);
    let ctx = torrent::reaching_theirs(
        a_context()
            .settings(settings)
            .build()
            .with_patience(Duration::ZERO)
            .with_http(answering as Arc<dyn Http>),
        joins,
    );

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

/// The torrent client of somebody else's plugin, which `lifecycle` says of, named by a stop
/// of its service, where it does not answer.
async fn unread_of_theirs(tag: &str, lifecycle: Option<Lifecycle>) -> InFlightReport {
    let env = env_without_password(tag);
    let settings = Settings {
        env_file: Some(env.to_path_buf()),
        ..Settings::default()
    };
    let mut ctx = torrent::reaching_theirs(
        a_context()
            .settings(settings)
            .build()
            .with_patience(Duration::ZERO)
            .with_http(Fake::silent() as Arc<dyn Http>),
        &["dl"],
    );
    ctx.seams.engine = match lifecycle {
        Some(state) => Arc::new(Reporting::holding(
            &[torrent::THEIR_CLIENT],
            state,
            Health::Healthy,
        )),
        None => Arc::new(Reporting::absent()),
    };
    in_flight(&ctx, &[], &named(&[torrent::THEIR_CLIENT])).await
}

/// A client that runs and does not answer is named by the service a stop interrupts, and
/// one the engine cannot speak for as well.
#[tokio::test]
async fn a_client_that_does_not_answer_is_named() {
    for lifecycle in [
        Some(Lifecycle::Running),
        Some(Lifecycle::Paused),
        Some(Lifecycle::Restarting),
        None,
    ] {
        let found = unread_of_theirs("in-flight-silent", lifecycle).await;

        assert_eq!(
            found,
            InFlightReport {
                downloads: Vec::new(),
                unread: vec![Unread {
                    service: torrent::THEIR_CLIENT.to_owned(),
                    protocol: Protocol::Torrent,
                    because: Because::Unasked,
                }],
            },
            "{lifecycle:?}"
        );
        assert!(!found.quiet());
    }
}

/// A client that answers with a refusal is named as one that answered, and one nothing came
/// back from as one that did not.
#[tokio::test]
async fn a_client_that_refuses_is_told_apart_from_one_that_does_not_answer() {
    let (at, _) = torrent::transfers(&[]);
    for (answer, because) in [
        (torrent::refusing(), Because::Refused),
        (torrent::unavailable(), Because::Silent),
        (
            lemonfiber_fixtures::http::Answer::unreached("nothing answered"),
            Because::Silent,
        ),
    ] {
        let env = env_without_password("in-flight-refusing");
        let settings = Settings {
            env_file: Some(env.to_path_buf()),
            ..Settings::default()
        };
        let ctx = torrent::reaching_theirs(
            a_context()
                .settings(settings)
                .build()
                .with_patience(Duration::ZERO)
                .with_http(Fake::by_path(vec![(at, answer)]) as Arc<dyn Http>),
            &["dl"],
        );

        let found = in_flight(&ctx, &[], &named(&[torrent::THEIR_CLIENT])).await;

        let why: Vec<Because> = found.unread.iter().map(|one| one.because).collect();
        assert_eq!(why, vec![because]);
    }
}

/// Asked over one protocol, the clients of the other are asked nothing, however they stand.
#[tokio::test]
async fn asking_over_one_protocol_asks_no_client_of_the_other() {
    let fake = usenet::beside_torrents(&[torrent::carrying()], &[usenet::carrying()]);
    let env = env_without_password("in-flight-moving");
    let ctx = reaching(Arc::clone(&fake) as Arc<dyn Http>, Some(env.to_path_buf()));

    let found = coming_down(&ctx, Clients::Moving(&[Protocol::Usenet])).await;

    let names: Vec<&str> = found
        .downloads
        .iter()
        .map(|download| download.name.as_str())
        .collect();
    assert_eq!(names, vec![usenet::CARRIED]);
    assert!(found.unread.is_empty(), "{found:?}");
    let asked = |operation: &str| {
        fake.requests()
            .iter()
            .any(|request| request.url.contains(operation))
    };
    assert!(!asked(torrent::operation("transfers")));
}

/// What starts a service again says of a client there that did not answer that it cannot be
/// told what is interrupted.
#[tokio::test]
async fn a_restart_names_a_client_that_did_not_answer() {
    let env = env_without_password("in-flight-said");
    let settings = Settings {
        env_file: Some(env.to_path_buf()),
        ..Settings::default()
    };
    let heard = Arc::new(Heard::default());
    let ctx = torrent::reaching_theirs(
        a_context()
            .settings(settings)
            .build()
            .with_patience(Duration::ZERO)
            .with_http(Fake::silent() as Arc<dyn Http>)
            .with_narrator(Arc::clone(&heard) as Arc<dyn crate::ports::Narrator>),
        &["dl"],
    );

    said_interrupting(&ctx, "guard starts again", &named(&[torrent::THEIR_CLIENT])).await;

    let said = heard.said();
    assert_eq!(said.len(), 2, "{said:?}");
    assert!(said.concat().contains(torrent::THEIR_CLIENT), "{said:?}");
}

/// A client the engine says does not run has nothing a stop interrupts.
#[tokio::test]
async fn a_client_that_does_not_run_is_not_named() {
    for lifecycle in [Lifecycle::Exited, Lifecycle::Created, Lifecycle::Dead] {
        let found = unread_of_theirs("in-flight-stopped", Some(lifecycle)).await;

        assert!(found.quiet(), "{lifecycle:?}: {found:?}");
    }
}

/// A plugin's own service is asked by its id, the client and the adapter in front of it
/// alike, as the reading of its removal names them.
#[tokio::test]
async fn naming_a_plugins_own_service_names_what_it_is_carrying() {
    for service in [torrent::THEIR_CLIENT, torrent::THEIRS.adapter] {
        let found = interrupted_beside_theirs("in-flight-theirs", &["dl"], &[service]).await;

        assert_eq!(found, vec![torrent::CARRIED], "{service}");
    }
}

/// A client declared to run beside a service stops with it, so a stop naming that service
/// alone names what the client is carrying.
#[tokio::test]
async fn a_client_that_stops_with_a_named_service_is_asked_with_it() {
    let env = env_without_password("in-flight-with");
    let settings = Settings {
        env_file: Some(env.to_path_buf()),
        ..Settings::default()
    };
    let ctx = torrent::reaching_theirs(
        a_context()
            .settings(settings)
            .build()
            .with_patience(Duration::ZERO)
            .with_http(
                Fake::by_path(vec![torrent::transfers(&[torrent::carrying()])]) as Arc<dyn Http>,
            ),
        &["dl"],
    );
    let named_alone = in_flight(&ctx, &[], &named(&["guard"])).await;
    if let Some(mut theirs) = torrent::theirs(&["dl"]) {
        for placed in &mut theirs.services {
            if placed.service == torrent::THEIR_CLIENT {
                placed.fields.with = Some("guard".to_owned());
            }
        }
        torrent::THEIRS.moved_in_as(&ctx, theirs);
    }

    let found = in_flight(&ctx, &[], &named(&["guard"])).await;

    assert!(named_alone.quiet(), "{named_alone:?}");
    let names: Vec<&str> = found
        .downloads
        .iter()
        .map(|download| download.name.as_str())
        .collect();
    assert_eq!(names, vec![torrent::CARRIED]);
}

/// A plugin naming only forms the stack no longer declares joins no plan, and a stop of its
/// services by name reaches them all the same.
#[tokio::test]
async fn a_plugin_whose_forms_are_gone_still_names_what_it_is_carrying() {
    let found = interrupted_beside_theirs(
        "in-flight-formless",
        &["long-gone"],
        &[torrent::THEIR_CLIENT],
    )
    .await;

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

    assert!(found.quiet(), "{found:?}");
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

    assert!(in_flight(&ctx, &named(&["dl"]), &[]).await.quiet());
}

/// A client already on its way down cannot be asked, and a teardown blocked on
/// one that is not there would fire exactly when it is least wanted.
#[tokio::test]
async fn a_client_that_will_not_answer_contributes_nothing() {
    let ctx = reaching(Fake::silent(), None);

    assert!(in_flight(&ctx, &named(&["dl"]), &[]).await.quiet());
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

    assert!(in_flight(&ctx, &named(&["dl"]), &[]).await.quiet());
}

#[tokio::test]
async fn a_form_the_stack_does_not_declare_finds_nothing() {
    let ctx = reaching(Fake::silent(), None);

    assert!(
        in_flight(&ctx, &named(&["no-such-form"]), &[])
            .await
            .quiet()
    );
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
