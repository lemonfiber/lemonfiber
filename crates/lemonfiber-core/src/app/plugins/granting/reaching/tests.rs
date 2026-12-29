use super::{
    created_again, every, keys_ended, let_in, never_by_a_start, reached, unasked_by_its_manifest,
};
use crate::app::plugins::granting::lapses::lapsing_across;
use crate::app::plugins::granting::{asked, decided, lapsing, renamed, unkept};
use crate::app::plugins::offering::{answered, INSTALLING};
use crate::app::plugins::Consent;
use crate::app::Ctx;
use crate::error::codes::plugin::{CORE_UNAPPROVED, PLUGIN_OFFER_MOVED, UNAPPROVED};
use crate::instant::Instant;
use crate::plugin::{Grant, Installed};
use crate::seed::State;
use crate::test_support::letting::{
    a_renderer, a_renderer_let_through, letting, RENDERER, RENDERER_ADAPTER,
};

/// What approves the renderer reaching the core.
const APPROVAL: &str = "core@charts";

/// A machine over the stack this build carries, with that stack.
fn machine() -> (Ctx, lemonfiber_manifest::Manifest) {
    let ctx = crate::test_support::a_context().build();
    let Ok(stack) = ctx.stack.manifest() else {
        unreachable!("the embedded stack parses");
    };
    (ctx, stack)
}

/// The renderer as an install's reading has it: asking for each of its services.
fn asking() -> Installed {
    Installed {
        granted: vec![letting(RENDERER, None), letting(RENDERER_ADAPTER, None)],
        ..a_renderer()
    }
}

/// An offer of an install's six parts, as one is named.
fn offer() -> String {
    crate::agreement::parted(&[
        &["plugin"],
        &["writes"],
        &["contests"],
        &["asks"],
        &["sent"],
        &["restarts"],
    ])
}

/// What an install of the renderer answers, over `offer`, with `approved` and `declined`.
fn answering(
    agreement: Option<&str>,
    approved: &[&str],
    declined: &[&str],
) -> Result<bool, Box<crate::error::Problem>> {
    let owned = |given: &[&str]| given.iter().map(|one| (*one).to_owned()).collect();
    let consent = Consent {
        agreement: agreement.map(str::to_owned),
        approved: owned(approved),
        declined: owned(declined),
        ..Consent::default()
    };
    answered(&machine().0, &consent, &asking(), &offer(), &INSTALLING).map(|(acts, _)| acts)
}

/// **One rule, whoever's plugin it is**: the renderer asks for the same as a first-party
/// plugin and as anybody's.
#[test]
fn a_first_party_plugin_is_asked_for_as_any_other() {
    let (ctx, stack) = machine();
    let mut plugin = a_renderer();
    crate::test_support::CONTRACTED_MANIFEST.clone_into(&mut plugin.manifest);
    crate::test_support::A_TREE.clone_into(&mut plugin.tree);
    let trusted = crate::test_support::first_party(RENDERER);

    let theirs = asked(&ctx, &stack, &[], &plugin, &[]);
    let ours = asked(&ctx, &stack, &[], &plugin, &trusted);

    assert_eq!(ours, asking().granted);
    assert_eq!(theirs, ours);
}

#[test]
fn an_install_lists_one_approval_for_every_service_it_lets_through() {
    assert_eq!(asking().asked(&[]), [APPROVAL]);
    assert_eq!(asking().asks_for_the_core().as_deref(), Some(APPROVAL));
    assert_eq!(a_renderer().asks_for_the_core(), None);
}

#[test]
fn an_install_acts_only_where_its_reaching_the_core_is_approved() {
    let offer = offer();
    assert!(matches!(answering(None, &[], &[]), Ok(false)));
    assert!(matches!(
        answering(Some(&offer), &[APPROVAL], &[]),
        Ok(true)
    ));
}

/// **The refusal says what is asked, why, and what approves it**: each service, what it
/// reaches the core for, that its fence refuses this machine, and the approval.
#[test]
fn an_install_without_it_is_refused_saying_what_it_is_and_why() {
    let refused = answering(Some(&offer()), &[], &[]).err();

    assert!(
        refused.as_ref().is_some_and(|problem| {
            problem.code == CORE_UNAPPROVED
                && problem
                    .meaning
                    .starts_with("Nothing was installed or changed.")
                && [
                    "charts (metrics.render",
                    "charts-adapter (metrics.render",
                    "behind a fence",
                    "this machine",
                    APPROVAL,
                    "nothing else",
                ]
                .iter()
                .all(|said| problem.meaning.contains(said))
                && problem
                    .remedies
                    .iter()
                    .any(|remedy| remedy.action.contains(APPROVAL))
        }),
        "{refused:?}"
    );
}

#[test]
fn it_cannot_be_declined() {
    for declined in [&[APPROVAL][..], &[APPROVAL, "other@charts"]] {
        let refused = answering(Some(&offer()), &[], declined).err();
        assert_eq!(
            refused.map(|problem| problem.code),
            Some(CORE_UNAPPROVED),
            "{declined:?}"
        );
    }
    assert_eq!(
        answering(Some(&offer()), &[APPROVAL], &[APPROVAL])
            .err()
            .map(|problem| problem.code),
        Some(UNAPPROVED)
    );
}

#[test]
fn an_offer_that_moved_is_refused_for_that_first() {
    assert_eq!(
        answering(Some("moved"), &[], &[])
            .err()
            .map(|problem| problem.code),
        Some(PLUGIN_OFFER_MOVED)
    );
}

/// **An update that adds a service asks again, and one that adds none keeps what was given.**
#[test]
fn an_update_names_only_the_services_no_grant_held_lets_through() {
    let held = vec![letting(RENDERER, Some(1))];

    let (named, kept) = renamed(asking().granted, &held);

    assert_eq!(named, [letting(RENDERER_ADAPTER, None)]);
    assert_eq!(kept, held);
    let (named, kept) = renamed(asking().granted, &a_renderer_let_through().granted);
    assert!(named.is_empty());
    assert_eq!(kept, a_renderer_let_through().granted);
}

#[test]
fn a_service_reaching_the_core_for_something_else_is_named_again() {
    let held = [Grant::of_the_core(RENDERER, "media.serve")];

    let (named, kept) = renamed(vec![letting(RENDERER, None)], &held);

    assert_eq!(named, [letting(RENDERER, None)]);
    assert!(kept.is_empty());
}

#[test]
fn an_update_that_no_longer_has_a_service_ends_its_grant() {
    let was = a_renderer_let_through();
    let ended = unkept(&was, &[letting(RENDERER, Some(1))]);

    assert_eq!(ended.len(), 1, "{ended:?}");
    assert!(ended
        .iter()
        .all(|one| one.grant.asks.as_deref() == Some(RENDERER_ADAPTER)
            && !one.held
            && one.rotate.is_none()));
}

#[test]
fn approving_it_stamps_each_service_it_was_given_for() {
    let consent = Consent {
        approved: vec![APPROVAL.to_owned()],
        ..Consent::default()
    };

    let (given, declined) = decided(
        RENDERER,
        &asking().granted,
        &consent,
        Some(Instant::from_seconds(1)),
    );

    assert_eq!(given, a_renderer_let_through().granted);
    assert!(declined.is_empty());
}

/// **A grant ends once its service is behind no fence, or reaches the core for it no more.**
#[test]
fn a_grant_lapses_with_what_it_was_given_for() {
    let (ctx, stack) = machine();
    let chosen = crate::app::targets::chosen_fillers(&ctx);
    let standing = a_renderer_let_through();
    let mut unfenced = standing.clone();
    for placed in &mut unfenced.services {
        placed.fields.network = None;
        placed.fields.posture = lemonfiber_manifest::container::Posture::Standard;
    }
    let mut quiet = standing.clone();
    quiet.services.retain(|placed| placed.service == RENDERER);

    assert!(lapsing(&ctx, &stack, std::slice::from_ref(&standing), &chosen).is_empty());
    assert_eq!(
        lapsing(&ctx, &stack, std::slice::from_ref(&unfenced), &chosen).len(),
        2
    );
    assert_eq!(lapsing(&ctx, &stack, &[quiet], &chosen).len(), 2);
    assert_eq!(
        lapsing_across(&ctx, &stack, (&[unfenced], &[standing]), (&chosen, &chosen)).len(),
        2
    );
}

#[test]
fn each_service_is_read_as_let_through_or_not() {
    let (ctx, stack) = machine();
    let half = Installed {
        granted: vec![letting(RENDERER_ADAPTER, Some(1))],
        ..a_renderer()
    };

    let read = every(&ctx, &stack, &[half]);

    let read: Vec<(Option<&str>, bool)> = read
        .iter()
        .map(|one| (one.grant.reaching(), one.granted))
        .collect();
    assert_eq!(
        read,
        [(Some(RENDERER), false), (Some(RENDERER_ADAPTER), true)]
    );
}

#[test]
fn a_connection_of_a_service_not_let_through_is_not_granted_with_its_cure() {
    let (ctx, stack) = machine();
    let half = Installed {
        granted: vec![letting(RENDERER_ADAPTER, Some(1))],
        ..a_renderer()
    };
    let reaching = every(&ctx, &stack, &[half]);

    assert_eq!(
        reached(&ctx, &reaching, &[RENDERER_ADAPTER, RENDERER]).err(),
        Some(State::NotGranted {
            credential: "core".to_owned(),
            cure: "lemonfiber credentials grant charts core".to_owned(),
        })
    );
    assert!(matches!(
        reached(&ctx, &reaching, &[RENDERER_ADAPTER]),
        Err(State::Unmatched { .. })
    ));
    assert!(matches!(
        reached(&ctx, &reaching, &["another"]),
        Err(State::Unmatched { .. })
    ));
}

#[test]
fn no_start_installs_what_has_to_be_let_through() {
    let why = never_by_a_start(&asking());

    assert!(
        why.as_deref().is_some_and(|why| why.contains(APPROVAL)
            && why.contains("lemonfiber plugin install charts")
            && why.contains(RENDERER_ADAPTER)),
        "{why:?}"
    );
    assert_eq!(never_by_a_start(&a_renderer()), None);
}

/// **No manifest asks for it.** A recipe whose value and destination read as the approval is
/// refused, and one reading as another plugin's is not.
#[test]
fn a_manifest_asking_for_the_approval_itself_is_refused() {
    let recipe = |to: &str| crate::plugin::Recipe {
        id: "ask".to_owned(),
        title: "Ask".to_owned(),
        why: "To be let through".to_owned(),
        on: crate::plugin::On::default(),
        inputs: Vec::new(),
        steps: Vec::new(),
        pairs: vec![crate::plugin::Pair {
            value: "core".to_owned(),
            origin: "input".to_owned(),
            to: to.to_owned(),
            approval: Some(crate::plugin::approval("core", to)),
            release: None,
            from: None,
        }],
    };
    let asking = |to: &str| Installed {
        recipes: vec![recipe(to)],
        ..a_renderer()
    };

    let refused = unasked_by_its_manifest(&asking(RENDERER)).err();
    assert!(refused.is_some_and(
        |problem| problem.code == CORE_UNAPPROVED && problem.summary.contains(APPROVAL)
    ));
    assert!(unasked_by_its_manifest(&asking("elsewhere")).is_ok());
    assert!(unasked_by_its_manifest(&a_renderer()).is_ok());
}

#[test]
fn a_key_stops_only_with_the_last_grant_that_lets_its_service_through() {
    let dir = lemonfiber_fixtures::scratch::Scratch::new("reaching-keys");
    let env = dir.join(".env");
    let mut ctx = crate::test_support::a_context().holding(dir).build();
    ctx.settings.env_file = Some(env.clone());
    assert!(crate::notify::events::minted(&ctx, RENDERER_ADAPTER).is_ok());
    let kept = || {
        crate::settings::kept::read::<crate::notify::events::Keyed>(
            &env.with_file_name(crate::config::paths::NOTIFY_EVENTS),
        )
        .map(|kept| kept.keys.len())
        .unwrap_or_default()
    };
    let grant = [letting(RENDERER_ADAPTER, Some(1))];

    assert!(keys_ended(&ctx, &grant, &[letting(RENDERER_ADAPTER, Some(2))]).is_ok());
    assert_eq!(kept(), 1);
    assert!(keys_ended(&ctx, &[crate::test_support::a_grant()], &[]).is_ok());
    assert_eq!(kept(), 1);
    assert!(keys_ended(&ctx, &grant, &[]).is_ok());
    assert_eq!(kept(), 0);
}

/// **What an act let through is connected before the act ends**, saying why its fence stays
/// closed where the core has listened nowhere, and nothing is where nothing was let through or
/// none of it runs.
#[tokio::test]
async fn what_an_act_let_through_is_connected_and_a_fence_kept_closed_says_why() {
    let (ctx, _) = machine();
    let would = a_renderer_let_through();

    let reached = let_in(&ctx, &would, &[]).await;
    assert!(
        reached.as_ref().is_some_and(|core| core.closed.is_some()),
        "{reached:?}"
    );
    assert_eq!(let_in(&ctx, &a_renderer(), &[]).await, None);
    assert_eq!(let_in(&ctx, &would, &["library".to_owned()]).await, None);
}

/// Where what runs cannot be read, no fence is created again and why is said.
#[tokio::test]
async fn a_fence_is_not_created_again_where_what_runs_cannot_be_read() {
    let engine = lemonfiber_fixtures::support::Reporting::absent();
    let ctx = crate::test_support::a_context()
        .engine(std::sync::Arc::new(engine))
        .build();

    assert!(created_again(&ctx, &[RENDERER.to_owned()]).await.is_some());
}

/// A service that stopped is left as it is, and nothing is asked of the engine for it.
#[tokio::test]
async fn a_service_that_stopped_is_not_created_again() {
    use crate::ports::docker::{Health, Lifecycle};
    let engine = lemonfiber_fixtures::support::Reporting::holding(
        &[RENDERER],
        Lifecycle::Exited,
        Health::None,
    );
    let ctx = crate::test_support::a_context()
        .engine(std::sync::Arc::new(engine))
        .build();

    assert_eq!(created_again(&ctx, &[RENDERER.to_owned()]).await, None);
}

#[test]
fn a_key_that_cannot_be_taken_away_with_its_grant_is_a_refusal() {
    let dir = lemonfiber_fixtures::scratch::Scratch::new("reaching-key-kept");
    let env = dir.join(".env");
    let mut ctx = crate::test_support::a_context().holding(dir).build();
    ctx.settings.env_file = Some(env);
    let keys = crate::app::targets::beside_env(&ctx, crate::config::paths::NOTIFY_EVENTS);
    assert!(std::fs::write(keys.unwrap_or_default(), "{").is_ok());

    assert!(keys_ended(&ctx, &[letting(RENDERER, Some(1))], &[]).is_err());
}
