//! Holding each curator's quality profiles through a quality sync speaking its contract.

use super::*;
use crate::test_support::syncing::{curator as holding, the_sync, CATALOGUE};

/// What a sync answers for a curator it has applied nothing to.
const NOTHING_APPLIED: &str = "null";

/// Where a sync is asked what it last applied.
const APPLIED: &str = "/lemonfiber/quality.sync/v1/applied";

/// Where a sync is told to apply a preset.
const APPLY: &str = "/lemonfiber/quality.sync/v1/apply";

/// Where a sync is asked what putting a preset back would replace.
const EDITED: &str = "/lemonfiber/quality.sync/v1/edited";

/// What a sync answers for a configuration nobody edited by hand.
const NOTHING_EDITED: &str = "null";

/// The sync as a replaced key's copies name it.
const THE_SYNC: &str = "sync the stand-in";

/// [`the_sync`] beside a curator of each kind of video and one of music, each moved into
/// its plugin, trusting `trusted` beside the bundle's plugins.
fn a_sync(
    project: &std::path::Path,
    trusted: &[crate::plugin::first_party::FirstParty],
    speaking: bool,
) -> crate::wiring::Fillers {
    let curators = vec![
        curator("sonarr", 8989, "tv"),
        curator("radarr", 7878, "movies"),
        curator("lidarr", 8686, "music"),
    ];
    let installed: Vec<crate::plugin::Installed> = [the_sync(speaking)]
        .into_iter()
        .chain(curators_moved(&curators))
        .collect();
    fillers_trusting(curators, &installed, project, &beside_the_bundle(trusted))
}

/// What one `apply` carried.
#[derive(serde::Deserialize)]
struct Told {
    /// The curator, and the preset it is held to.
    profiled: crate::ports::service::Profiled,
}

/// A sync answering `edited` with no edit, `applied` with `applied`, the catalogue and every
/// curator as a hand-over reads them, and taking every `apply`.
fn syncing(applied: &'static str) -> Arc<Fake> {
    Fake::by_path(vec![
        (EDITED, Answer::reply(200, NOTHING_EDITED)),
        (APPLIED, Answer::reply(200, applied)),
        (APPLY, Answer::reply(204, "")),
        (INTENDED, Answer::reply(200, CATALOGUE)),
        (CUSTOM_FORMATS, Answer::reply(200, holding(1700))),
    ])
}

/// [`contracted_ctx`] keyed, with every curator's adapter moved into its plugin and running,
/// so a hand-over can read each curator before it writes.
fn reading_curators(project: &std::path::Path, http: Arc<Fake>) -> Ctx {
    let mut ctx = contracted_ctx(project, "sync", true, http);
    ctx.settings.stack_dir = Some(project.to_path_buf());
    crate::test_support::syncing::curating(&mut ctx);
    for curator in crate::test_support::curators::ALL {
        let key = crate::plugin::key_file(project, curator.adapter);
        let _ = std::fs::create_dir_all(key.parent().unwrap_or(&key));
        let _ = std::fs::write(&key, crate::test_support::adapted::KEY);
    }
    ctx
}

/// The bodies of every `apply` the sync was told.
fn applied_bodies(http: &Fake) -> Vec<String> {
    http.requests()
        .into_iter()
        .filter(|one| one.url.ends_with("/apply"))
        .filter_map(|one| one.body)
        .collect()
}

#[tokio::test]
async fn a_first_party_sync_holds_each_video_curator_to_the_chosen_preset_over_its_contract() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("quality-contracted");
    let http = syncing(NOTHING_APPLIED);
    let ctx = reading_curators(&project, http.clone());
    let fillers = a_sync(&project, &first_party("syncer"), true);

    let wirings = super::super::quality::seed_quality(&ctx, &fillers).await;

    let held: Vec<(&str, &crate::seed::State)> = wirings
        .iter()
        .map(|wiring| (wiring.connection.as_str(), &wiring.state))
        .collect();
    assert_eq!(
        held,
        vec![
            ("Sonarr's quality profiles", &crate::seed::State::Wired),
            ("Radarr's quality profiles", &crate::seed::State::Wired),
        ]
    );
    assert!(http
        .requests()
        .iter()
        .filter(|one| one.url.contains("/quality.sync/"))
        .all(|one| one
            .url
            .starts_with("http://127.0.0.1:8080/lemonfiber/quality.sync/v1/")));
    let told: Vec<Option<(&str, u16, String, crate::quality::Preset)>> = applied_bodies(&http)
        .iter()
        .map(|body| {
            serde_json::from_str::<Told>(body).ok().map(|told| {
                (
                    told.profiled.which.media_type(),
                    told.profiled.port,
                    told.profiled.api_key,
                    told.profiled.preset,
                )
            })
        })
        .collect();
    let preset = crate::quality::Preset::default_preset();
    assert_eq!(
        told,
        vec![
            Some(("tv", 8989, "the-key".to_owned(), preset)),
            Some(("movies", 7878, "the-key".to_owned(), preset)),
        ]
    );
}

#[tokio::test]
async fn a_sync_already_holding_the_preset_is_told_nothing_and_a_rehearsal_says_what_it_would() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("quality-held");
    let http = syncing(r#""balanced""#);
    let ctx = contracted_ctx(&project, "sync", true, http.clone());
    let fillers = a_sync(&project, &first_party("syncer"), true);

    let wirings = super::super::quality::seed_quality(&ctx, &fillers).await;

    assert_eq!(wirings.len(), 2, "{wirings:?}");
    assert!(wirings
        .iter()
        .all(|wiring| wiring.state == crate::seed::State::AlreadyWired));
    assert!(applied_bodies(&http).is_empty());

    let rehearsed = syncing(r#""maximum""#);
    let mut ctx = contracted_ctx(&project, "sync", true, rehearsed.clone());
    ctx.dry_run = true;
    let wirings = super::super::quality::seed_quality(&ctx, &fillers).await;

    assert_eq!(wirings.len(), 2, "{wirings:?}");
    assert!(
        wirings.iter().all(|wiring| wiring.state
            == crate::seed::State::WouldWire {
                yours: Some("maximum".to_owned()),
                ours: Some("balanced, and sync may restart to take it up".to_owned()),
            }),
        "{wirings:?}"
    );
    assert!(applied_bodies(&rehearsed).is_empty());
}

#[tokio::test]
async fn a_replaced_curator_key_is_handed_to_the_sync_whatever_it_last_applied() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("quality-reprofiled");
    let http = syncing(r#""balanced""#);
    let ctx = contracted_ctx(&project, "sync", true, http.clone());
    let fillers = a_sync(&project, &first_party("syncer"), true);

    let reprofiled = super::super::quality::reprofile(&ctx, &fillers, "radarr").await;

    assert_eq!(
        reprofiled,
        vec![(THE_SYNC.to_owned(), crate::seed::State::Wired)]
    );
    let told = applied_bodies(&http);
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(told.iter().all(|body| body.contains("7878")));
    assert!(super::super::quality::reprofile(&ctx, &fillers, "lidarr")
        .await
        .is_empty());
}

#[tokio::test]
async fn a_sync_that_cannot_be_asked_over_its_contract_is_asked_nothing() {
    for (tag, trusted, keyed, speaking) in [
        ("untrusted", &[][..], true, true),
        ("unkeyed", &first_party("syncer")[..], false, true),
        ("unspoken", &first_party("syncer")[..], true, false),
    ] {
        let project = lemonfiber_fixtures::scratch::Scratch::new(&format!("quality-{tag}"));
        let http = syncing(NOTHING_APPLIED);
        let ctx = contracted_ctx(&project, "sync", keyed, http.clone());
        let fillers = a_sync(&project, trusted, speaking);

        let wirings = super::super::quality::seed_quality(&ctx, &fillers).await;
        let reprofiled = super::super::quality::reprofile(&ctx, &fillers, "sonarr").await;

        assert!(wirings.is_empty(), "{tag}: {wirings:?}");
        assert!(reprofiled.is_empty(), "{tag}: {reprofiled:?}");
        assert!(http.requests().is_empty(), "{tag}: {:?}", http.requests());
    }
}

#[tokio::test]
async fn an_unreadable_choice_is_reported_on_every_curator_and_never_applied() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("quality-unreadable");
    let env = project.join(".env");
    let _ = std::fs::write(env.with_file_name("quality.json"), "not json");
    let http = syncing(NOTHING_APPLIED);
    let mut ctx = contracted_ctx(&project, "sync", true, http.clone());
    ctx.settings.env_file = Some(env);
    let fillers = a_sync(&project, &first_party("syncer"), true);

    let wirings = super::super::quality::seed_quality(&ctx, &fillers).await;
    let reprofiled = super::super::quality::reprofile(&ctx, &fillers, "sonarr").await;

    let failed = |state: &crate::seed::State| matches!(state, crate::seed::State::Failed { detail } if detail.contains("quality.json"));
    assert_eq!(wirings.len(), 2, "{wirings:?}");
    assert!(
        wirings.iter().all(|wiring| failed(&wiring.state)),
        "{wirings:?}"
    );
    assert!(
        matches!(reprofiled.as_slice(), [(name, state)] if name == THE_SYNC && failed(state)),
        "{reprofiled:?}"
    );
    assert!(applied_bodies(&http).is_empty());
}

#[tokio::test]
async fn a_curator_holding_no_minted_key_is_skipped_and_owes_the_sync_nothing() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("quality-unkeyed-curator");
    let http = syncing(NOTHING_APPLIED);
    let ctx = forgetting_minted(contracted_ctx(&project, "sync", true, http.clone()));
    let fillers = a_sync(&project, &first_party("syncer"), true);

    let wirings = super::super::quality::seed_quality(&ctx, &fillers).await;
    let reprofiled = super::super::quality::reprofile(&ctx, &fillers, "sonarr").await;

    assert_eq!(wirings.len(), 2, "{wirings:?}");
    assert!(
        wirings
            .iter()
            .all(|wiring| matches!(wiring.state, crate::seed::State::Skipped { .. })),
        "{wirings:?}"
    );
    assert!(reprofiled.is_empty(), "{reprofiled:?}");
    assert!(http.requests().is_empty(), "{:?}", http.requests());
}

#[tokio::test]
async fn a_sync_that_refuses_a_read_or_a_write_is_reported_rather_than_passed_over() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("quality-refusing");
    let fillers = a_sync(&project, &first_party("syncer"), true);
    let unedited = Fake::by_path(vec![(EDITED, Answer::reply(500, ""))]);
    let unread = Fake::by_path(vec![
        (EDITED, Answer::reply(200, NOTHING_EDITED)),
        (APPLIED, Answer::reply(500, "")),
    ]);
    let unwritten = Fake::by_path(vec![
        (EDITED, Answer::reply(200, NOTHING_EDITED)),
        (APPLIED, Answer::reply(200, NOTHING_APPLIED)),
        (APPLY, Answer::reply(500, "")),
        (INTENDED, Answer::reply(200, CATALOGUE)),
        (CUSTOM_FORMATS, Answer::reply(200, holding(1700))),
    ]);

    let not_read = super::super::quality::seed_quality(
        &contracted_ctx(&project, "sync", true, unread.clone()),
        &fillers,
    )
    .await;
    let edits = lemonfiber_fixtures::scratch::Scratch::new("quality-refusing-edits");
    let not_edited = super::super::quality::seed_quality(
        &contracted_ctx(&edits, "sync", true, unedited.clone()),
        &fillers,
    )
    .await;
    let written = lemonfiber_fixtures::scratch::Scratch::new("quality-refusing-written");
    let unwritten_ctx = reading_curators(&written, unwritten.clone());
    let not_written = super::super::quality::seed_quality(&unwritten_ctx, &fillers).await;
    let reprofiling = lemonfiber_fixtures::scratch::Scratch::new("quality-refusing-reprofiled");
    let not_reprofiled = super::super::quality::reprofile(
        &reading_curators(&reprofiling, unwritten.clone()),
        &fillers,
        "radarr",
    )
    .await;

    for wirings in [&not_edited, &not_read, &not_written] {
        assert_eq!(wirings.len(), 2, "{wirings:?}");
        assert!(
            wirings
                .iter()
                .all(|wiring| matches!(wiring.state, crate::seed::State::Failed { .. })),
            "{wirings:?}"
        );
    }
    assert!(
        matches!(
            not_reprofiled.as_slice(),
            [(_, crate::seed::State::Failed { .. })]
        ),
        "{not_reprofiled:?}"
    );
    assert!(applied_bodies(&unread).is_empty());
    assert!(applied_bodies(&unedited).is_empty());
}

/// Where a sync is told to put a preset back over a hand edit.
const REAPPLY: &str = "/lemonfiber/quality.sync/v1/reapply";

/// A hand edit, as the sync answers it.
const AN_EDIT: &str = r#"{"path":"recyclarr.yml","on_disk":"min: 0\n","preset":"min: 25\n"}"#;

/// Where a sync is asked what the catalogue gives a preset.
const INTENDED: &str = "/lemonfiber/quality.sync/v1/intended";

/// Where a curator is asked the custom formats it holds.
const CUSTOM_FORMATS: &str = "/custom_formats";

/// A sync answering `edited` with [`AN_EDIT`], `reapply` with `reapplied`, and the
/// catalogue and every curator as one reapply reads them.
fn reapplying(reapplied: &'static str) -> Arc<Fake> {
    Fake::by_path(vec![
        (EDITED, Answer::reply(200, AN_EDIT)),
        (REAPPLY, Answer::reply(200, reapplied)),
        (INTENDED, Answer::reply(200, CATALOGUE)),
        (CUSTOM_FORMATS, Answer::reply(200, holding(1700))),
    ])
}

/// How many times `http` was asked at `path`.
fn asked_at(http: &Fake, path: &str) -> usize {
    http.requests()
        .iter()
        .filter(|one| one.url.ends_with(path))
        .count()
}

/// A machine holding the sync and every curator askable, answering as `http` does.
fn curating_machine(name: &str, http: &Arc<Fake>) -> Ctx {
    let mut ctx = crate::test_support::syncing::machine(name, Arc::clone(http), false);
    crate::test_support::syncing::curating(&mut ctx);
    ctx
}

/// Every filler the stack `ctx` manages holds: none where it manages none.
fn managed_fillers(ctx: &Ctx) -> crate::wiring::Fillers {
    crate::seed::run::managed(ctx)
        .map(|(_, _, fillers)| fillers)
        .unwrap_or_default()
}

#[tokio::test]
async fn a_rehearsal_shows_the_edit_and_the_real_run_puts_the_preset_back_over_it() {
    let selection = crate::quality::Selection::everywhere(crate::quality::Preset::default_preset());
    let edit = crate::model::StackEdit {
        path: "recyclarr.yml".to_owned(),
        diff: "- min: 0\n+ min: 25\n".to_owned(),
    };
    let http = reapplying(format!(r#"{{"replaced":{AN_EDIT},"applied":null}}"#).leak());
    let mut ctx = curating_machine("quality-reapply", &http);
    let fillers = managed_fillers(&ctx);
    ctx.dry_run = true;

    let shown = super::super::quality::reapplied(&ctx, &fillers, &selection).await;

    assert_eq!(shown, Some(Ok(Some(edit.clone()))));
    assert_eq!(
        (asked_at(&http, "/edited"), asked_at(&http, "/reapply")),
        (2, 0)
    );

    ctx.dry_run = false;
    let put_back = super::super::quality::reapplied(&ctx, &fillers, &selection).await;

    assert_eq!(put_back, Some(Ok(Some(edit))));
    assert_eq!(asked_at(&http, "/reapply"), 2);
}

#[tokio::test]
async fn a_sync_taking_it_up_only_once_it_restarts_is_restarted_or_said_not_to_have_been() {
    let selection = crate::quality::Selection::everywhere(crate::quality::Preset::default_preset());
    let http = reapplying(r#"{"replaced":null,"applied":"on-restart"}"#);
    let mut ctx = curating_machine("quality-reapply-restart", &http);
    let fillers = managed_fillers(&ctx);
    ctx.seams.runner = Arc::new(lemonfiber_fixtures::support::Recording::answering(Ok(
        crate::ports::process::Output {
            status: Some(1),
            stdout: String::new(),
            stderr: "the engine refused".to_owned(),
        },
    )));

    let put_back = super::super::quality::reapplied(&ctx, &fillers, &selection).await;

    assert!(
        matches!(&put_back, Some(Err(why)) if why.starts_with("sync takes it up only once it starts again")),
        "{put_back:?}"
    );
}

/// A sync answers the preset it was handed whether or not it ran with it since, so one whose
/// restart failed is started again by the next seed, once.
#[tokio::test(start_paused = true)]
async fn a_sync_not_started_again_is_started_by_the_next_seed() {
    let http = Fake::by_path(vec![
        (EDITED, Answer::reply(200, NOTHING_EDITED)),
        (APPLIED, Answer::reply(200, "\"balanced\"")),
        ("/lemonfiber/adapter/v1/ready", Answer::reply(200, "true")),
    ]);
    let mut ctx = curating_machine("quality-owed", &http);
    ctx.seams.runner = crate::test_support::egress::ran();
    let fillers = managed_fillers(&ctx);
    let states = |wirings: Vec<crate::seed::Wiring>| {
        let states = wirings.into_iter().map(|one| one.state);
        states.collect::<Vec<_>>()
    };
    let sync = "sync";
    assert_eq!(super::super::restarting::owed::noted(&ctx, sync), Ok(false));

    ctx.dry_run = true;
    let would = states(super::super::quality::seed_quality(&ctx, &fillers).await);
    assert!(
        !would.is_empty()
            && would
                .iter()
                .all(|one| matches!(one, State::WouldWire { .. })),
        "{would:?}"
    );
    ctx.dry_run = false;
    let first = states(super::super::quality::seed_quality(&ctx, &fillers).await);
    assert!(
        matches!(first.split_first(), Some((State::Restarted { .. }, rest))
            if rest.iter().all(|one| *one == State::AlreadyWired)),
        "{first:?}"
    );
    let next = states(super::super::quality::seed_quality(&ctx, &fillers).await);
    assert!(
        next.iter().all(|one| *one == State::AlreadyWired),
        "{next:?}"
    );
    assert_eq!(asked_at(&http, APPLY), 0);

    let at = crate::app::targets::beside_env(&ctx, crate::config::paths::OWED_RESTARTS);
    assert!(at.is_some_and(|at| std::fs::write(at, "not a record").is_ok()));
    let untold = states(super::super::quality::seed_quality(&ctx, &fillers).await);
    assert!(
        untold.iter().all(|one| matches!(one, State::Failed { .. })),
        "{untold:?}"
    );
}

/// A sync whose restart cannot be noted is handed nothing, by a seed or by putting a preset
/// back.
#[tokio::test]
async fn a_sync_whose_restart_cannot_be_noted_is_handed_nothing() {
    let http = syncing(NOTHING_APPLIED);
    let ctx = curating_machine("quality-unnoted", &http);
    let fillers = managed_fillers(&ctx);
    let at = crate::app::targets::beside_env(&ctx, crate::config::paths::OWED_RESTARTS);
    assert!(at.is_some_and(|at| std::fs::write(at, "not a record").is_ok()));
    let selection = crate::quality::Selection::everywhere(crate::quality::Preset::default_preset());

    let seeded = super::super::quality::seed_quality(&ctx, &fillers).await;
    let put_back = super::super::quality::reapplied(&ctx, &fillers, &selection).await;

    assert!(
        !seeded.is_empty()
            && seeded
                .iter()
                .all(|one| matches!(one.state, State::Failed { .. })),
        "{seeded:?}"
    );
    assert!(matches!(put_back, Some(Err(_))), "{put_back:?}");
    assert_eq!((asked_at(&http, APPLY), asked_at(&http, REAPPLY)), (0, 0));
}

#[tokio::test]
async fn a_refusing_sync_or_an_unkeyed_curator_is_said_and_an_unspoken_or_unkeyed_sync_is_not_asked(
) {
    let project = lemonfiber_fixtures::scratch::Scratch::new("quality-reapply-refused");
    let selection = crate::quality::Selection::everywhere(crate::quality::Preset::default_preset());
    let refusing = contracted_ctx(
        &project,
        "sync",
        true,
        Fake::by_path(vec![(REAPPLY, Answer::reply(500, ""))]),
    );
    let speaking = a_sync(&project, &first_party("syncer"), true);

    let refused = super::super::quality::reapplied(&refusing, &speaking, &selection).await;
    let elsewhere = lemonfiber_fixtures::scratch::Scratch::new("quality-reapply-unkeyed");
    let forgotten = forgetting_minted(contracted_ctx(&elsewhere, "sync", true, reapplying("null")));
    let unkeyed = super::super::quality::reapplied(
        &forgotten,
        &a_sync(&elsewhere, &first_party("syncer"), true),
        &selection,
    )
    .await;
    let unspoken = super::super::quality::reapplied(
        &contracted_ctx(&project, "sync", true, reapplying("null")),
        &a_sync(&project, &first_party("syncer"), false),
        &selection,
    )
    .await;
    let unheld = lemonfiber_fixtures::scratch::Scratch::new("quality-reapply-unasked");
    let unasked = super::super::quality::reapplied(
        &contracted_ctx(&unheld, "sync", false, reapplying("null")),
        &a_sync(&unheld, &first_party("syncer"), true),
        &selection,
    )
    .await;

    assert!(matches!(refused, Some(Err(_))), "{refused:?}");
    assert!(
        matches!(&unkeyed, Some(Err(why)) if why == "lemonfiber holds no key for Sonarr"),
        "{unkeyed:?}"
    );
    assert_eq!((unspoken, unasked), (None, None));
}

#[tokio::test]
async fn a_hand_edit_is_kept_by_a_run_holding_the_preset_and_a_rehearsal_of_one() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("quality-kept");
    let fillers = a_sync(&project, &first_party("syncer"), true);
    let http = Fake::by_path(vec![
        (EDITED, Answer::reply(200, AN_EDIT)),
        (APPLIED, Answer::reply(200, NOTHING_APPLIED)),
        (APPLY, Answer::reply(204, "")),
    ]);
    let mut rehearsing = contracted_ctx(&project, "sync", true, http.clone());
    rehearsing.dry_run = true;
    let rehearsed = super::super::quality::seed_quality(&rehearsing, &fillers).await;
    let ran = super::super::quality::seed_quality(
        &contracted_ctx(&project, "sync", true, http.clone()),
        &fillers,
    )
    .await;

    let kept = crate::seed::State::Kept {
        path: "recyclarr.yml".to_owned(),
    };
    for wirings in [&rehearsed, &ran] {
        assert_eq!(wirings.len(), 2, "{wirings:?}");
        assert!(
            wirings.iter().all(|wiring| wiring.state == kept),
            "{wirings:?}"
        );
    }
    assert!(kept.is_settled());
    assert_eq!(
        (
            asked_at(&http, "/applied"),
            asked_at(&http, "/apply"),
            asked_at(&http, "/reapply")
        ),
        (0, 0, 0)
    );
}

/// A sync answering `edited` with `edit` for every curator, and nothing else.
fn editing(edit: &serde_json::Value) -> Arc<Fake> {
    Fake::by_path(vec![(EDITED, Answer::reply(200, edit.to_string().leak()))])
}

#[tokio::test]
async fn a_hand_edit_named_by_what_a_terminal_obeys_is_refused_without_its_name_or_a_write() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("quality-kept-forged");
    let fillers = a_sync(&project, &first_party("syncer"), true);

    for path in [
        "recyclarr.yml\n  ✓ Radarr's quality profiles   already wired",
        "\u{1b}[2Jrecyclarr.yml",
    ] {
        let http = editing(&serde_json::json!({ "path": path, "on_disk": "", "preset": "" }));
        let ctx = contracted_ctx(&project, "sync", true, http.clone());

        let wirings = super::super::quality::seed_quality(&ctx, &fillers).await;

        assert_eq!(wirings.len(), 2, "{wirings:?}");
        assert!(
            wirings.iter().all(|wiring| matches!(
                &wiring.state,
                crate::seed::State::Failed { detail } if !detail.contains("recyclarr")
            )),
            "{wirings:?}"
        );
        assert_eq!(asked_at(&http, "/apply"), 0);
    }
}

#[tokio::test]
async fn a_kept_edit_holding_a_secret_is_named_with_it_taken_out_and_nothing_it_holds_is_said() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("quality-kept-secret");
    let fillers = a_sync(&project, &first_party("syncer"), true);
    let http = editing(&serde_json::json!({
        "path": "the-key/recyclarr.yml",
        "on_disk": "api_key: the-key\nmin: 0\n",
        "preset": "api_key: the-key\nmin: 25\n",
    }));
    let ctx = contracted_ctx(&project, "sync", true, http);

    let wirings = super::super::quality::seed_quality(&ctx, &fillers).await;

    let said = serde_json::to_string(&wirings).unwrap_or_default();
    assert!(
        wirings.iter().all(|wiring| wiring.state
            == crate::seed::State::Kept {
                path: format!("{}/recyclarr.yml", crate::error::withheld::REDACTED),
            }),
        "{wirings:?}"
    );
    assert!(
        !said.contains("the-key") && !said.contains("min:"),
        "{said}"
    );
}

/// [`the_sync`] and a second one beside a curator of each kind of video, each moved into
/// its plugin, settled as `chosen` says.
fn two_syncs(project: &std::path::Path, chosen: Option<&str>) -> crate::wiring::Fillers {
    let curators = vec![
        curator("sonarr", 8989, "tv"),
        curator("radarr", 7878, "movies"),
    ];
    let mut other = the_sync(true);
    "resyncer".clone_into(&mut other.plugin);
    for placed in &mut other.services {
        "resync".clone_into(&mut placed.service);
    }
    let installed: Vec<crate::plugin::Installed> = [the_sync(true), other]
        .into_iter()
        .chain(curators_moved(&curators))
        .collect();
    crate::test_support::stack_fillers_choosing(
        curators,
        &installed,
        (Some(project), &beside_the_bundle(&first_party("syncer"))),
        &crate::wiring::Chosen::read(chosen),
    )
}

#[tokio::test]
async fn only_the_sync_the_cores_ask_settles_on_holds_the_curators() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("quality-settled");
    let http = syncing(NOTHING_APPLIED);
    let ctx = reading_curators(&project, http.clone());

    let contested = super::super::quality::seed_quality(&ctx, &two_syncs(&project, None)).await;
    let passed_over = super::super::quality::seed_quality(
        &ctx,
        &two_syncs(&project, Some("quality.sync=resync")),
    )
    .await;
    let asked_before = applied_bodies(&http).len();
    let chosen =
        super::super::quality::seed_quality(&ctx, &two_syncs(&project, Some("quality.sync=sync")))
            .await;

    assert!(contested.is_empty());
    assert!(passed_over.is_empty());
    assert_eq!(asked_before, 0);
    assert_eq!(
        chosen
            .iter()
            .map(|wiring| (wiring.connection.as_str(), &wiring.state))
            .collect::<Vec<_>>(),
        vec![
            ("Sonarr's quality profiles", &crate::seed::State::Wired),
            ("Radarr's quality profiles", &crate::seed::State::Wired),
        ]
    );
    assert_eq!(applied_bodies(&http).len(), 2);
}
