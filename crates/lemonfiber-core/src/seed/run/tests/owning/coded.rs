//! Claiming a part against an account outside the house, with the code that account shows.

use std::path::{Path, PathBuf};

use lemonfiber_fixtures::owning::Part;

use super::*;
use crate::ports::asking::Asking;
use crate::test_support::Typing;

/// The code the part is claimed with.
const CODE: &str = "claim-code";

/// The seconds it holds once entered.
const LAPSES_S: u32 = 240;

/// When the first run in each test runs, in seconds into the day.
const FIRST: u64 = 1_000;

/// What the operator types.
const TYPED: &str = "4321";

/// The claimer, its adapter handed [`CODE`] alone, declared as a code that lapses.
fn coded() -> crate::plugin::Installed {
    let mut installed = contracted(PLUGIN, SERVICE, "owner.claim");
    for placed in &mut installed.services {
        placed.provides.clear();
        placed
            .upstream
            .insert("claim_code".to_owned(), CODE.to_owned());
    }
    installed.declared.secrets = vec![crate::plugin::Secret {
        id: CODE.to_owned(),
        of: SERVICE.to_owned(),
        why: "The code the account shows".to_owned(),
        minted: false,
        serves: None,
        was: None,
        needs: lemonfiber_manifest::container::choices::Needs::new(),
        needed_to_start: false,
        lapses_s: Some(LAPSES_S),
        captured: false,
        tried: None,
    }];
    installed
}

/// The stack beside [`coded`].
fn coded_beside(project: &Path) -> crate::wiring::Fillers {
    fillers_trusting(Vec::new(), &[coded()], project, &first_party(PLUGIN))
}

/// A context reaching the claimer over `http` at `seconds` into the day, its stack in
/// `project`, asking through `asking`.
fn coded_ctx(project: &Path, http: Arc<Fake>, seconds: u64, asking: Arc<dyn Asking>) -> Ctx {
    let mut ctx = contracted_ctx(project, SERVICE, true, http).with_asking(asking);
    ctx.seams.clock = lemonfiber_fixtures::ports::Stopped::into_today(seconds);
    ctx
}

/// The setting the code is kept under.
fn setting() -> String {
    crate::settings::named(PLUGIN, CODE)
}

/// What the secret store holds for the code.
fn kept(ctx: &Ctx) -> Option<String> {
    crate::settings::secrets_at(ctx)
        .and_then(|at| crate::settings::Secrets::at(&at).ok())
        .and_then(|secrets| secrets.value(&setting()).map(str::to_owned))
}

/// Where the adapter reads its upstream's credentials.
fn upstream_json(ctx: &Ctx) -> PathBuf {
    crate::plugin::configuration(
        &crate::app::project::directory(ctx).unwrap_or_default(),
        SERVICE,
    )
    .join(lemonfiber_contract::adapter::UPSTREAM_FILE)
}

/// What the adapter's `upstream.json` says.
fn handed(ctx: &Ctx) -> String {
    std::fs::read_to_string(upstream_json(ctx)).unwrap_or_default()
}

/// The code held as entered `seconds` into the day.
fn entered(ctx: &Ctx, seconds: u64) {
    let at = lemonfiber_fixtures::ports::Stopped::into_today(seconds);
    let at = crate::ports::time::Clock::now(at.as_ref())
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or_default();
    let _ = crate::settings::lapsing(
        &crate::settings::secrets_at(ctx).unwrap_or_default(),
        &setting(),
        TYPED,
        at,
    );
}

/// How the part stands after one seed.
async fn seeded(ctx: &Ctx, project: &Path) -> Vec<crate::seed::Wiring> {
    super::super::super::owning::owned(
        ctx,
        &coded_beside(project),
        &[coded()],
        &mut Baseline::new(),
    )
    .await
    .0
}

#[tokio::test]
async fn an_open_part_is_claimed_with_the_code_the_operator_enters_and_the_code_is_then_dropped() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("owning-coded-claimed");
    let http = Fake::by_path(vec![(OWNER, holding("open")), (CLAIM, holding("ours"))]);
    let typing = Typing::answering(TYPED);
    let ctx = coded_ctx(&project, http.clone(), FIRST, typing.clone());

    let wirings = seeded(&ctx, &project).await;

    assert_eq!(
        wirings.first().map(|one| &one.state),
        Some(&crate::seed::State::Wired),
        "{wirings:?}"
    );
    let asked = typing.asked();
    assert!(
        matches!(asked.as_slice(), [(question, true)] if question.contains(&setting())),
        "{asked:?}"
    );
    assert_eq!(asked_at(&http, CLAIM), 1);
    assert_eq!(kept(&ctx), None);
    assert_eq!(handed(&ctx), "{}");
}

#[tokio::test]
async fn a_claim_left_unanswered_keeps_the_code_until_it_lapses_and_is_then_dropped() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("owning-coded-lapsed");
    let http = Fake::by_path(vec![
        (OWNER, holding("open")),
        (CLAIM, Answer::reply(500, "")),
    ]);
    let ctx = coded_ctx(&project, http.clone(), FIRST, Typing::answering(TYPED));

    seeded(&ctx, &project).await;

    assert_eq!(kept(&ctx).as_deref(), Some(TYPED));
    assert!(handed(&ctx).contains(TYPED), "{}", handed(&ctx));

    let mut later = ctx
        .clone()
        .with_asking(Arc::new(crate::ports::asking::Nobody));
    later.seams.clock =
        lemonfiber_fixtures::ports::Stopped::into_today(FIRST + u64::from(LAPSES_S));
    seeded(&later, &project).await;

    assert_eq!(kept(&later), None);
    assert_eq!(handed(&later), "{}");
}

#[tokio::test]
async fn a_claim_taken_on_restart_that_leaves_the_part_open_drops_the_code_and_says_so() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("owning-coded-restarted-open");
    let http = Fake::by_path(vec![
        (OWNER, holding("open")),
        (CLAIM, holding("on-restart")),
    ]);
    let ctx = coded_ctx(&project, http.clone(), FIRST, Typing::answering(TYPED));

    let wirings = seeded(&ctx, &project).await;

    assert_eq!(asked_at(&http, CLAIM), 1);
    assert!(
        wirings
            .first()
            .is_some_and(|one| !matches!(one.state, crate::seed::State::Wired)),
        "{wirings:?}"
    );
    assert_eq!(kept(&ctx), None);
    assert_eq!(handed(&ctx), "{}");
}

#[tokio::test]
async fn a_code_entered_longer_ago_than_it_holds_is_asked_for_afresh() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("owning-coded-afresh");
    let http = Fake::by_path(vec![(OWNER, holding("open")), (CLAIM, holding("ours"))]);
    let typing = Typing::answering(TYPED);
    let ctx = coded_ctx(
        &project,
        http.clone(),
        FIRST + u64::from(LAPSES_S),
        typing.clone(),
    );
    entered(&ctx, FIRST);

    let wirings = seeded(&ctx, &project).await;

    assert_eq!(
        wirings.first().map(|one| &one.state),
        Some(&crate::seed::State::Wired),
        "{wirings:?}"
    );
    assert_eq!(typing.asked().len(), 1);
    assert_eq!(kept(&ctx), None);
}

#[tokio::test]
async fn an_open_part_nobody_enters_a_code_for_is_said_naming_the_code_and_stopped_again() {
    for (name, asking) in [
        (
            "nobody",
            Arc::new(crate::ports::asking::Nobody) as Arc<dyn Asking>,
        ),
        ("nothing", Typing::answering("") as Arc<dyn Asking>),
    ] {
        let project = lemonfiber_fixtures::scratch::Scratch::new(&format!("owning-coded-{name}"));
        let http = Fake::by_path(vec![(OWNER, holding("open")), (CLAIM, holding("ours"))]);
        let ctx = coded_ctx(&project, http.clone(), FIRST, asking);

        let wirings = seeded(&ctx, &project).await;

        assert!(
            wirings.first().is_some_and(|one| matches!(&one.state,
                crate::seed::State::Failed { detail } if detail.contains(&setting())
                    && detail.contains("so lemonfiber stops it again"))
                && matches!(&one.severity, crate::seed::Severity::Warning { .. })),
            "{name}: {wirings:?}"
        );
        assert_eq!(asked_at(&http, CLAIM), 0, "{name}");
        assert_eq!(kept(&ctx), None, "{name}");
    }
}

#[tokio::test]
async fn a_part_already_held_is_asked_for_no_code() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("owning-coded-held");
    let http = Fake::by_path(vec![(OWNER, holding("ours")), (CLAIM, holding("ours"))]);
    let typing = Typing::answering(TYPED);
    let ctx = coded_ctx(&project, http.clone(), FIRST, typing.clone());

    let wirings = seeded(&ctx, &project).await;

    assert_eq!(
        wirings.first().map(|one| &one.state),
        Some(&crate::seed::State::AlreadyWired),
        "{wirings:?}"
    );
    assert_eq!(asked_at(&http, CLAIM), 0);
    assert!(typing.asked().is_empty());
    assert_eq!(asked_at(&http, CLAIM), 0);
}

#[tokio::test]
async fn a_code_entered_within_its_seconds_is_claimed_with_and_never_asked_again() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("owning-coded-fresh");
    let http = Fake::by_path(vec![(OWNER, holding("open")), (CLAIM, holding("ours"))]);
    let typing = Typing::answering("other");
    let ctx = coded_ctx(&project, http.clone(), FIRST + 10, typing.clone());
    entered(&ctx, FIRST);

    let wirings = seeded(&ctx, &project).await;

    assert_eq!(
        wirings.first().map(|one| &one.state),
        Some(&crate::seed::State::Wired),
        "{wirings:?}"
    );
    assert!(typing.asked().is_empty());
    assert_eq!(kept(&ctx), None);
}

#[tokio::test]
async fn a_reset_claims_back_an_open_part_with_the_code_the_operator_enters() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("owning-coded-reset");
    let http = Fake::by_path(vec![(OWNER, holding("open")), (CLAIM, holding("ours"))]);
    let typing = Typing::answering(TYPED);
    let ctx = coded_ctx(&project, http.clone(), FIRST, typing.clone());

    let wirings = super::super::super::owning::put_back(
        &ctx,
        (&coded_beside(&project), &[coded()]),
        (
            &recorded(),
            &mut crate::baseline::Baseline::new(),
            ctx.stamp(),
        ),
        true,
    )
    .await
    .0;

    assert_eq!(
        wirings.first().map(|one| &one.state),
        Some(&crate::seed::State::Wired),
        "{wirings:?}"
    );
    assert_eq!(typing.asked().len(), 1);
    assert_eq!(kept(&ctx), None);
}

/// What breaks a context's keeping or handing over a code.
type Breaking = fn(&mut Ctx);

#[tokio::test]
async fn a_code_that_cannot_be_kept_or_handed_over_fails_the_claim_before_it_is_asked() {
    let unstored: Breaking = |ctx| ctx.settings.env_file = None;
    let stackless: Breaking = |ctx| ctx.stack = crate::test_support::embedded();
    for (name, typed, broken) in [
        ("unstored", TYPED, unstored),
        ("stackless", TYPED, stackless),
        ("spanning", "43\n21", |_: &mut Ctx| {}),
    ] {
        let project = lemonfiber_fixtures::scratch::Scratch::new(&format!("owning-coded-{name}"));
        let http = Fake::by_path(vec![(OWNER, holding("open")), (CLAIM, holding("ours"))]);
        let mut ctx = coded_ctx(&project, http.clone(), FIRST, Typing::answering(typed));
        broken(&mut ctx);

        let wirings = seeded(&ctx, &project).await;

        assert!(
            wirings
                .first()
                .is_some_and(|one| matches!(one.state, crate::seed::State::Failed { .. })),
            "{name}: {wirings:?}"
        );
        assert_eq!(asked_at(&http, CLAIM), 0, "{name}");
    }
}

#[tokio::test]
async fn a_code_whose_upstream_cannot_be_written_again_fails_lapsing_and_dropping_it() {
    for (name, seconds) in [
        ("lapsing", FIRST + u64::from(LAPSES_S)),
        ("dropping", FIRST + 10),
    ] {
        let project = lemonfiber_fixtures::scratch::Scratch::new(&format!("owning-coded-{name}"));
        let http = Fake::by_path(vec![(OWNER, holding("open")), (CLAIM, holding("ours"))]);
        let ctx = coded_ctx(&project, http.clone(), seconds, Typing::answering(TYPED));
        entered(&ctx, FIRST);
        let _ = std::fs::create_dir_all(upstream_json(&ctx));

        let wirings = seeded(&ctx, &project).await;

        assert!(
            wirings
                .first()
                .is_some_and(|one| matches!(one.state, crate::seed::State::Failed { .. })),
            "{name}: {wirings:?}"
        );
        assert_eq!(
            asked_at(&http, CLAIM),
            usize::from(name == "dropping"),
            "{name}"
        );
    }
}

/// A part whose lapsed code cannot be dropped is held as its adapter says: lemonfiber's or
/// somebody else's as it is, the code warned of, and failed where anybody may take it.
#[tokio::test]
async fn a_part_whose_lapsed_code_cannot_be_dropped_is_held_as_its_adapter_says() {
    for (name, owner) in [("ours", "ours"), ("theirs", "theirs"), ("open", "open")] {
        let project =
            lemonfiber_fixtures::scratch::Scratch::new(&format!("owning-coded-unlapsed-{name}"));
        let http = Fake::by_path(vec![(OWNER, holding(owner)), (CLAIM, holding("ours"))]);
        let ctx = coded_ctx(
            &project,
            http.clone(),
            FIRST + u64::from(LAPSES_S),
            Typing::answering(TYPED),
        );
        entered(&ctx, FIRST);
        let _ = std::fs::create_dir_all(upstream_json(&ctx));

        let wirings = seeded(&ctx, &project).await;

        let first = wirings.first();
        let warned =
            first.is_some_and(|one| matches!(one.severity, crate::seed::Severity::Warning { .. }));
        let held = match first.map(|one| &one.state) {
            Some(crate::seed::State::AlreadyWired) => name == "ours" && warned,
            Some(crate::seed::State::Refused { .. }) => name == "theirs" && warned,
            Some(crate::seed::State::Failed { .. }) => name == "open",
            _ => false,
        };
        assert!(held, "{name}: {wirings:?}");
        assert_eq!(asked_at(&http, CLAIM), 0, "{name}");
    }
}

#[cfg(unix)]
#[tokio::test]
async fn a_lapsed_code_the_store_cannot_drop_fails_the_claim_before_it_is_asked() {
    use std::os::unix::fs::PermissionsExt as _;
    for (owner, keyed, stopped) in [("open", true, true), ("open", false, true)] {
        let name = format!("owning-coded-unkept-{owner}-{keyed}");
        let project = lemonfiber_fixtures::scratch::Scratch::new(&name);
        let http = Fake::by_path(vec![(OWNER, holding(owner)), (CLAIM, holding("ours"))]);
        let mut ctx = contracted_ctx(&project, SERVICE, keyed, http.clone())
            .with_asking(Typing::answering(TYPED));
        ctx.seams.clock =
            lemonfiber_fixtures::ports::Stopped::into_today(FIRST + u64::from(LAPSES_S));
        entered(&ctx, FIRST);
        let directory = crate::settings::secrets_at(&ctx)
            .and_then(|at| at.parent().map(Path::to_path_buf))
            .unwrap_or_default();
        let _ = std::fs::set_permissions(&directory, std::fs::Permissions::from_mode(0o500));

        let wirings = seeded(&ctx, &project).await;

        let _ = std::fs::set_permissions(&directory, std::fs::Permissions::from_mode(0o700));
        assert!(
            wirings.first().is_some_and(|one| matches!(&one.state,
                crate::seed::State::Failed { detail }
                    if detail.contains("so lemonfiber stops it again") == stopped)),
            "{name}: {wirings:?}"
        );
        assert_eq!(asked_at(&http, CLAIM), 0, "{name}");
        assert_eq!(kept(&ctx).as_deref(), Some(TYPED), "{name}");
    }
}

#[tokio::test]
async fn a_rehearsal_leaves_a_code_that_lapsed_where_it_is() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("owning-coded-rehearsed");
    let http = Fake::by_path(vec![(OWNER, holding("open")), (CLAIM, holding("ours"))]);
    let typing = Typing::answering(TYPED);
    let mut ctx = coded_ctx(
        &project,
        http.clone(),
        FIRST + u64::from(LAPSES_S),
        typing.clone(),
    );
    ctx.dry_run = true;
    entered(&ctx, FIRST);

    seeded(&ctx, &project).await;

    assert_eq!(kept(&ctx).as_deref(), Some(TYPED));
    assert!(typing.asked().is_empty());
    assert_eq!(asked_at(&http, CLAIM), 0);
}

/// A part held by `holder` that a claim leaves `claimed`.
fn part(holder: crate::ports::service::Owner, claimed: crate::ports::service::Owner) -> Part {
    Part::held(holder, claimed)
}

/// What install's claim of `part`, of `installed`, comes to through `ctx`: who holds it, why
/// it could not be asked, or what is said where nobody entered its code.
async fn as_installed(
    ctx: &Ctx,
    installed: &crate::plugin::Installed,
    part: &Part,
) -> Result<Result<crate::ports::service::Owner, String>, String> {
    use super::super::super::owning::{claimed_as_installed, Installing};
    let Some(placed) = installed.services.first() else {
        return Err("no service".to_owned());
    };
    let reaching = super::super::super::owning::Reaching {
        part,
        restarts: &super::NeverRestarted,
    };
    match claimed_as_installed(ctx, installed, placed, reaching).await {
        Installing::Answered(answered) => Ok(answered.map_err(|failure| failure.to_string())),
        Installing::Unentered(said) => Err(said),
    }
}

/// What install's claim of `part` comes to, asking through `asking`, its stack in
/// `project`.
async fn installed_claim(
    project: &Path,
    part: &Part,
    asking: Arc<dyn Asking>,
) -> (
    Ctx,
    Result<Result<crate::ports::service::Owner, String>, String>,
) {
    let ctx = coded_ctx(project, Fake::silent(), FIRST, asking);
    let claimed = as_installed(&ctx, &coded(), part).await;
    (ctx, claimed)
}

#[tokio::test]
async fn install_claims_an_open_part_with_the_code_entered_and_drops_it_after() {
    use crate::ports::service::Owner;
    let project = lemonfiber_fixtures::scratch::Scratch::new("owning-coded-install");
    let open = part(Owner::Open, Owner::Ours);
    let (ctx, claimed) = installed_claim(&project, &open, Typing::answering(TYPED)).await;
    assert!(matches!(claimed, Ok(Ok(Owner::Ours))), "{claimed:?}");
    assert_eq!(open.claims(), 1);
    assert_eq!(kept(&ctx), None);
    let (baseline, _) = crate::seed::run::load_baseline(&ctx).starting();
    assert_eq!(
        baseline.expected(SERVICE, super::super::super::owning::FIELD),
        Some("ours")
    );
}

#[tokio::test]
async fn install_says_an_open_part_nobody_enters_a_code_for_is_open_naming_the_code() {
    use crate::ports::service::Owner;
    let project = lemonfiber_fixtures::scratch::Scratch::new("owning-coded-install-none");
    let open = part(Owner::Open, Owner::Ours);
    let (_, claimed) =
        installed_claim(&project, &open, Arc::new(crate::ports::asking::Nobody)).await;
    assert!(
        matches!(&claimed, Err(said) if said.contains(&setting())),
        "{claimed:?}"
    );
    assert_eq!(open.claims(), 0);
}

/// What the baseline records of who holds the part once install's claim of `part`, asking
/// through `asking`, comes to over a baseline that recorded it as lemonfiber's.
async fn reread_on_install(name: &str, part: &Part, asking: Arc<dyn Asking>) -> Option<String> {
    let project = lemonfiber_fixtures::scratch::Scratch::new(name);
    let ctx = coded_ctx(&project, Fake::silent(), FIRST, asking.clone());
    let field = super::super::super::owning::FIELD;
    let mut baseline = crate::baseline::Baseline::new();
    baseline.record(SERVICE, field, "ours", ctx.stamp());
    crate::seed::run::save_baseline(&ctx, &baseline);
    let _ = installed_claim(&project, part, asking).await;
    let (baseline, _) = crate::seed::run::load_baseline(&ctx).starting();
    baseline.expected(SERVICE, field).map(str::to_owned)
}

#[tokio::test]
async fn install_finding_a_part_recorded_lemonfibers_open_or_somebody_elses_revokes_the_record() {
    use crate::ports::service::Owner;
    let nobody: Arc<dyn Asking> = Arc::new(crate::ports::asking::Nobody);
    for (name, part, asking) in [
        (
            "owning-coded-revoked-unentered",
            part(Owner::Open, Owner::Ours),
            nobody,
        ),
        (
            "owning-coded-revoked-theirs",
            part(Owner::Theirs, Owner::Ours),
            Typing::answering(TYPED) as Arc<dyn Asking>,
        ),
        (
            "owning-coded-revoked-unkept",
            part(Owner::Open, Owner::Ours),
            Typing::answering("43\n21") as Arc<dyn Asking>,
        ),
    ] {
        let recorded = reread_on_install(name, &part, asking).await;

        assert_eq!(recorded.as_deref(), Some("not-ours"), "{name}");
    }
}

#[tokio::test]
async fn install_asks_no_code_for_a_part_already_held_and_fails_one_it_cannot_keep() {
    use crate::ports::service::Owner;
    let project = lemonfiber_fixtures::scratch::Scratch::new("owning-coded-install-held");
    let theirs = part(Owner::Theirs, Owner::Ours);
    let typing = Typing::answering(TYPED);
    let (_, claimed) = installed_claim(&project, &theirs, typing.clone()).await;
    assert!(matches!(claimed, Ok(Ok(Owner::Theirs))), "{claimed:?}");
    assert!(typing.asked().is_empty());
    let spanning = part(Owner::Open, Owner::Ours);
    let project = lemonfiber_fixtures::scratch::Scratch::new("owning-coded-install-spanning");
    let (_, claimed) = installed_claim(&project, &spanning, Typing::answering("43\n21")).await;
    assert!(matches!(claimed, Ok(Err(_))), "{claimed:?}");
    assert_eq!(spanning.claims(), 0);
}

#[tokio::test]
async fn install_claims_a_part_that_takes_no_code_as_it_always_has() {
    use crate::ports::service::Owner;
    let project = lemonfiber_fixtures::scratch::Scratch::new("owning-coded-install-uncoded");
    let ctx = coded_ctx(&project, Fake::silent(), FIRST, Typing::answering(TYPED));
    let open = part(Owner::Open, Owner::Ours);
    let claimed = as_installed(&ctx, &claimer(), &open).await;
    assert!(matches!(claimed, Ok(Ok(Owner::Ours))), "{claimed:?}");
}

#[tokio::test]
async fn a_claim_brings_the_part_onto_the_household_and_finding_it_open_again_takes_it_off() {
    use super::super::super::owning::{kept_off, owned};
    let project = lemonfiber_fixtures::scratch::Scratch::new("owning-coded-kept-off");
    let fillers = coded_beside(&project);
    let off = |baseline: &Baseline| kept_off(&fillers, &[coded()], baseline);
    let mut baseline = Baseline::new();
    assert_eq!(off(&baseline), [SERVICE.to_owned()].into());

    let http = Fake::by_path(vec![(OWNER, holding("open")), (CLAIM, holding("ours"))]);
    let ctx = coded_ctx(&project, http, FIRST, Typing::answering(TYPED));
    owned(&ctx, &fillers, &[coded()], &mut baseline).await;
    assert!(off(&baseline).is_empty(), "{:?}", off(&baseline));

    let reopened = Fake::by_path(vec![(OWNER, holding("open")), (CLAIM, holding("ours"))]);
    let later = coded_ctx(
        &project,
        reopened.clone(),
        FIRST + 10,
        Typing::answering(TYPED),
    );
    let wirings = owned(&later, &fillers, &[coded()], &mut baseline).await.0;
    assert_eq!(
        wirings.first().map(|one| &one.state),
        Some(&crate::seed::State::Drifted),
        "{wirings:?}"
    );
    assert_eq!(off(&baseline), [SERVICE.to_owned()].into());
    assert_eq!(asked_at(&reopened, CLAIM), 0);
}

#[test]
fn a_part_that_takes_no_code_is_never_kept_off_the_household() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("owning-uncoded-kept-off");
    let kept = super::super::super::owning::kept_off(
        &beside(&project, &first_party(PLUGIN)),
        &[claimer()],
        &Baseline::new(),
    );
    assert!(kept.is_empty(), "{kept:?}");
}

#[tokio::test]
async fn install_says_a_code_it_could_not_drop_after_the_claim_answered() {
    use crate::ports::service::Owner;
    let project = lemonfiber_fixtures::scratch::Scratch::new("owning-coded-install-undropped");
    let ctx = coded_ctx(&project, Fake::silent(), FIRST, Typing::answering(TYPED));
    let blocked = part(Owner::Open, Owner::Ours).blocking(upstream_json(&ctx));
    let claimed = as_installed(&ctx, &coded(), &blocked).await;
    assert!(matches!(claimed, Ok(Err(_))), "{claimed:?}");
    assert_eq!(blocked.claims(), 1);
}

/// Whether the part is kept off the household after one seed of `ctx` against `baseline`.
async fn kept_off_after(ctx: &Ctx, project: &Path, baseline: &mut Baseline) -> bool {
    use super::super::super::owning::{kept_off, owned};
    let fillers = coded_beside(project);
    owned(ctx, &fillers, &[coded()], baseline).await;
    kept_off(&fillers, &[coded()], baseline).contains(SERVICE)
}

#[tokio::test(start_paused = true)]
async fn a_part_claimed_before_found_open_or_somebody_elses_is_kept_off_again() {
    for (name, owner) in [("theirs", holding("theirs")), ("open", holding("open"))] {
        let project =
            lemonfiber_fixtures::scratch::Scratch::new(&format!("owning-coded-off-{name}"));
        let http = Fake::by_path(vec![(OWNER, owner), (CLAIM, holding("ours"))]);
        let ctx = coded_ctx(&project, http.clone(), FIRST, Typing::answering(TYPED));
        let mut baseline = recorded();
        assert!(!super::super::super::owning::kept_off(
            &coded_beside(&project),
            &[coded()],
            &baseline
        )
        .contains(SERVICE));

        assert!(
            kept_off_after(&ctx, &project, &mut baseline).await,
            "{name}"
        );
        assert_eq!(asked_at(&http, CLAIM), 0, "{name}");
    }
}

/// A part lemonfiber's record says it holds, whose adapter cannot say who holds it or
/// cannot be asked, is said as one that could not be checked, and its record is kept.
#[tokio::test(start_paused = true)]
async fn a_part_claimed_before_whose_holder_cannot_be_checked_keeps_its_record() {
    for (name, http) in [
        (
            "settling",
            Fake::by_path(vec![(OWNER, holding("settling")), (CLAIM, holding("ours"))]),
        ),
        (
            "failing",
            Fake::by_path(vec![
                (OWNER, Answer::reply(500, "")),
                (CLAIM, holding("ours")),
            ]),
        ),
        ("unasked", Fake::silent()),
    ] {
        let project =
            lemonfiber_fixtures::scratch::Scratch::new(&format!("owning-coded-kept-{name}"));
        let mut ctx = if name == "unasked" {
            contracted_ctx(&project, SERVICE, false, http.clone())
                .with_asking(Typing::answering(TYPED))
        } else {
            coded_ctx(&project, http.clone(), FIRST, Typing::answering(TYPED))
        };
        ctx.seams.clock = lemonfiber_fixtures::ports::Stopped::into_today(FIRST);
        let mut baseline = recorded();
        let fillers = coded_beside(&project);

        let wirings = super::super::super::owning::owned(&ctx, &fillers, &[coded()], &mut baseline)
            .await
            .0;

        assert!(
            wirings.first().is_some_and(|one| matches!(&one.state,
                crate::seed::State::Failed { detail } if detail.contains("could not be checked"))),
            "{name}: {wirings:?}"
        );
        assert_eq!(asked_at(&http, CLAIM), 0, "{name}");
        assert_eq!(
            baseline.expected(SERVICE, super::super::super::owning::FIELD),
            Some("ours"),
            "{name}"
        );
        assert!(
            !super::super::super::owning::kept_off(&fillers, &[coded()], &baseline)
                .contains(SERVICE),
            "{name}"
        );
    }
}

#[tokio::test]
async fn a_part_never_claimed_and_left_open_is_asked_for_its_code_again_on_the_next_seed() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("owning-coded-again");
    let http = Fake::by_path(vec![(OWNER, holding("open")), (CLAIM, holding("ours"))]);
    let nobody = coded_ctx(
        &project,
        http.clone(),
        FIRST,
        Arc::new(crate::ports::asking::Nobody),
    );
    let mut baseline = Baseline::new();
    assert!(kept_off_after(&nobody, &project, &mut baseline).await);

    let typing = Typing::answering(TYPED);
    let later = coded_ctx(&project, http.clone(), FIRST + 10, typing.clone());
    assert!(!kept_off_after(&later, &project, &mut baseline).await);
    assert_eq!(typing.asked().len(), 1);
    assert_eq!(asked_at(&http, CLAIM), 1);
}

#[tokio::test]
async fn a_refused_claim_of_a_part_somebody_else_then_holds_drops_the_code_and_says_refused() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("owning-coded-refused-theirs");
    let http = Fake::by_path_in_turn(vec![
        (OWNER, vec![holding("open"), holding("theirs")]),
        (CLAIM, vec![Answer::reply(403, "no")]),
    ]);
    let ctx = coded_ctx(&project, http.clone(), FIRST, Typing::answering(TYPED));

    let wirings = seeded(&ctx, &project).await;

    assert!(
        matches!(
            wirings.first().map(|one| &one.state),
            Some(crate::seed::State::Refused { .. })
        ),
        "{wirings:?}"
    );
    assert_eq!(asked_at(&http, CLAIM), 1);
    assert_eq!(kept(&ctx), None);
    assert_eq!(handed(&ctx), "{}");
}

#[tokio::test]
async fn a_coded_part_whose_adapter_cannot_say_who_holds_it_is_stopped_again_and_asks_no_code() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("owning-coded-unsure");
    let http = Fake::by_path(vec![(OWNER, Answer::reply(500, "no"))]);
    let typing = Typing::answering(TYPED);
    let ctx = coded_ctx(&project, http.clone(), FIRST, typing.clone());

    let wirings = seeded(&ctx, &project).await;

    assert!(
        matches!(
            wirings.first().map(|one| &one.state),
            Some(crate::seed::State::Failed { detail })
                if detail.contains("so lemonfiber stops it again")
        ),
        "{wirings:?}"
    );
    assert!(typing.asked().is_empty());
    assert_eq!(asked_at(&http, CLAIM), 0);
}

mod rehearsed;
