use super::{beside, holding, leaving, moved};
use crate::docker::{Criticality, Service, State};

fn service(id: &str, state: State) -> Service {
    Service {
        id: id.to_owned(),
        name: id.to_owned(),
        describes: format!("what {id} is for"),
        profile: "media".to_owned(),
        forms: Vec::new(),
        state,
        criticality: Criticality::Core,
        depends_on: Vec::new(),
        exit: None,
        own: None,
    }
}

/// The whole point of the verb: a service both shapes hold is not touched.
#[test]
fn a_service_the_new_shape_also_holds_is_kept_rather_than_restarted() {
    let running = vec![
        service("jellyfin", State::Healthy),
        service("qbittorrent", State::Healthy),
    ];
    let holds = vec!["jellyfin".to_owned(), "sonarr".to_owned()];

    let switched = moved(&running, &holds);

    assert_eq!(switched.kept, vec!["jellyfin".to_owned()]);
    assert_eq!(
        switched.stopped,
        vec!["qbittorrent".to_owned()],
        "only what fell outside the new closure is stopped"
    );
    assert_eq!(
        switched.started,
        vec!["sonarr".to_owned()],
        "and only what the new closure adds is started"
    );
}

#[test]
fn nothing_running_means_a_switch_starts_everything_and_stops_nothing() {
    let switched = moved(&[], &["sonarr".to_owned(), "radarr".to_owned()]);
    assert!(switched.stopped.is_empty() && switched.kept.is_empty());
    assert_eq!(
        switched.started,
        vec!["sonarr".to_owned(), "radarr".to_owned()]
    );
}

/// A container that exists and is not running has nothing to stop, so naming it
/// would produce a Compose command that did nothing and a report that lied.
#[test]
fn a_service_that_is_not_up_is_not_something_to_stop() {
    let running = vec![
        service("prowlarr", State::Stopped),
        service("bazarr", State::Absent),
        service("flaresolverr", State::Failed),
    ];
    let switched = moved(&running, &[]);
    assert!(
        switched.stopped.is_empty(),
        "{:?} is stopped, absent or already exited",
        switched.stopped
    );
}

/// Crash-looping is the case that most wants stopping — it is up, repeatedly.
#[test]
fn a_crash_looping_service_outside_the_new_shape_is_stopped() {
    let running = vec![service("sabnzbd", State::CrashLooping)];
    assert_eq!(moved(&running, &[]).stopped, vec!["sabnzbd".to_owned()]);
}

/// The operating system owns a native media server, so a switch neither starts it
/// nor claims to have.
#[test]
fn a_host_managed_service_is_neither_started_nor_stopped() {
    let running = vec![service("jellyfin", State::HostManaged)];
    let switched = moved(&running, &["jellyfin".to_owned()]);
    assert!(
        switched.started.is_empty() && switched.stopped.is_empty() && switched.kept.is_empty(),
        "{switched:?}"
    );
}

/// The subtle one: Compose will not accept a service name whose profile is not
/// active, so the stop command has to name the profiles being left.
#[test]
fn the_stop_names_the_profiles_it_is_leaving_not_the_ones_it_is_going_to() {
    let running = [
        service("jellyfin", State::Healthy),
        Service {
            profile: "torrent".to_owned(),
            ..service("qbittorrent-adapter", State::Healthy)
        },
    ];

    let plan = leaving(&running, &["qbittorrent-adapter".to_owned()]);

    assert_eq!(plan.profiles.into_iter().collect::<Vec<_>>(), ["torrent"]);
}

/// What the project holds back is in the new shape all the same: a switch leaves its
/// container as it stands, and never says it starts one.
#[test]
fn a_service_the_new_shape_holds_back_is_kept_where_it_runs_and_never_started() {
    let elsewhere = |id: &str, state| Service {
        profile: "torrent".to_owned(),
        ..service(id, state)
    };
    let running = [
        service("jellyfin", State::Healthy),
        service("reader", State::Healthy),
        service("reader-adapter", State::Stopped),
        elsewhere("client", State::Healthy),
    ];
    let plan = crate::stack::closure::Plan::one("jellyfin", "media");

    let switched = moved(
        &running,
        &holding(&plan, &["jellyfin".to_owned()], &running),
    );

    assert_eq!(switched.kept, ["jellyfin", "reader"]);
    assert_eq!(switched.started, Vec::<String>::new());
    assert_eq!(switched.stopped, ["client"]);
}

/// The fence of a service left behind is stopped with it, held back or not, and that of a
/// service kept is left alone.
#[test]
fn what_lemonfiber_writes_beside_a_service_left_behind_is_stopped_with_it() {
    let mut project = crate::test_support::a_project(
        "\
services:
  client: { profiles: [torrent] }
  client-fence: { profiles: [torrent] }
  waiting-fence: { profiles: [lemonfiber.waiting, lemonfiber.stopping.torrent] }
  reader-fence: { profiles: [media] }
",
    );
    for service in ["client", "waiting", "reader"] {
        project
            .fences
            .insert(service.to_owned(), crate::fence::of(service));
    }
    let plan = crate::stack::closure::Plan::one("client", "torrent");

    assert_eq!(beside(&plan, &project), ["client-fence", "waiting-fence"]);
}
