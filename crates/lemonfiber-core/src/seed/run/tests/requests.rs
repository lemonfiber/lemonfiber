//! The request service: reached through its adapter, and handed the curators.

use super::*;
use crate::ports::service::{FulfilmentTarget, QualityProfile, RegisteredFolder, RegisteredTarget};
use crate::test_support::curators::{curating as curated_by, TELEVISION};
use crate::test_support::requests::{answered, intake, told, unavailable, REQUESTS};

/// The shipped stack's `services` with its television curator and its request service
/// moved into their plugins, each plugin as `shape` leaves it.
fn moved(
    services: Vec<lemonfiber_manifest::Service>,
    shape: fn(&mut crate::plugin::Installed),
) -> crate::wiring::Fillers {
    let mut installed: Vec<_> = TELEVISION
        .installed()
        .into_iter()
        .chain(REQUESTS.installed())
        .collect();
    installed.iter_mut().for_each(shape);
    fillers_beside(services, &installed, stack_root())
}

/// [`moved`], beside the request gate.
fn gated(shape: fn(&mut crate::plugin::Installed)) -> crate::wiring::Fillers {
    moved(vec![request_gate()], shape)
}

/// The services of `plugin` speaking `library.curate`.
fn curators(
    plugin: &mut crate::plugin::Installed,
) -> impl Iterator<Item = &mut crate::plugin::Placed> {
    plugin
        .services
        .iter_mut()
        .filter(|placed| lemonfiber_contract::speaks(&placed.speaks, "library.curate", 1))
}

/// A context over `http` asking `adapted`, the television curator's minted key kept, with
/// an env file of its own under `name`.
fn asking(name: &str, http: Arc<Fake>, adapted: &[crate::test_support::adapted::Adapted]) -> Ctx {
    let ctx = recorded_ctx(true, None, name).with_http(http);
    TELEVISION.minted(&ctx, MINTED_CURATOR_KEY);
    crate::test_support::adapted::asking(ctx, adapted)
}

/// What the television curator answers when asked for its profiles and its folders, the
/// folders as `folders`.
fn a_curator(folders: Answer) -> Vec<(&'static str, Vec<Answer>)> {
    vec![
        (
            curated_by(TELEVISION, "quality_profiles"),
            vec![answered(&[QualityProfile {
                id: 4,
                name: "HD-1080p".to_owned(),
            }])],
        ),
        (curated_by(TELEVISION, "root_folders"), vec![folders]),
    ]
}

/// The television folder the curator files into.
fn television_folder() -> Answer {
    answered(&[RegisteredFolder {
        id: "1".to_owned(),
        path: "/data/media/tv".to_owned(),
    }])
}

/// A stack with no request gate hands the request service no curator, and says why: it
/// reaches a curator through the gate and no other way.
#[tokio::test]
async fn without_the_gate_no_curator_is_handed_over_and_it_is_said() {
    let http = Fake::by_path_in_turn(a_curator(television_folder()));
    let ctx = asking("targets-ungated", http.clone(), &[TELEVISION, REQUESTS]);

    let wirings =
        super::super::seed_fulfilment_targets(&ctx, &[], &moved(Vec::new(), |_| {})).await;

    assert_eq!(
        wirings
            .iter()
            .map(|wiring| (wiring.connection.as_str(), &wiring.state))
            .collect::<Vec<_>>(),
        vec![(
            "Sonarr into Seerr",
            &crate::seed::State::Unmatched {
                reason: "the request service reaches a curator only through the request gate, \
                         and the stack runs none, so nothing the household asks for is sent \
                         on to it"
                    .to_owned(),
            }
        )],
        "{wirings:?}"
    );
    assert!(
        told::<FulfilmentTarget>(&http.requests(), "add_fulfilment_target", "target").is_empty()
    );
}

/// A pass over a stack with no request gate says that nothing asked for is sent on, and the
/// request service still follows the media server's libraries, no curator named to it.
#[tokio::test]
async fn without_the_gate_a_pass_says_nothing_is_sent_on_and_the_libraries_are_still_followed() {
    let mut routes = a_curator(television_folder());
    routes.extend([
        (intake("initialized"), vec![answered(&true)]),
        (
            intake("fulfilment_targets"),
            vec![answered(&Vec::<RegisteredTarget>::new())],
        ),
        (
            intake("follow_arrivals"),
            vec![answered(&crate::ports::service::Arrivals::default())],
        ),
    ]);
    let http = Fake::by_path_in_turn(routes);
    let ctx = asking("arrivals-ungated", http.clone(), &[TELEVISION, REQUESTS]);

    let wirings = super::super::seed_requests(
        &ctx,
        &[],
        &moved(Vec::new(), |_| {}),
        &mut crate::baseline::Baseline::new(),
    )
    .await;

    let [curator, followed] = wirings.as_slice() else {
        unreachable!("one line for the curator and one for what is followed: {wirings:?}");
    };
    assert_eq!(curator.connection, "Sonarr into Seerr");
    assert!(
        matches!(&curator.state, crate::seed::State::Unmatched { reason }
            if reason.contains("nothing the household asks for is sent on")),
        "{curator:?}"
    );
    assert_eq!(followed.connection, "What arrives, seen by Seerr");
    assert_eq!(followed.state, crate::seed::State::AlreadyWired);
    assert_eq!(
        told::<serde_json::Value>(&http.requests(), "follow_arrivals", "ours"),
        [serde_json::json!([])]
    );
}

/// A stack with no request service is asked nothing at all.
///
/// There is nobody to hand a curator to, and finding that out first is what keeps
/// this from asking every curator in the stack what it holds for no reason.
#[tokio::test]
async fn a_stack_with_no_request_service_is_handed_nothing() {
    let http = Fake::silent();
    let ctx = seed_ctx(true, None, None).with_http(http.clone());

    let wirings = super::super::seed_fulfilment_targets(
        &ctx,
        &[curator("sonarr", 8989, "tv")],
        &fillers_of(vec![curator("sonarr", 8989, "tv")]),
    )
    .await;

    assert!(wirings.is_empty(), "{wirings:?}");
    let asked = http.requests();
    assert!(asked.is_empty(), "the \\*arrs were asked anyway: {asked:?}");
}

/// A request service whose adapter does not answer is handed nothing, and no curator is
/// asked what it holds.
#[tokio::test]
async fn a_request_service_that_does_not_answer_is_handed_nothing() {
    let http = Fake::by_path_in_turn(a_curator(television_folder()));
    let ctx = asking("targets-unanswered", http.clone(), &[TELEVISION]);

    let wirings =
        super::super::seed_fulfilment_targets(&ctx, &[], &moved(Vec::new(), |_| {})).await;

    assert!(wirings.is_empty(), "{wirings:?}");
    assert!(http.requests().is_empty(), "{:?}", http.requests());
}

/// A curator with nowhere to file, or that will not say, is left out.
///
/// The request service must name a folder when it hands a request over. One that
/// cannot be named is a target requests would vanish into, so the curator is not
/// offered at all rather than offered half-configured.
#[tokio::test]
async fn a_curator_that_will_not_say_where_it_files_is_left_out() {
    let mut routes = a_curator(unavailable());
    routes.push((
        intake("fulfilment_targets"),
        vec![answered(&Vec::<RegisteredTarget>::new())],
    ));
    let ctx = asking(
        "targets-unfiled",
        Fake::by_path_in_turn(routes),
        &[TELEVISION, REQUESTS],
    );

    let wirings =
        super::super::seed_fulfilment_targets(&ctx, &[request_gate()], &gated(|_| {})).await;

    assert!(
        wirings.is_empty(),
        "a curator with nowhere to file was handed over: {wirings:?}"
    );
}

/// A curator with no quality profile has nothing to fetch at, so it is left out.
#[tokio::test]
async fn a_curator_with_no_quality_profile_is_left_out() {
    let ctx = asking(
        "targets-unprofiled",
        Fake::by_path_in_turn(vec![
            (
                curated_by(TELEVISION, "quality_profiles"),
                vec![answered(&Vec::<QualityProfile>::new())],
            ),
            (
                curated_by(TELEVISION, "root_folders"),
                vec![television_folder()],
            ),
            (
                intake("fulfilment_targets"),
                vec![answered(&Vec::<RegisteredTarget>::new())],
            ),
        ]),
        &[TELEVISION, REQUESTS],
    );

    let wirings =
        super::super::seed_fulfilment_targets(&ctx, &[request_gate()], &gated(|_| {})).await;

    assert!(
        wirings.is_empty(),
        "a curator with no quality profile was handed over: {wirings:?}"
    );
}

/// A curator whose adapter listens on no port has no route to hand over.
#[tokio::test]
async fn a_curator_publishing_no_port_is_left_out() {
    let ctx = asking(
        "targets-portless",
        Fake::by_path_in_turn(a_curator(television_folder())),
        &[TELEVISION, REQUESTS],
    );

    let wirings = super::super::seed_fulfilment_targets(
        &ctx,
        &[request_gate()],
        &gated(|plugin| {
            curators(plugin).for_each(|placed| placed.listens = None);
        }),
    )
    .await;

    assert!(wirings.is_empty(), "{wirings:?}");
}

/// A stack with no request service has nobody to tell.    /// A stack with no request service has nobody to tell.
#[tokio::test]
async fn nothing_is_handed_over_where_there_is_no_request_service() {
    let ctx = seed_ctx(true, None, None);

    let wirings = super::super::seed_fulfilment_targets(
        &ctx,
        &[curator("sonarr", 8989, "tv")],
        &fillers_of(vec![curator("sonarr", 8989, "tv")]),
    )
    .await;

    assert!(wirings.is_empty(), "{wirings:?}");
}

/// A curator that cannot be read is left out rather than half-registered.
///
/// A target the request service holds but cannot fetch through is worse than one
/// it does not hold: the request is accepted either way, and only the second is
/// visibly missing.
///
/// The curator's adapter holds no key, so nothing can be read from it and nothing is
/// offered.
#[tokio::test]
async fn a_curator_that_cannot_be_read_is_not_handed_over_half_configured() {
    let http = Fake::by_path_in_turn(a_curator(television_folder()));
    let ctx = asking("targets-unread", http.clone(), &[REQUESTS]);

    let wirings =
        super::super::seed_fulfilment_targets(&ctx, &[request_gate()], &gated(|_| {})).await;

    assert!(
        wirings.is_empty(),
        "an *arr nothing could be read from was handed over anyway: {wirings:?}"
    );
}

/// A plugin `intake` whose service stands in for the stack's request service over
/// `request.intake`, beside the television curator moved into its plugin.
fn contracted_requests(
    project: &std::path::Path,
    trusted: &[crate::plugin::first_party::FirstParty],
) -> crate::wiring::Fillers {
    let trusted: Vec<_> = trusted
        .iter()
        .copied()
        .chain(crate::plugin::first_party::EMBEDDED.iter().copied())
        .collect();
    let installed: Vec<_> = TELEVISION
        .installed()
        .into_iter()
        .chain([contracted("intake", "seerr", "request.intake")])
        .collect();
    fillers_trusting(Vec::new(), &installed, project, &trusted)
}

#[tokio::test]
async fn a_contracted_request_service_untrusted_or_unreachable_is_handed_nothing_and_never_as_the_bundled_one(
) {
    for (tag, trusted, keyed) in [
        ("untrusted", &[][..], true),
        ("unkeyed", &first_party("intake")[..], false),
    ] {
        let project =
            lemonfiber_fixtures::scratch::Scratch::new(&format!("requests-contracted-{tag}"));
        let http = Fake::by_path_in_turn(a_curator(television_folder()));
        let ctx = contracted_ctx(&project, "seerr", keyed, http.clone());

        let wirings = super::super::seed_fulfilment_targets(
            &ctx,
            &[curator("sonarr", 8989, "tv")],
            &contracted_requests(&project, trusted),
        )
        .await;

        assert!(
            wirings
                .iter()
                .all(|wiring| !matches!(wiring.state, crate::seed::State::Wired)),
            "{tag}: {wirings:?}"
        );
        assert!(
            !http
                .requests()
                .iter()
                .any(|one| one.url.contains("/lemonfiber/request.intake/")
                    || one.url.contains("/api/v1/")),
            "{tag}: {:?}",
            http.requests()
        );
    }
}

#[tokio::test]
async fn a_first_party_plugin_naming_the_bundled_request_adapter_is_never_asked_with_the_stacks_key(
) {
    let project = lemonfiber_fixtures::scratch::Scratch::new("requests-bundled-plugin");
    let stand_in = crate::test_support::a_placed("seerr", &[], Some(5055));
    let mut asking = crate::test_support::an_installed("asking", vec![stand_in]);
    asking.manifest = "asking-manifest".to_owned();
    asking.tree = crate::test_support::A_TREE.to_owned();
    let trusted = [crate::plugin::first_party::FirstParty {
        plugin: "asking",
        manifest: "asking-manifest",
        tree: crate::test_support::A_TREE,
    }];
    let fillers = fillers_trusting(
        vec![curator("sonarr", 8989, "tv")],
        &[asking],
        &project,
        &trusted,
    );
    let http = Fake::by_path_in_turn(a_curator(television_folder()));
    let ctx = contracted_ctx(&project, "seerr", true, http.clone());

    let wirings =
        super::super::seed_fulfilment_targets(&ctx, &[curator("sonarr", 8989, "tv")], &fillers)
            .await;

    assert!(
        wirings
            .iter()
            .all(|wiring| !matches!(wiring.state, crate::seed::State::Wired)),
        "{wirings:?}"
    );
    assert!(
        !http
            .requests()
            .iter()
            .any(|one| one.url.contains("/api/v1/")),
        "{:?}",
        http.requests()
    );
}

/// `installed`, its request service declaring the minor that says whether its owner is due.
pub(super) fn saying_who_is_due(
    mut installed: crate::plugin::Installed,
) -> crate::plugin::Installed {
    for placed in &mut installed.services {
        for spoken in &mut placed.speaks {
            if spoken.starts_with("request.intake@1") {
                "request.intake@1.4".clone_into(spoken);
            }
        }
    }
    installed
}
