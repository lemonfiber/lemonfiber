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
async fn a_directory_that_resolves_nowhere_is_linked_under_its_own_name() {
    let project = Scratch::new("cross-seed-unresolved");
    let filesystem = Probing {
        resolves: Err(crate::ports::filesystem::Fault::new("permission denied")),
        ..Probing::healthy()
    };
    let ctx = machine(&project, tool(&accepted())).with_filesystem(Arc::new(filesystem));

    assert_eq!(proved(&ctx).await.proof.state, ProofState::Working);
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
        "half",
    );
    let ctx = on_disk(
        &project,
        &data,
        empty(answered(&file_matched(&Value::Null))),
    );

    assert_eq!(proved(&ctx).await.proof.state, ProofState::Working);
}

#[tokio::test]
async fn what_a_test_could_not_remove_is_said_with_the_command_that_does() {
    use crate::platform::Environment::{LinuxNative, Windows};

    for (name, environment, command) in [
        ("cross-seed-unremoved", LinuxNative, "rm '"),
        ("cross-seed-unremoved-windows", Windows, "Remove-Item '"),
    ] {
        let project = Scratch::new(name);
        let torrent = json!("lemonfiber-cross-seed-test.txt");
        let mut ctx = machine(&project, empty(answered(&file_matched(&torrent))));
        ctx.environment = environment;

        let (state, why) = unproved(&ctx).await;

        assert_eq!(state, ProofState::Unproven);
        for said in [
            "is still in the torrent client: lemonfiber stop-seeding lemonfiber-cross-seed-test.txt",
            command,
            "lemonfiber-cross-seed-test.txt'",
        ] {
            assert!(why.contains(said), "{name}: {why}");
        }
    }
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
