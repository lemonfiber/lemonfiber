use super::super::super::fixtures::declaring;
use super::*;

#[tokio::test]
async fn an_item_the_client_holds_matched_and_linked_proves_the_wiring() {
    let project = Scratch::new("cross-seed-proved");
    let ctx = machine(&project, tool(&accepted()));

    let report = proved(&ctx).await;

    assert_eq!(report.proof.state, ProofState::Working);
    assert_eq!(report.proof.checked, Some(ctx.seconds()));
    assert_eq!(report.proof.against, super::super::AGAINST);
    assert_eq!(report.state, CrossSeedState::Seeding);
}

#[tokio::test]
async fn a_file_that_does_not_link_into_the_link_directory_leaves_the_wiring_unproven() {
    let fault = || Err(crate::ports::filesystem::Fault::new("cross-device link"));
    let other = crate::ports::filesystem::Identity { file: 8, links: 1 };
    for (name, filesystem, said) in [
        (
            "cross-seed-unlinked",
            Probing {
                links: fault(),
                ..Probing::healthy()
            },
            "a file in /data/torrents cannot be linked into /data/cross-seed",
        ),
        (
            "cross-seed-unwritable",
            Probing {
                writes: fault(),
                ..Probing::healthy()
            },
            "no file could be made in /data/torrents to link: cross-device link",
        ),
        (
            "cross-seed-unconfirmed",
            Probing {
                confirmed: Ok(other),
                ..Probing::healthy()
            },
            "could not be told to be the same file",
        ),
    ] {
        let project = Scratch::new(name);
        let ctx = machine(&project, tool(&accepted())).with_filesystem(Arc::new(filesystem));

        let (state, why) = unproved(&ctx).await;

        assert_eq!(state, ProofState::Unproven, "{name}");
        assert!(why.contains(said), "{name}: {why}");
    }
}

#[tokio::test]
async fn a_directory_that_resolves_nowhere_leaves_the_wiring_unproven() {
    let project = Scratch::new("cross-seed-unresolved");
    let filesystem = Probing {
        resolves: Err(crate::ports::filesystem::Fault::new("permission denied")),
        ..Probing::healthy()
    };
    let ctx = machine(&project, tool(&accepted())).with_filesystem(Arc::new(filesystem));

    let (state, why) = unproved(&ctx).await;
    assert_eq!(state, ProofState::Unproven);
    assert!(why.contains("there is no such directory"), "{why}");
}

/// The client says where the item is as it sees it: a path the tool sees nothing at links
/// nothing, however well the directory above it does.
#[tokio::test]
async fn an_item_said_to_be_where_nothing_is_leaves_the_wiring_unproven_naming_the_path() {
    let project = Scratch::new("cross-seed-elsewhere");
    let data = project.join("library");
    assert!(std::fs::create_dir_all(data.join("cross-seed")).is_ok());
    let ctx = on_disk(&project, &data, tool(&accepted()));

    let (state, why) = unproved(&ctx).await;

    assert_eq!(state, ProofState::Unproven);
    assert!(why.contains(TORRENTS), "{why}");
    assert!(std::fs::create_dir_all(data.join("torrents")).is_ok());
    assert_eq!(proved(&ctx).await.proof.state, ProofState::Working);
    for dir in ["torrents", "cross-seed"] {
        let left: Vec<_> = std::fs::read_dir(data.join(dir))
            .into_iter()
            .flatten()
            .collect();
        assert!(left.is_empty(), "{dir}: {left:?}");
    }
}

#[tokio::test]
async fn an_item_no_indexer_answers_leaves_the_wiring_unproven_naming_what_was_searched() {
    let project = Scratch::new("cross-seed-unmatched");
    let unmatched = json!({ "state": "unmatched", "item": "Sintel" });
    let ctx = machine(&project, tool_but(TEST_MATCH, answered(&unmatched)));

    let (state, why) = unproved(&ctx).await;

    assert_eq!(state, ProofState::Unproven);
    assert!(why.contains("of Sintel,"), "{why}");
}

/// A machine whose tool answers as `http` does, its data root the real directory `data`.
fn on_disk(project: &Path, data: &Path, http: Arc<Fake>) -> Ctx {
    let at = data.to_string_lossy().into_owned();
    installed(project, TOOL, "torrent.crossseed", &[(&at, "/data")], http)
        .with_filesystem(Arc::new(lemonfiber_adapters::Disk))
}

#[tokio::test]
async fn a_client_that_holds_nothing_is_tested_with_a_file_that_is_removed_again() {
    for (name, answer, state, said) in [
        (
            "cross-seed-own-file",
            answered(&file_matched(&Value::Null)),
            ProofState::Working,
            "",
        ),
        (
            "cross-seed-own-file-unmatched",
            answered(&json!({
                "matched": { "state": "unmatched", "why": "the client did not take it" },
                "left": null,
            })),
            ProofState::Unproven,
            "the client did not take it",
        ),
        (
            "cross-seed-own-file-down",
            down(),
            ProofState::Unproven,
            "may still be in the torrent client: lemonfiber stop-seeding",
        ),
    ] {
        let project = Scratch::new(name);
        let data = project.join("library");
        let _ = std::fs::create_dir_all(&data);
        let http = empty(answer);
        let ctx = on_disk(&project, &data, http.clone());

        let proof = proved(&ctx).await.proof;

        assert_eq!(proof.state, state, "{name}: {:?}", proof.why);
        assert_eq!(proof.against, super::super::AGAINST_OWN_FILE, "{name}");
        assert!(proof.why.unwrap_or_default().contains(said), "{name}");
        let left: Vec<_> = std::fs::read_dir(&data).into_iter().flatten().collect();
        assert!(left.is_empty(), "{name}: {left:?}");
        assert!(
            http.requests()
                .iter()
                .any(|sent| sent.url.ends_with(TEST_FILE)
                    && sent
                        .body
                        .as_deref()
                        .is_some_and(|body| body.contains("/data/lemonfiber-cross-seed-test.txt"))),
            "{name}"
        );
    }
}

#[tokio::test]
async fn a_test_file_left_by_a_run_cut_short_is_made_anew() {
    let project = Scratch::new("cross-seed-left-behind");
    let data = project.join("library");
    let _ = std::fs::create_dir_all(&data);
    let _ = std::fs::write(
        data.join(crate::ports::service::CROSS_SEED_TEST_FILE),
        "lemonfiber wrote this",
    );
    let ctx = on_disk(
        &project,
        &data,
        empty(answered(&file_matched(&Value::Null))),
    );

    assert_eq!(proved(&ctx).await.proof.state, ProofState::Working);
}

/// A test cut short leaves its file, and the next one takes it away whether or not it needs
/// one of its own.
#[tokio::test]
async fn a_test_file_left_behind_is_taken_away_by_a_test_that_needs_none() {
    let project = Scratch::new("cross-seed-tidied");
    let data = project.join("library");
    assert!(std::fs::create_dir_all(data.join("torrents")).is_ok());
    let left = data.join(crate::ports::service::CROSS_SEED_TEST_FILE);
    let ctx = on_disk(&project, &data, tool(&accepted()));
    for (held, taken) in [("lemonfiber wrote this", true), ("somebody's own", false)] {
        assert!(std::fs::write(&left, held).is_ok());
        assert_eq!(proved(&ctx).await.proof.state, ProofState::Working);
        assert_eq!(!left.exists(), taken, "{held}");
    }
}

#[tokio::test]
async fn a_link_directory_with_nothing_above_it_gets_no_test_file_and_that_is_said() {
    let project = Scratch::new("cross-seed-no-parent");
    let data = project.join("library");
    assert!(std::fs::create_dir_all(&data).is_ok());
    let deep = answered(&json!({ "link_directory": "/data/none/links", "sources": [] }));
    let mut answering = vec![
        (PATHS, deep),
        (TEST_MATCH, answered(&json!({ "state": "nothing-held" }))),
    ];
    answering.extend(routes(&accepted()));
    let ctx = on_disk(&project, &data, Fake::by_path(answering));

    let (_, why) = unproved(&ctx).await;

    assert!(why.contains("there is no directory /data/none"), "{why}");
    assert!(!data.join("none").exists());
}

/// A search is counted before it is made: where that cannot be kept none is made, and one the
/// run ended in the middle of is waited on as any other.
#[tokio::test]
async fn a_search_is_counted_before_it_is_made() {
    let project = Scratch::new("cross-seed-uncounted");
    let http = tool(&accepted());
    let ctx = machine(&project, http.clone());
    let record = crate::app::targets::beside_env(&ctx, crate::config::paths::CROSS_SEED);
    let record = record.unwrap_or_default();
    assert!(std::fs::write(&record, "{").is_ok());
    crate::automations::tested(&ctx, true).await;
    assert!(!http.asked_for(TEST_MATCH));
    assert!(std::fs::remove_file(&record).is_ok());

    let ctx = ctx.with_http(Fake::handing(move |request| {
        let http = Arc::clone(&http);
        Box::pin(async move {
            if request.url.ends_with(TEST_MATCH) {
                std::future::pending::<()>().await;
            }
            crate::ports::Http::send(http.as_ref(), &request).await
        })
    }));
    let short = std::time::Duration::from_millis(500);
    let cut = tokio::time::timeout(short, crate::automations::tested(&ctx, true)).await;
    assert!(cut.is_err());
    let kept: super::super::Kept =
        super::super::kept::beside(&ctx, crate::config::paths::CROSS_SEED);
    assert_eq!((kept.tries.searched, kept.tries.missed), (1, 1));
}

#[tokio::test]
async fn a_test_while_another_runs_is_left_to_it() {
    let project = Scratch::new("cross-seed-two-tests");
    let http = tool(&accepted());
    let ctx = machine(&project, http.clone());
    let record = crate::app::targets::beside_env(&ctx, crate::config::paths::CROSS_SEED);
    let at = crate::config::held::beside(&record.unwrap_or_default());
    let other = crate::config::held::Hold::tried(&at);
    assert!(other.is_some());
    crate::automations::tested(&ctx, false).await;
    assert!(!http.asked_for(TEST_MATCH));
    drop(other);
    crate::automations::tested(&ctx, false).await;
    assert!(http.asked_for(TEST_MATCH));
}

/// A tool quotes the address it failed on, and the key in it is no part of what is said.
#[tokio::test]
async fn what_a_tool_says_of_a_failure_is_kept_without_the_key_in_it() {
    let address = "http://prowlarr:9696/1/api?t=search&apikey=s3cr3tk3y";
    let refusal = lemonfiber_contract::wire::Refusal::new(
        lemonfiber_contract::wire::Kind::Refused,
        format!("{address} timed out"),
    );
    let failing = Answer::served(
        500,
        lemonfiber_contract::wire::PROBLEM,
        serde_json::to_string(&refusal).unwrap_or_default(),
    );
    let unsearched =
        answered(&json!({ "state": "unsearched", "why": format!("{address} timed out") }));
    for (name, answer) in [
        ("cross-seed-keyed-failure", failing),
        ("cross-seed-keyed-reason", unsearched),
    ] {
        let project = Scratch::new(name);
        let ctx = machine(&project, tool_but(TEST_MATCH, answer));
        let (_, why) = unproved(&ctx).await;
        assert!(!why.contains("s3cr3tk3y"), "{name}: {why}");
        assert!(why.contains("timed out"), "{name}: {why}");
    }
}

#[tokio::test]
async fn what_a_test_could_not_remove_is_said_with_the_command_that_does() {
    use crate::platform::Environment::{LinuxNative, Windows};

    for (name, environment, command) in [
        ("cross-seed-unremoved", LinuxNative, "rm '"),
        (
            "cross-seed-unremoved-windows",
            Windows,
            "Remove-Item -LiteralPath '",
        ),
    ] {
        let project = Scratch::new(name);
        let torrent = json!("lemonfiber-cross-seed-test.txt");
        let mut ctx = machine(&project, empty(answered(&file_matched(&torrent))));
        ctx.environment = environment;
        let ctx = ctx.with_filesystem(Arc::new(Probing {
            keeps: true,
            ..Probing::healthy()
        }));

        let (state, why) = unproved(&ctx).await;

        assert_eq!(state, ProofState::Unproven);
        for said in [
            "is still in the torrent client: lemonfiber stop-seeding 'lemonfiber-cross-seed-test.txt'",
            command,
            "lemonfiber-cross-seed-test.txt'",
        ] {
            assert!(why.contains(said), "{name}: {why}");
        }
    }
}

/// The file matched and linked, and only the torrent of it could not be taken away.
#[tokio::test]
async fn a_test_that_worked_and_left_its_torrent_says_so_and_proves_nothing() {
    let project = Scratch::new("cross-seed-torrent-left");
    let torrent = json!("lemonfiber-cross-seed-test.txt");
    let ctx = machine(&project, empty(answered(&file_matched(&torrent))));
    let ctx = ctx.with_filesystem(Arc::new(Probing::healthy()));

    let (state, why) = unproved(&ctx).await;

    assert_eq!(state, ProofState::Unproven);
    assert!(
        why.starts_with(
            "the torrent lemonfiber-cross-seed-test.txt is still in the torrent client"
        ),
        "{why}"
    );
}

#[tokio::test]
async fn what_the_test_reads_and_cannot_is_unknown_or_unproven_saying_which() {
    let nowhere = answered(&json!({ "link_directory": "/links", "sources": [] }));
    for (name, http, state, said) in [
        (
            "cross-seed-test-unasked",
            tool_but(TEST_MATCH, down()),
            ProofState::Unknown,
            "",
        ),
        (
            "cross-seed-test-no-paths",
            tool_but(PATHS, down()),
            ProofState::Unknown,
            "",
        ),
        (
            "cross-seed-test-unmounted",
            tool_but(PATHS, nowhere),
            ProofState::Unproven,
            "/links is on no mount",
        ),
    ] {
        let project = Scratch::new(name);
        let ctx = machine(&project, http);

        let (came_to, why) = unproved(&ctx).await;

        assert_eq!(came_to, state, "{name}: {why}");
        assert!(why.contains(said), "{name}: {why}");
    }
}

#[tokio::test]
async fn a_test_file_that_cannot_be_made_is_said_and_the_client_is_given_nothing() {
    let project = Scratch::new("cross-seed-unmade");
    let data = project.join("library");
    let taken = data.join(crate::ports::service::CROSS_SEED_TEST_FILE);
    assert!(std::fs::create_dir_all(taken).is_ok());
    let http = empty(answered(&file_matched(&Value::Null)));
    let ctx = on_disk(&project, &data, http.clone());
    let (state, why) = unproved(&ctx).await;
    assert_eq!(state, ProofState::Unproven);
    assert!(why.contains("could not be made at"), "{why}");
    assert!(!http.asked_for(TEST_FILE));
}

#[tokio::test]
async fn a_test_whose_mounts_cannot_be_read_is_unknown_saying_so() {
    let project = Scratch::new("cross-seed-unmounted-proof");
    let ctx = machine(&project, tool(&accepted()));
    let (_, _, fillers) =
        crate::seed::run::read_managed(&ctx).unwrap_or_else(|problem| unreachable!("{problem:?}"));
    let (filler, _) = fillers
        .filling("torrent.crossseed")
        .unwrap_or_else(|| unreachable!("nothing fills torrent.crossseed"));
    let adapter = super::super::asked(&ctx, filler).await;
    assert!(adapter.is_some());
    let mut stopped = ctx.clone();
    stopped.seams.engine = Arc::new(crate::test_support::contracted_engine(&["another"]));

    super::super::proving::prove(
        &stopped,
        filler,
        adapter.as_ref(),
        super::super::For::Operator,
    )
    .await;

    let proof = super::super::proof(&ctx);
    assert_eq!(proof.state, ProofState::Unknown);
    assert!(proof
        .why
        .is_some_and(|why| why.contains("its mounts could not be read")));
}

/// The operations a proof asks a tool, by where each is answered.
const TESTS: [&str; 2] = [TEST_MATCH, TEST_FILE];

#[tokio::test]
async fn a_tool_whose_plugin_declares_no_test_is_asked_none_and_said_not_to_be_testable_yet() {
    for (speaks, testable) in [
        ("torrent.crossseed@1", false),
        ("torrent.crossseed@1.0", false),
        ("torrent.crossseed@1.1", true),
    ] {
        let project = Scratch::new("cross-seed-untestable");
        let http = tool(&accepted());
        let ctx = declaring(
            &project,
            TOOL,
            ("torrent.crossseed", speaks),
            &[(LIBRARY, "/data")],
            http.clone(),
        )
        .with_filesystem(Arc::new(Probing::healthy()));

        crate::automations::tested(&ctx, false).await;

        let proof = super::super::proof(&ctx);
        let asked = http
            .requests()
            .iter()
            .any(|sent| TESTS.iter().any(|test| sent.url.ends_with(test)));
        assert_eq!(asked, testable, "{speaks}");
        if testable {
            assert_eq!(proof.state, ProofState::Working);
        } else {
            assert_eq!(proof.state, ProofState::Unproven);
            assert_eq!(
                proof.why.as_deref(),
                Some(
                    "it cannot be tested: the installed cross-seed does not do this yet, as it \
                     declares no torrent.crossseed@1/test_match. Update cross-seed, then try \
                     again: lemonfiber plugin update cross-seed"
                ),
                "{speaks}"
            );
        }
    }
}
