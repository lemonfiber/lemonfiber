//! Claiming every part that belongs to whoever claims it first, over `owner.claim`.

use super::*;
use crate::baseline::Baseline;
use crate::instant::Instant;
use crate::test_support::{contracted, first_party};

/// An upstream nothing is asked to start again.
struct NeverRestarted;

#[async_trait::async_trait]
impl super::super::owning::Restarts for NeverRestarted {
    async fn restarted(&self) -> Result<(), crate::ports::service::Failure> {
        Err(crate::ports::service::Failure::Refused {
            service: SERVICE.to_owned(),
            detail: "nothing starts it again here".to_owned(),
        })
    }
}

/// The plugin whose adapter speaks `owner.claim`.
const PLUGIN: &str = "claimer";

/// The service it claims through.
const SERVICE: &str = "claimed-part";

/// The secret its adapter's `upstream.json` holds the password in.
const PASSWORD: &str = "password";

/// Where the adapter answers `claim`.
const CLAIM: &str = "/lemonfiber/owner.claim/v1/claim";

/// Where the adapter answers `owner`.
const OWNER: &str = "/lemonfiber/owner.claim/v1/owner";

/// The adapter answering who holds its part as `owner`.
fn holding(owner: &str) -> Answer {
    Answer::reply(200, format!("\"{owner}\""))
}

/// The plugin, whose adapter writes `password` from its secret of that name.
fn claimer() -> crate::plugin::Installed {
    let mut installed = contracted(PLUGIN, SERVICE, "owner.claim");
    for placed in &mut installed.services {
        placed.provides.clear();
        placed
            .upstream
            .insert(PASSWORD.to_owned(), PASSWORD.to_owned());
    }
    installed
}

/// The stack beside [`claimer`], trusting `trusted` as first-party.
fn beside(
    project: &std::path::Path,
    trusted: &[crate::plugin::first_party::FirstParty],
) -> crate::wiring::Fillers {
    fillers_trusting(Vec::new(), &[claimer()], project, trusted)
}

/// Every request the adapter was asked at `path`.
fn asked_at(http: &Fake, path: &str) -> usize {
    http.requests()
        .iter()
        .filter(|one| one.url.ends_with(path))
        .count()
}

/// A baseline recording the part as claimed.
fn recorded() -> Baseline {
    let mut baseline = Baseline::new();
    baseline.record(
        SERVICE,
        super::super::owning::FIELD,
        "ours",
        Instant::from_seconds(1_792_886_400),
    );
    baseline
}

#[tokio::test]
async fn a_part_nobody_holds_is_claimed_and_recorded() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("owning-claimed");
    let http = Fake::by_path(vec![(CLAIM, holding("ours"))]);
    let ctx = contracted_ctx(&project, SERVICE, true, http.clone());
    let mut baseline = Baseline::new();

    let wirings = super::super::owning::owned(
        &ctx,
        &beside(&project, &first_party(PLUGIN)),
        &[claimer()],
        &mut baseline,
    )
    .await
    .0;

    assert_eq!(wirings.len(), 1, "{wirings:?}");
    assert_eq!(
        wirings.first().map(|one| &one.state),
        Some(&crate::seed::State::Wired)
    );
    assert_eq!(asked_at(&http, CLAIM), 1);
    assert_eq!(
        baseline.expected(SERVICE, super::super::owning::FIELD),
        Some("ours")
    );
}

#[tokio::test(start_paused = true)]
async fn a_part_taking_up_the_claim_is_waited_out() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("owning-settling");
    let http = Fake::by_path_in_turn(vec![
        (CLAIM, vec![holding("settling")]),
        (OWNER, vec![holding("settling"), holding("ours")]),
    ]);
    let ctx = contracted_ctx(&project, SERVICE, true, http.clone());

    let wirings = super::super::owning::owned(
        &ctx,
        &beside(&project, &first_party(PLUGIN)),
        &[claimer()],
        &mut Baseline::new(),
    )
    .await
    .0;

    assert_eq!(
        wirings.first().map(|one| &one.state),
        Some(&crate::seed::State::Wired),
        "{wirings:?}"
    );
    assert_eq!(asked_at(&http, OWNER), 2);
}

/// A claim whose answer is lost while the part starts again to take it up is asked after:
/// who holds the part once it answers again is what the claim came to.
#[tokio::test(start_paused = true)]
async fn a_claim_left_unanswered_is_asked_after_once_the_part_answers() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("owning-unanswered");
    let http = Fake::by_path_in_turn(vec![
        (CLAIM, vec![Answer::Silent]),
        (OWNER, vec![Answer::Silent, holding("ours")]),
    ]);
    let ctx = contracted_ctx(&project, SERVICE, true, http.clone());

    let wirings = super::super::owning::owned(
        &ctx,
        &beside(&project, &first_party(PLUGIN)),
        &[claimer()],
        &mut Baseline::new(),
    )
    .await
    .0;

    assert_eq!(
        wirings.first().map(|one| &one.state),
        Some(&crate::seed::State::Wired),
        "{wirings:?}"
    );
}

/// A part starting again to take up the claim does not answer for a moment, and that
/// moment is waited out with the rest of its settling.
#[tokio::test(start_paused = true)]
async fn a_part_silent_while_it_starts_again_is_waited_out() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("owning-restarting");
    let http = Fake::by_path_in_turn(vec![
        (CLAIM, vec![holding("settling")]),
        (
            OWNER,
            vec![holding("settling"), Answer::Silent, holding("ours")],
        ),
    ]);
    let ctx = contracted_ctx(&project, SERVICE, true, http.clone());

    let wirings = super::super::owning::owned(
        &ctx,
        &beside(&project, &first_party(PLUGIN)),
        &[claimer()],
        &mut Baseline::new(),
    )
    .await
    .0;

    assert_eq!(
        wirings.first().map(|one| &one.state),
        Some(&crate::seed::State::Wired),
        "{wirings:?}"
    );
    assert_eq!(asked_at(&http, OWNER), 3);
}

#[tokio::test]
async fn a_part_claimed_before_and_open_again_is_drift_and_never_claimed_on_a_seed() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("owning-drifted");
    let http = Fake::by_path(vec![(OWNER, holding("open")), (CLAIM, holding("ours"))]);
    let ctx = contracted_ctx(&project, SERVICE, true, http.clone());
    let mut baseline = recorded();

    let wirings = super::super::owning::owned(
        &ctx,
        &beside(&project, &first_party(PLUGIN)),
        &[claimer()],
        &mut baseline,
    )
    .await
    .0;

    assert_eq!(
        wirings.first().map(|one| &one.state),
        Some(&crate::seed::State::Drifted),
        "{wirings:?}"
    );
    assert!(
        wirings.first().is_some_and(|one| matches!(&one.severity, crate::seed::Severity::Warning { remediation, .. } if remediation.contains("lemonfiber reset"))),
        "{wirings:?}"
    );
    assert_eq!(asked_at(&http, CLAIM), 0);
}

#[tokio::test]
async fn a_part_somebody_else_holds_is_refused_naming_the_secret_lemonfiber_holds() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("owning-theirs");
    let http = Fake::by_path(vec![(CLAIM, holding("theirs"))]);
    let ctx = contracted_ctx(&project, SERVICE, true, http.clone());
    let mut baseline = Baseline::new();

    let wirings = super::super::owning::owned(
        &ctx,
        &beside(&project, &first_party(PLUGIN)),
        &[claimer()],
        &mut baseline,
    )
    .await
    .0;

    let secret = crate::settings::named(PLUGIN, PASSWORD);
    assert!(
        wirings.first().is_some_and(|one| matches!(&one.state, crate::seed::State::Refused { reason } if reason.contains(&secret))),
        "{wirings:?}"
    );
    assert_eq!(
        baseline.expected(SERVICE, super::super::owning::FIELD),
        None
    );
}

#[tokio::test]
async fn a_rehearsal_says_it_would_claim_and_claims_nothing() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("owning-rehearsed");
    let http = Fake::by_path(vec![(OWNER, holding("open")), (CLAIM, holding("ours"))]);
    let mut ctx = contracted_ctx(&project, SERVICE, true, http.clone());
    ctx.dry_run = true;

    let wirings = super::super::owning::owned(
        &ctx,
        &beside(&project, &first_party(PLUGIN)),
        &[claimer()],
        &mut Baseline::new(),
    )
    .await
    .0;

    assert!(
        wirings
            .first()
            .is_some_and(|one| matches!(one.state, crate::seed::State::WouldWire { .. })),
        "{wirings:?}"
    );
    assert_eq!(asked_at(&http, CLAIM), 0);
}

#[tokio::test]
async fn a_part_that_cannot_be_asked_over_its_contract_is_said_as_unknown() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("owning-unkeyed");
    let http = Fake::always(holding("ours"));
    let ctx = contracted_ctx(&project, SERVICE, false, http.clone());

    let wirings = super::super::owning::owned(
        &ctx,
        &beside(&project, &first_party(PLUGIN)),
        &[claimer()],
        &mut Baseline::new(),
    )
    .await
    .0;

    assert!(
        wirings.first().is_some_and(|one| matches!(&one.state, crate::seed::State::Failed { detail } if detail.contains("owner.claim@1"))),
        "{wirings:?}"
    );
    assert!(http.requests().is_empty(), "{:?}", http.requests());
}

#[tokio::test]
async fn a_reset_claims_back_a_part_lemonfiber_claimed_once_confirmed() {
    for confirm in [false, true] {
        let project =
            lemonfiber_fixtures::scratch::Scratch::new(&format!("owning-reset-{confirm}"));
        let http = Fake::by_path(vec![(OWNER, holding("open")), (CLAIM, holding("ours"))]);
        let ctx = contracted_ctx(&project, SERVICE, true, http.clone());

        let wirings = super::super::owning::put_back(
            &ctx,
            (&beside(&project, &first_party(PLUGIN)), &[claimer()]),
            (
                &recorded(),
                &mut crate::baseline::Baseline::new(),
                ctx.stamp(),
            ),
            confirm,
        )
        .await
        .0;

        let expected = if confirm {
            wirings
                .first()
                .is_some_and(|one| matches!(one.state, crate::seed::State::Wired))
        } else {
            wirings
                .first()
                .is_some_and(|one| matches!(one.state, crate::seed::State::WouldWire { .. }))
        };
        assert!(expected, "{confirm}: {wirings:?}");
        assert_eq!(asked_at(&http, CLAIM), usize::from(confirm));
    }
}

#[tokio::test]
async fn a_reset_owes_a_part_lemonfiber_never_claimed_nothing() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("owning-reset-unrecorded");
    let http = Fake::by_path(vec![(OWNER, holding("open")), (CLAIM, holding("ours"))]);
    let ctx = contracted_ctx(&project, SERVICE, true, http.clone());

    let wirings = super::super::owning::put_back(
        &ctx,
        (&beside(&project, &first_party(PLUGIN)), &[claimer()]),
        (
            &Baseline::new(),
            &mut crate::baseline::Baseline::new(),
            ctx.stamp(),
        ),
        true,
    )
    .await
    .0;

    assert!(wirings.is_empty(), "{wirings:?}");
    assert!(http.requests().is_empty(), "{:?}", http.requests());
}

#[tokio::test]
async fn a_part_claimed_before_is_asked_who_holds_it_and_never_claimed_again() {
    for (owner, held) in [("ours", true), ("theirs", false)] {
        let project = lemonfiber_fixtures::scratch::Scratch::new(&format!("owning-asked-{owner}"));
        let http = Fake::by_path(vec![(OWNER, holding(owner)), (CLAIM, holding("ours"))]);
        let ctx = contracted_ctx(&project, SERVICE, true, http.clone());

        let wirings = super::super::owning::owned(
            &ctx,
            &beside(&project, &first_party(PLUGIN)),
            &[claimer()],
            &mut recorded(),
        )
        .await
        .0;

        let state = wirings.first().map(|one| &one.state);
        if held {
            assert_eq!(
                state,
                Some(&crate::seed::State::AlreadyWired),
                "{wirings:?}"
            );
        } else {
            assert!(
                matches!(state, Some(crate::seed::State::Refused { .. })),
                "{owner}: {wirings:?}"
            );
        }
        assert_eq!(asked_at(&http, CLAIM), 0, "{owner}");
    }
}

#[tokio::test]
async fn a_claim_that_leaves_the_part_open_or_goes_unanswered_records_nothing() {
    for (name, answer) in [
        ("open", holding("open")),
        ("unanswered", Answer::reply(500, "")),
    ] {
        let project = lemonfiber_fixtures::scratch::Scratch::new(&format!("owning-claim-{name}"));
        let http = Fake::by_path(vec![(CLAIM, answer)]);
        let ctx = contracted_ctx(&project, SERVICE, true, http.clone());
        let mut baseline = Baseline::new();

        let wirings = super::super::owning::owned(
            &ctx,
            &beside(&project, &first_party(PLUGIN)),
            &[claimer()],
            &mut baseline,
        )
        .await
        .0;

        let state = wirings.first().map(|one| &one.state);
        assert!(
            matches!(
                state,
                Some(crate::seed::State::Failed { .. } | crate::seed::State::Skipped { .. })
            ),
            "{name}: {wirings:?}"
        );
        if name == "open" {
            assert!(
                matches!(state, Some(crate::seed::State::Failed { detail }) if detail.contains("neither lemonfiber nor somebody else holds")),
                "{wirings:?}"
            );
        }
        assert_eq!(
            baseline.expected(SERVICE, super::super::owning::FIELD),
            None,
            "{name}"
        );
    }
}

#[tokio::test(start_paused = true)]
async fn a_part_still_taking_up_the_claim_once_patience_runs_out_is_a_failure() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("owning-settling-forever");
    let http = Fake::by_path(vec![
        (CLAIM, holding("settling")),
        (OWNER, holding("settling")),
    ]);
    let ctx = contracted_ctx(&project, SERVICE, true, http.clone());

    let wirings = super::super::owning::owned(
        &ctx,
        &beside(&project, &first_party(PLUGIN)),
        &[claimer()],
        &mut Baseline::new(),
    )
    .await
    .0;

    assert!(
        wirings.first().is_some_and(|one| matches!(&one.state, crate::seed::State::Failed { detail } if detail.contains("still taking up its claim"))),
        "{wirings:?}"
    );
}

#[tokio::test]
async fn a_reset_leaves_a_part_lemonfiber_holds_and_refuses_one_somebody_else_holds() {
    for (owner, owed) in [("ours", false), ("theirs", true)] {
        let project =
            lemonfiber_fixtures::scratch::Scratch::new(&format!("owning-reset-held-{owner}"));
        let http = Fake::by_path(vec![(OWNER, holding(owner)), (CLAIM, holding("ours"))]);
        let ctx = contracted_ctx(&project, SERVICE, true, http.clone());

        let wirings = super::super::owning::put_back(
            &ctx,
            (&beside(&project, &first_party(PLUGIN)), &[claimer()]),
            (
                &recorded(),
                &mut crate::baseline::Baseline::new(),
                ctx.stamp(),
            ),
            true,
        )
        .await
        .0;

        if owed {
            assert!(
                wirings
                    .first()
                    .is_some_and(|one| matches!(one.state, crate::seed::State::Refused { .. })),
                "{owner}: {wirings:?}"
            );
        } else {
            assert!(wirings.is_empty(), "{owner}: {wirings:?}");
        }
        assert_eq!(asked_at(&http, CLAIM), 0, "{owner}");
    }
}

#[test]
fn a_refusal_names_every_setting_lemonfiber_holds_for_the_part() {
    for (settings, named) in [
        (Vec::new(), "the secret its plugin minted"),
        (vec!["a".to_owned()], "the secret a,"),
        (vec!["a".to_owned(), "b".to_owned()], "the secrets a, b,"),
    ] {
        assert!(
            super::super::owning::refusal("Part", &settings).contains(named),
            "the refusal does not name {named}"
        );
    }
}

/// The shipped stack with its Usenet indexer aggregator, book curator and listening server
/// moved into their plugins, and a context asking each adapter in front of them over
/// `http`.
fn three_moved(http: Arc<Fake>) -> (Ctx, crate::wiring::Fillers) {
    use crate::test_support::{aggregator, books, listening, media};
    let installed: Vec<crate::plugin::Installed> = [
        aggregator::MOVED.installed(),
        books::moved(),
        listening::MOVED.installed(),
    ]
    .into_iter()
    .flatten()
    .collect();
    let fillers = crate::test_support::stack()
        .manifest()
        .map(|manifest| {
            crate::wiring::Fillers::of(
                &manifest,
                &installed,
                &crate::wiring::Chosen::default(),
                Some(stack_root()),
            )
        })
        .unwrap_or_default();
    let mut ctx = seed_ctx(true, None, None).with_http(http);
    ctx.seams.engine = Arc::new(
        aggregator::MOVED
            .running()
            .alongside(books::running())
            .alongside(listening::MOVED.running()),
    );
    ctx.seams.confined = media::holding_keys(
        Arc::clone(&ctx.seams.confined),
        &[aggregator::ADAPTER, books::ADAPTER, listening::ADAPTER],
    );
    (ctx, fillers)
}

/// Each part moved into its plugin whose adapter speaks `owner.claim` is claimed through
/// that adapter, and named and recorded as the part itself rather than as its adapter.
#[tokio::test]
async fn every_moved_part_is_claimed_through_its_adapter_and_recorded_as_itself() {
    let http = Fake::by_path(vec![crate::test_support::aggregator::held_by(
        "claim",
        crate::ports::service::Owner::Ours,
    )]);
    let (ctx, fillers) = three_moved(http.clone());
    let mut baseline = Baseline::new();

    let wirings = super::super::owning::owned(&ctx, &fillers, &[claimer()], &mut baseline)
        .await
        .0;

    assert_eq!(
        wirings
            .iter()
            .map(|one| (one.connection.as_str(), &one.state))
            .collect::<Vec<_>>(),
        vec![
            ("NZBHydra2 claimed", &crate::seed::State::Wired),
            ("Bindery claimed", &crate::seed::State::Wired),
            ("Audiobookshelf claimed", &crate::seed::State::Wired),
        ]
    );
    assert_eq!(asked_at(&http, CLAIM), 3);
    for part in ["nzbhydra2", "bindery", "audiobookshelf"] {
        assert_eq!(
            baseline.expected(part, super::super::owning::FIELD),
            Some("ours"),
            "{part}"
        );
    }
}

/// A moved part somebody else holds is refused naming every secret its plugin minted for
/// the adapter to claim it with.
#[tokio::test]
async fn a_moved_part_somebody_else_holds_is_refused_naming_its_minted_account() {
    let http = Fake::by_path(vec![crate::test_support::aggregator::held_by(
        "claim",
        crate::ports::service::Owner::Theirs,
    )]);
    let (ctx, fillers) = three_moved(http);

    let wirings = super::super::owning::owned(&ctx, &fillers, &[claimer()], &mut Baseline::new())
        .await
        .0;

    let aggregator = wirings
        .iter()
        .find(|one| one.connection == "NZBHydra2 claimed");
    assert!(
        aggregator.is_some_and(
            |one| matches!(&one.state, crate::seed::State::Refused { reason }
            if reason.contains("nzbhydra2:admin-username")
                && reason.contains("nzbhydra2:admin-password"))
        ),
        "{wirings:?}"
    );
}

mod closing;
mod coded;

mod restarting;

/// The media server the stack's every installed part is served by, chosen over the rest.
pub(super) const SERVING: &str = "navidrome-adapter";

/// Every part the bundle installs, with `media.serve` chosen to be [`SERVING`], and each
/// part speaking `capability` at `major` that the choice takes out of its form, with the
/// part each fronts recorded as lemonfiber's.
pub(super) fn served_by_one(
    capability: &str,
    major: u32,
) -> (
    Vec<crate::plugin::Installed>,
    crate::wiring::Fillers,
    Vec<crate::wiring::Filler>,
    Baseline,
) {
    let installed = crate::test_support::adapted::installed_parts();
    let choice = format!(
        "{}={SERVING}",
        lemonfiber_contract::capabilities::media::serve::CAPABILITY
    );
    let fillers = crate::test_support::stack()
        .manifest()
        .map(|manifest| {
            crate::wiring::Fillers::of(
                &manifest,
                &installed,
                &crate::wiring::Chosen::read(Some(&choice)),
                Some(stack_root()),
            )
        })
        .unwrap_or_default();
    let passed: Vec<crate::wiring::Filler> = fillers
        .services()
        .filter(|one| fillers.passed_over(one) && one.contracted(capability, major))
        .cloned()
        .collect();
    let mut baseline = Baseline::new();
    for one in &passed {
        baseline.record(
            &fillers.fronted_by(one).unwrap_or(one).id,
            super::super::owning::FIELD,
            "ours",
            Instant::from_seconds(1_792_886_400),
        );
    }
    (installed, fillers, passed, baseline)
}

/// No wiring of `wirings` names any of `parts`, each as the part its adapter fronts.
pub(super) fn naming_none_of(
    wirings: &[crate::seed::Wiring],
    fillers: &crate::wiring::Fillers,
    parts: &[crate::wiring::Filler],
) -> bool {
    parts.iter().all(|one| {
        let name = &fillers.fronted_by(one).unwrap_or(one).name;
        wirings
            .iter()
            .all(|wiring| !wiring.connection.starts_with(name.as_str()))
    })
}

/// A part the operator's choice of another media server took out of its form is stopped
/// with it, so it is neither claimed nor said to be unknown.
#[tokio::test]
async fn a_part_a_choice_took_out_of_its_form_is_not_claimed() {
    use lemonfiber_contract::capabilities::owner::claim;
    let (installed, fillers, passed, mut baseline) = served_by_one(claim::CAPABILITY, claim::MAJOR);
    let ctx = seed_ctx(true, None, None).with_http(Fake::always(holding("ours")));

    let wirings = super::super::owning::owned(&ctx, &fillers, &installed, &mut baseline)
        .await
        .0;

    assert!(
        passed
            .iter()
            .any(|one| one.id == crate::test_support::listening::ADAPTER),
        "{passed:?}"
    );
    assert!(naming_none_of(&wirings, &fillers, &passed), "{wirings:?}");
}

/// Where the adapter answers `opt_out`.
const OPT_OUT: &str = "/lemonfiber/owner.claim/v1/opt_out";

/// [`claimer`], speaking `owner.claim` at `minor`.
fn claimer_at(minor: u32) -> crate::plugin::Installed {
    let mut installed = claimer();
    for placed in &mut installed.services {
        placed.speaks = vec![format!("owner.claim@1.{minor}")];
    }
    installed
}

/// The wirings a seed comes to claiming the part nobody holds, its adapter speaking at
/// `minor` and answering `opt_out` with `unheld`, and every request it was asked at
/// `opt_out`.
async fn claimed_at(minor: u32, unheld: Answer) -> (Vec<crate::seed::Wiring>, usize) {
    acted_at(minor, unheld, false).await
}

/// As [`claimed_at`], or, where `reset`, the wirings a confirmed reset comes to claiming
/// back the part lemonfiber claimed before and nobody holds now.
async fn acted_at(minor: u32, unheld: Answer, reset: bool) -> (Vec<crate::seed::Wiring>, usize) {
    let project = lemonfiber_fixtures::scratch::Scratch::new("owning-opted");
    let http = Fake::by_path(vec![
        (OWNER, holding("open")),
        (CLAIM, holding("ours")),
        (OPT_OUT, unheld),
    ]);
    let ctx = contracted_ctx(&project, SERVICE, true, http.clone());
    let installed = claimer_at(minor);
    let fillers = fillers_trusting(
        Vec::new(),
        std::slice::from_ref(&installed),
        &project,
        &first_party(PLUGIN),
    );
    let installed = std::slice::from_ref(&installed);
    let wirings = if reset {
        super::super::owning::put_back(
            &ctx,
            (&fillers, installed),
            (
                &recorded(),
                &mut crate::baseline::Baseline::new(),
                ctx.stamp(),
            ),
            true,
        )
        .await
        .0
    } else {
        super::super::owning::owned(&ctx, &fillers, installed, &mut Baseline::new())
            .await
            .0
    };
    (wirings, asked_at(&http, OPT_OUT))
}

#[tokio::test]
async fn a_part_just_claimed_is_asked_to_opt_out_and_each_miss_is_warned_of_but_claimed() {
    let (wirings, asked) = claimed_at(
        2,
        Answer::reply(
            200,
            r#"[{"opt_out":"optOutPlayback","status":401,"answer":"Please sign in."}]"#,
        ),
    )
    .await;
    assert_eq!(asked, 1);
    let wiring = wirings.first();
    assert_eq!(
        wiring.map(|one| &one.state),
        Some(&crate::seed::State::Wired)
    );
    assert!(
        matches!(wiring.map(|one| &one.severity), Some(crate::seed::Severity::Warning { breakage, .. })
            if breakage.contains("optOutPlayback")
                && breakage.contains("it answered with status 401: Please sign in.")),
        "{wirings:?}"
    );
}

#[tokio::test]
async fn a_part_holding_every_opt_out_keeping_none_or_declaring_no_opt_out_is_settled() {
    let unsupported = Answer::served(
        500,
        crate::ports::http::PROBLEM,
        r#"{"type":"unsupported","detail":"it is held with no outside account"}"#,
    );
    for (minor, answer, times) in [
        (2, Answer::reply(200, "[]"), 1),
        (2, unsupported, 1),
        (1, Answer::reply(200, "[]"), 0),
    ] {
        let said = format!("{minor} {answer:?}");
        let (wirings, asked) = claimed_at(minor, answer).await;
        assert_eq!(asked, times, "{said}");
        assert_eq!(
            wirings.first().map(|one| (&one.state, &one.severity)),
            Some((
                &crate::seed::State::Wired,
                &crate::seed::Severity::Informational
            )),
            "{said}"
        );
    }
}

#[tokio::test]
async fn a_part_just_claimed_that_cannot_be_asked_to_opt_out_is_warned_of_but_claimed() {
    let (wirings, _) = claimed_at(2, Answer::reply(503, "{}")).await;
    assert_eq!(
        wirings.first().map(|one| &one.state),
        Some(&crate::seed::State::Wired)
    );
    assert!(
        matches!(wirings.first().map(|one| &one.severity), Some(crate::seed::Severity::Warning { breakage, .. })
            if breakage.contains("could not be asked to opt its account out")),
        "{wirings:?}"
    );
}

#[tokio::test]
async fn a_part_a_reset_claimed_back_is_asked_to_opt_out_again() {
    let (wirings, asked) = acted_at(
        2,
        Answer::reply(
            200,
            r#"[{"opt_out":"optOutLibraryStats","status":null,"answer":"timed out"}]"#,
        ),
        true,
    )
    .await;
    assert_eq!(asked, 1);
    assert!(
        matches!(wirings.first().map(|one| (&one.state, &one.severity)), Some((
            crate::seed::State::Wired,
            crate::seed::Severity::Warning { breakage, .. },
        )) if breakage.contains("it answered with no status: timed out")),
        "{wirings:?}"
    );
}
