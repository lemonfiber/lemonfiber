//! What a start at boot leaves out or as it was, and who is told.

use super::*;

/// A boot with a part waiting for its install, on an engine whose host's addresses are not
/// known, leaves out the service declaring egress that no egress can be written for, says
/// why, and starts the rest.
#[tokio::test]
async fn a_boot_with_a_part_waiting_leaves_out_a_service_held_back_and_starts_the_rest() {
    let ran: Vec<&str> = LIBRARY
        .into_iter()
        .filter(|service| *service != "jellyfin")
        .collect();
    let (settings, dir) = settings_with_a_stack("held-back-waiting");
    let ctx = ctx_answering(
        settings,
        plugged_in(1_000),
        Arc::new(Reporting::holding(
            &ran,
            Lifecycle::Running,
            Health::Healthy,
        )),
        spoke(""),
    )
    .with_program(lemonfiber_fixtures::proving::Proving::commanded(
        vec![(
            crate::app::project::FENCE_PROBED,
            lemonfiber_fixtures::proving::Proving::exited(0, crate::fence::HOLDS),
        )],
        Err(crate::ports::program::Unran::Unreachable {
            reason: "no engine in a test".to_owned(),
        }),
    ))
    .holding(dir);
    asked_for_the_library(&ctx);

    let outcome = run(&ctx).await;

    let report = outcome.as_ref().ok();
    assert!(
        report.is_some_and(|one| one.unegressed.iter().any(|why| why.starts_with("seerr "))),
        "{outcome:?}"
    );
    assert!(
        report.is_some_and(|one| !one.command.iter().any(|word| word == "seerr")
            && one.command.iter().any(|word| word == "navidrome")),
        "{outcome:?}"
    );
}

/// A boot where every service the forms hold waits for its install starts nothing, and
/// says for the next interaction which parts wait and that `up` offers them.
#[tokio::test]
async fn a_boot_whose_every_service_waits_for_its_install_starts_nothing() {
    let (settings, dir) = settings_with_a_stack("all-waiting");
    let ctx = ctx_answering(settings, plugged_in(1_000), awake(), spoke("")).holding(dir);
    asked_for_the_library(&ctx);

    let outcome = run(&ctx).await;

    assert!(
        outcome
            .as_ref()
            .is_ok_and(|report| report.command.is_empty() && report.offer.is_some()),
        "{outcome:?}"
    );
    let waits = waiting(&outcome);
    assert!(
        LIBRARY
            .iter()
            .all(|service| waits.iter().any(|one| one == service)),
        "{waits:?}"
    );
    let said = held(&outcome);
    assert!(
        said.as_deref()
            .is_some_and(|said| said.ends_with("waits for its install from this build")),
        "{said:?}"
    );
    let filed = standing(&ctx);
    assert!(
        filed
            .as_deref()
            .is_some_and(|said| said.contains("jellyfin")
                && said.ends_with("lemonfiber up offers the install")),
        "{filed:?}"
    );
}

/// A boot where one part waits for its install starts everything else, leaves that part
/// out of the start, and says for the next interaction that it waits and how to answer it.
#[tokio::test]
async fn a_boot_starts_the_rest_and_says_which_part_waits_for_its_install() {
    let ran: Vec<&str> = LIBRARY
        .into_iter()
        .filter(|service| *service != "jellyfin")
        .collect();
    let (settings, dir) = settings_with_a_stack("one-waiting");
    let ctx = ctx_answering(
        settings,
        plugged_in(1_000),
        Arc::new(Reporting::holding(
            &ran,
            Lifecycle::Running,
            Health::Healthy,
        )),
        spoke(""),
    )
    .holding(dir);
    asked_for_the_library(&ctx);

    let outcome = run(&ctx).await;

    assert_eq!(waiting(&outcome), ["jellyfin"], "{outcome:?}");
    let command = outcome
        .as_ref()
        .map(|report| report.command.clone())
        .unwrap_or_default();
    assert!(
        command.iter().any(|word| word == "navidrome")
            && !command.iter().any(|word| word == "jellyfin"),
        "{command:?}"
    );
    assert!(outcome.as_ref().is_ok_and(|report| report.offer.is_some()));
    let filed = standing(&ctx);
    assert!(
        filed
            .as_deref()
            .is_some_and(|said| said.starts_with("jellyfin waits for its install")),
        "{filed:?}"
    );
}

/// What a boot says waits names the offer `lemonfiber up` gives, and where no offer
/// stands, that it says why instead.
#[test]
fn what_waits_says_what_an_up_will_answer() {
    let mut report = super::super::nothing_started("it waits");
    report.installing = vec![crate::app::InstallOffered {
        plugin: "jellyfin".to_owned(),
        offer: None,
        why: Some("its tree could not be written".to_owned()),
        taking: Vec::new(),
        approvals: Vec::new(),
    }];
    assert!(super::super::waits(&report).ends_with("lemonfiber up says why it could not be read"));
    report.offer = Some("the-offer".to_owned());
    assert!(super::super::waits(&report).ends_with("lemonfiber up offers the install"));
}

/// A start with nothing but what waits says what each waits for.
#[test]
fn a_start_whose_every_part_waits_names_each() {
    let said = super::super::all_waits(None, &["kiosk".to_owned(), "kiosk-adapter".to_owned()]);

    assert_eq!(
        said,
        "an update that was cut off holds back kiosk, kiosk-adapter"
    );
}

/// Nobody reads the answer of a start at boot, so status and the doctor name what it refused
/// afterwards, though the service runs.
#[tokio::test]
async fn what_a_boot_leaves_as_it_was_is_named_afterwards() {
    let (settings, dir) = settings_with_a_stack("boot-refused");
    let mut ctx = ctx_answering(
        settings,
        plugged_in(1_000),
        holding_the_library(),
        spoke(""),
    )
    .holding(dir);
    ctx.seams.engine_volumes = lemonfiber_fixtures::volumed::Volumed::silent();
    asked_for_the_library(&ctx);

    let outcome = run(&ctx).await;

    let refused = |left: &[crate::model::LeftOut]| {
        left.iter()
            .any(|one| one.service == "navidrome" && one.runs_on)
    };
    assert!(
        outcome
            .as_ref()
            .is_ok_and(|report| refused(&report.carried_over.left_out)),
        "{outcome:?}"
    );
    let status = crate::app::engine::status(&ctx, &[]).await;
    assert!(
        status
            .as_ref()
            .is_ok_and(|report| refused(&report.left_out)),
        "{status:?}"
    );
    let manifest = ctx.stack.checked_manifest(ctx.today());
    assert!(manifest.is_ok(), "the stack is read");
    if let Ok(manifest) = manifest {
        let holding = Arc::new(crate::settings::run::HeldBack::of(&ctx, &manifest));
        let check = crate::doctor::left_out::LeftOutCheck::new(ctx.clone(), holding);
        let found = format!("{:?}", crate::doctor::Check::run(&check).await);
        assert!(
            found.contains("navidrome stays as it was, and what changed for it is not in"),
            "{found}"
        );
    }
}
