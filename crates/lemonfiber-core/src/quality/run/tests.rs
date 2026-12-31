use std::path::PathBuf;

use super::{quality, straining, Ctx, QualityAction};
use crate::config::{store, Settings, MEDIA_SERVER_MODE_KEY};
use crate::model::{Disposition, PresetChoice, QualityReport};
use crate::platform::Environment;
use crate::quality::Preset;
use crate::reconfigure::Yes;
use crate::test_support::a_context;

/// A scratch env-file path unique to this process and test, its directory
/// cleared so a run starts from nothing.
fn scratch(name: &str) -> lemonfiber_fixtures::scratch::Scratch {
    lemonfiber_fixtures::scratch::Scratch::unmade(name).within(".env")
}

/// A context whose only wired-up parts are the environment file and platform;
/// the quality handler reaches nothing else.
fn ctx(env: Option<PathBuf>, environment: Environment) -> Ctx {
    a_context()
        .settings(Settings {
            env_file: env,
            ..Settings::default()
        })
        .environment(environment)
        .build()
}

fn set(preset: Preset, media_type: Option<&str>, confirm: bool) -> QualityAction {
    QualityAction::Set {
        preset,
        media_type: media_type.map(ToOwned::to_owned),
        yes: if confirm { Yes::Agreed } else { Yes::Typed },
    }
}

/// `preset` chosen for everything over the web, with `offer` where one is sent back.
fn asked(preset: Preset, offer: Option<String>) -> QualityAction {
    QualityAction::Set {
        preset,
        media_type: None,
        yes: offer.map_or(Yes::Unsaid, Yes::Offer),
    }
}

/// Run a command, taking a defaulted (empty) report where it errored — the
/// error cases assert on the `Err` directly, so a default here fails an
/// assertion rather than hiding a fault.
async fn run(context: &Ctx, action: QualityAction) -> QualityReport {
    quality(context, action).await.ok().unwrap_or_default()
}

/// The global choice — the first row of a report.
fn global(report: &QualityReport) -> PresetChoice {
    report.choices.first().cloned().unwrap_or_default()
}

#[tokio::test]
async fn showing_with_nothing_chosen_offers_the_default() {
    let report = run(&ctx(None, Environment::LinuxNative), QualityAction::Show).await;
    assert_eq!(report.disposition, Disposition::Shown);
    assert_eq!(report.choices.len(), 1);
    let global = global(&report);
    assert_eq!(global.scope, "everything");
    assert_eq!(global.preset, Preset::default_preset().label());
    assert!(!global.means.is_empty());
    assert!(!global.needs_transcoding_here);
}

#[tokio::test]
async fn a_chosen_preset_is_recorded_and_reads_back() {
    let env = scratch("recorded");
    let context = ctx(Some(env.to_path_buf()), Environment::LinuxNative);

    let report = run(&context, set(Preset::HighQuality, None, false)).await;
    assert_eq!(report.disposition, Disposition::Recorded);
    assert_eq!(global(&report).preset, Preset::HighQuality.label());

    // A later show reads the recorded choice rather than the default.
    let shown = run(&context, QualityAction::Show).await;
    assert_eq!(global(&shown).preset, Preset::HighQuality.label());
}

#[tokio::test]
async fn a_per_type_choice_is_recorded_apart_from_the_global() {
    let env = scratch("per-type");
    let context = ctx(Some(env.to_path_buf()), Environment::LinuxNative);

    let report = run(&context, set(Preset::HighQuality, Some("movies"), false)).await;
    assert_eq!(report.disposition, Disposition::Recorded);
    // The global stays the default; movies is set apart.
    assert_eq!(global(&report).scope, "everything");
    assert_eq!(global(&report).preset, Preset::default_preset().label());
    let movies = report
        .choices
        .iter()
        .find(|choice| choice.scope == "movies")
        .map(|choice| choice.preset.as_str());
    assert_eq!(movies, Some(Preset::HighQuality.label()));
}

#[tokio::test]
async fn a_chosen_music_format_is_shown_apart_from_the_resolution_presets() {
    use crate::audio::Format;
    use crate::quality::Selection;
    let env = scratch("music-show");
    let mut selection = Selection::everywhere(Preset::default_preset());
    selection.set_music(Format::HiRes);
    assert!(selection.music_chosen());
    assert_eq!(selection.music(), Format::HiRes);
    let _ = store::write(
        &env.with_file_name("quality.json"),
        &serde_json::to_string(&selection).unwrap_or_default(),
    );

    let report = run(
        &ctx(Some(env.to_path_buf()), Environment::LinuxNative),
        QualityAction::Show,
    )
    .await;
    let music = report.music.unwrap_or_default();
    assert_eq!(music.scope, "music");
    assert_eq!(music.format, Format::HiRes.label());
    assert!(!music.means.is_empty());
    assert!(!music.targets.is_empty());
}

#[tokio::test]
async fn showing_with_no_music_chosen_reports_none() {
    // The default axis stands in for playback, but music is only reported once the
    // operator has actually chosen a format — otherwise it is absent, not defaulted.
    let report = run(&ctx(None, Environment::LinuxNative), QualityAction::Show).await;
    assert!(report.music.is_none());
}

#[tokio::test]
async fn a_transcoding_choice_is_not_recorded_on_a_software_only_host() {
    let env = scratch("held");
    // A media server in Docker on macOS cannot hardware-transcode.
    let _ = store::set(&env, MEDIA_SERVER_MODE_KEY, "docker");
    let context = ctx(Some(env.to_path_buf()), Environment::MacOs);

    let report = run(&context, set(Preset::Maximum, None, false)).await;
    assert_eq!(report.disposition, Disposition::Pending);
    assert!(report.offer.is_none());
    assert!(report
        .proposed
        .is_some_and(|choice| choice.needs_transcoding_here));
    // Pending means not recorded: a show falls back to the default.
    let shown = run(&context, QualityAction::Show).await;
    assert_eq!(global(&shown).preset, Preset::default_preset().label());
}

#[tokio::test]
async fn a_confirmed_transcoding_choice_is_recorded() {
    let env = scratch("confirmed");
    let _ = store::set(&env, MEDIA_SERVER_MODE_KEY, "docker");
    let context = ctx(Some(env.to_path_buf()), Environment::MacOs);

    let report = run(&context, set(Preset::Maximum, None, true)).await;
    assert_eq!(report.disposition, Disposition::Recorded);
    assert!(global(&report).needs_transcoding_here);
}

/// The choice already on record is weighed again, for a surface that shows the
/// caution long after the confirmation is forgotten.
///
/// A per-type exception is the case worth driving: the global preset asks for
/// nothing, and film night still meets the transcode.
#[tokio::test]
async fn a_recorded_choice_that_would_be_transcoded_is_still_strained_afterwards() {
    let env = scratch("straining");
    let _ = store::set(&env, MEDIA_SERVER_MODE_KEY, "docker");
    let context = ctx(Some(env.to_path_buf()), Environment::MacOs);
    assert!(
        straining(&context).is_none(),
        "nothing is chosen yet, so nothing is strained"
    );

    let recorded = run(&context, set(Preset::Maximum, Some("movies"), true)).await;
    assert_eq!(recorded.disposition, Disposition::Recorded);

    assert_eq!(
        straining(&context).map(|warning| warning.preset),
        Some(Preset::Maximum),
        "the most demanding preset in force is what playback meets"
    );
}

/// A host that reaches its encoder is strained by nothing, whatever is chosen.
#[tokio::test]
async fn a_host_that_transcodes_in_hardware_is_never_strained() {
    let env = scratch("unstrained");
    let _ = store::set(&env, MEDIA_SERVER_MODE_KEY, "docker");
    let context = ctx(Some(env.to_path_buf()), Environment::LinuxNative);

    let recorded = run(&context, set(Preset::Maximum, None, false)).await;
    assert_eq!(recorded.disposition, Disposition::Recorded);
    assert!(straining(&context).is_none());
}

/// A machine with nothing configured is answered rather than refused.
#[tokio::test]
async fn a_machine_with_no_choice_and_no_stack_is_strained_by_nothing() {
    assert!(straining(&ctx(None, Environment::MacOs)).is_none());
}

#[tokio::test]
async fn a_native_media_server_lets_a_transcoding_choice_through_unheld() {
    let env = scratch("native");
    let _ = store::set(&env, MEDIA_SERVER_MODE_KEY, "native");
    let context = ctx(Some(env.to_path_buf()), Environment::MacOs);

    let report = run(&context, set(Preset::Maximum, None, false)).await;
    assert_eq!(report.disposition, Disposition::Recorded);
    assert!(!global(&report).needs_transcoding_here);
}

#[tokio::test]
async fn a_rehearsed_set_reports_what_it_would_do_and_writes_nothing() {
    let env = scratch("rehearsed");
    let context = ctx(Some(env.to_path_buf()), Environment::LinuxNative).rehearsing();

    let report = run(&context, set(Preset::SpaceSaving, None, false)).await;
    assert_eq!(report.disposition, Disposition::Rehearsed);
    // Nothing was written: a real show sees the default.
    let shown = run(
        &ctx(Some(env.to_path_buf()), Environment::LinuxNative),
        QualityAction::Show,
    )
    .await;
    assert_eq!(global(&shown).preset, Preset::default_preset().label());
}

#[tokio::test]
async fn an_unparsable_choice_is_surfaced_and_never_overwritten() {
    let env = scratch("corrupt");
    // A present-but-corrupt quality.json: not a first run, and not a value to
    // guess past.
    let corrupt = env.with_file_name("quality.json");
    let _ = store::write(&corrupt, "this is not json");
    let context = ctx(Some(env.to_path_buf()), Environment::LinuxNative);

    // Both showing and setting refuse rather than reading it as the default.
    assert!(quality(&context, QualityAction::Show).await.is_err());
    assert!(quality(&context, set(Preset::Maximum, None, true))
        .await
        .is_err());
    // The corrupt file is left exactly as it was — a set did not overwrite it.
    let after = std::fs::read_to_string(&corrupt).unwrap_or_default();
    assert_eq!(after, "this is not json");
}

#[tokio::test]
async fn a_choice_file_that_cannot_be_read_is_surfaced() {
    // A directory where the file should be: reading it fails with something
    // other than "not found", which must be surfaced, not read as a first run.
    let env = scratch("unreadable");
    let as_dir = env.with_file_name("quality.json");
    let _ = std::fs::create_dir_all(&as_dir);

    assert!(quality(
        &ctx(Some(env.to_path_buf()), Environment::LinuxNative),
        QualityAction::Show
    )
    .await
    .is_err());
}

#[tokio::test]
async fn the_projection_reads_the_recorded_choice() {
    let env = scratch("projection-recorded");
    let context = ctx(Some(env.to_path_buf()), Environment::LinuxNative);
    let _ = quality(&context, set(Preset::Maximum, None, true)).await;
    assert_eq!(super::most_demanding_or_default(&context), Preset::Maximum);
}

#[tokio::test]
async fn the_projection_falls_back_to_the_default_on_an_unreadable_choice() {
    // A corrupt choice must not fail a diagnostic run: the projection quietly
    // uses the default rather than surfacing, since it writes nothing.
    let env = scratch("projection-corrupt");
    let _ = store::write(&env.with_file_name("quality.json"), "not json");
    let context = ctx(Some(env.to_path_buf()), Environment::LinuxNative);
    assert_eq!(
        super::most_demanding_or_default(&context),
        Preset::default_preset()
    );
}

#[tokio::test]
async fn a_set_with_nowhere_to_record_is_refused() {
    let refused = quality(
        &ctx(None, Environment::LinuxNative),
        set(Preset::Balanced, None, false),
    )
    .await;
    assert!(refused.is_err(), "a set with no config path cannot record");
}

#[cfg(unix)]
#[tokio::test]
async fn a_set_that_cannot_be_written_is_reported() {
    use std::os::unix::fs::PermissionsExt as _;

    // A directory that can be read (so an absent choice loads as the default)
    // but not written (so recording the choice fails). The write is surfaced,
    // not swallowed — this is the operator's explicit action.
    let dir = lemonfiber_fixtures::scratch::Scratch::named("quality-ro");
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o500));

    let refused = quality(
        &ctx(Some(dir.join(".env")), Environment::LinuxNative),
        set(Preset::Balanced, None, false),
    )
    .await;
    assert!(refused.is_err(), "an unwritable location is reported");

    let _ = std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700));
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn reapply_on_an_external_stack_changes_nothing() {
    // An external stack is the operator's; there is nothing lemonfiber wrote to
    // re-assert, so a reapply reports itself and touches nothing.
    let report = run(&ctx(None, Environment::LinuxNative), QualityAction::Reapply).await;
    assert_eq!(report.disposition, Disposition::Reapplied);
    assert!(!report.customised);
}

#[tokio::test]
async fn a_rehearsed_reapply_reports_it_would_reapply() {
    let context = ctx(None, Environment::LinuxNative).rehearsing();
    let report = run(&context, QualityAction::Reapply).await;
    assert_eq!(report.disposition, Disposition::WouldReapply);
}

#[tokio::test]
async fn an_explained_release_is_answered_beside_the_choice() {
    let report = run(
        &ctx(None, Environment::LinuxNative),
        QualityAction::Explain {
            kind: crate::ports::media::Kind::Tv,
            release: "Show.S01E01.1080p.WEB-DL".to_owned(),
        },
    )
    .await;
    assert_eq!(report.disposition, Disposition::Shown);
    assert!(report.explained.is_some());
}

#[tokio::test]
async fn a_rehearsed_sync_on_a_managed_stack_answers_each_curator_the_sync_holds() {
    let managed = crate::test_support::syncing::machine(
        "run-rehearsed-sync",
        lemonfiber_fixtures::http::Fake::by_path(Vec::new()),
        true,
    );
    let report = quality(&managed, QualityAction::Sync).await;
    assert_eq!(
        report
            .map(|report| (report.disposition, report.sync.is_empty()))
            .ok(),
        Some((Disposition::WouldSync, false))
    );
}

#[tokio::test]
async fn every_answer_offers_the_presets_formats_and_media_types_the_command_takes() {
    let report = run(&ctx(None, Environment::LinuxNative), QualityAction::Show).await;

    assert_eq!(
        report.offered.presets,
        ["space-saving", "balanced", "high-quality", "maximum"]
    );
    assert_eq!(report.offered.formats, ["compact", "lossless", "hi-res"]);
    assert_eq!(report.offered.media_types, ["tv", "movies", "music"]);
}

#[tokio::test]
async fn only_an_answer_to_a_choice_says_it_shapes_future_acquisitions_alone() {
    let env = scratch("changes");
    let context = ctx(Some(env.to_path_buf()), Environment::LinuxNative);

    let chosen = run(&context, set(Preset::Balanced, None, false)).await;
    let shown = run(&context, QualityAction::Show).await;

    assert_eq!(chosen.changes.as_deref(), Some(super::CHANGES));
    assert!(super::CHANGES.contains("from now on"));
    assert!(super::CHANGES.contains("Nothing already in the library changes"));
    assert_eq!(shown.changes, None);
}

#[tokio::test]
async fn a_sync_whose_record_of_plugins_cannot_be_read_reconciles_nothing_and_a_rehearsed_one_would_sync(
) {
    let env = scratch("sync-unreadable-plugins");
    let context = ctx(Some(env.to_path_buf()), Environment::LinuxNative);
    let register = crate::app::plugins::kept_at(&context).unwrap_or_default();
    let _ = std::fs::create_dir_all(register.parent().unwrap_or(&register));
    let _ = std::fs::write(&register, "not a register");

    let synced = run(&context, QualityAction::Sync).await;
    let rehearsed = run(&context.clone().rehearsing(), QualityAction::Sync).await;

    assert!(crate::seed::run::managed(&context).is_none());
    assert_eq!(synced.disposition, Disposition::Synced);
    assert!(synced.sync.is_empty());
    assert_eq!(rehearsed.disposition, Disposition::WouldSync);
    assert!(rehearsed.sync.is_empty());
}

/// Every preset asked for without a yes is reviewed beside the choice on record and records
/// nothing, and is recorded once the offer its review carried is sent back, one this host
/// would transcode in software too.
#[tokio::test]
async fn every_preset_is_recorded_once_the_offer_of_its_review_is_sent_back() {
    for preset in Preset::ALL {
        let env = scratch(&format!("offered-{}", preset.label()));
        let _ = store::set(&env, MEDIA_SERVER_MODE_KEY, "docker");
        let context = ctx(Some(env.to_path_buf()), Environment::MacOs);
        let record = env.with_file_name(crate::config::paths::QUALITY);
        let settings = std::fs::read(&env).ok();
        let untouched = || !record.exists() && std::fs::read(&env).ok() == settings;

        let mut offer = None;
        for sent in [None, Some("00000000".to_owned())] {
            let reviewed = run(&context, asked(preset, sent)).await;
            assert_eq!(reviewed.disposition, Disposition::Pending, "{preset:?}");
            assert!(reviewed.offer.is_some(), "{preset:?}");
            assert_eq!(global(&reviewed).preset, Preset::default_preset().label());
            let proposed = reviewed.proposed.map(|choice| choice.preset);
            assert_eq!(proposed.as_deref(), Some(preset.label()));
            assert!(untouched(), "{preset:?}");
            offer = reviewed.offer;
        }
        let rehearsing = context.clone().rehearsing();
        let rehearsed = run(&rehearsing, asked(preset, offer.clone())).await;
        assert_eq!(rehearsed.disposition, Disposition::Pending, "{preset:?}");
        assert_eq!(rehearsed.offer, offer, "{preset:?}");
        assert!(untouched(), "{preset:?}");

        let recorded = run(&context, asked(preset, offer)).await;
        assert_eq!(recorded.disposition, Disposition::Recorded, "{preset:?}");
        assert!(recorded.offer.is_none() && recorded.proposed.is_none());
        let shown = run(&context, QualityAction::Show).await;
        assert_eq!(global(&shown).preset, preset.label());

        let same = run(&context, asked(preset, None)).await;
        assert_eq!(same.disposition, Disposition::Unchanged, "{preset:?}");
        assert_eq!(same.offer, None, "{preset:?}");
    }
}

/// An offer names the choice it replaces: once another is recorded, it agrees to nothing.
#[tokio::test]
async fn an_offer_read_before_another_choice_records_nothing() {
    let env = scratch("offered-late");
    let context = ctx(Some(env.to_path_buf()), Environment::LinuxNative);
    let offer = run(&context, asked(Preset::Maximum, None)).await.offer;
    assert!(offer.is_some());
    let between = run(&context, set(Preset::SpaceSaving, Some("tv"), false)).await;
    assert_eq!(between.disposition, Disposition::Recorded);

    let late = run(&context, asked(Preset::Maximum, offer.clone())).await;

    assert_eq!(late.disposition, Disposition::Pending);
    assert_ne!(late.offer, offer);
}

/// A choice this host would transcode in software is asked about where somebody is at a
/// terminal, once: a yes records it, and anything else records nothing.
#[tokio::test]
async fn a_transcoding_choice_is_asked_about_where_somebody_can_answer() {
    for (answer, disposition) in [
        ("y", Disposition::Recorded),
        ("no", Disposition::Pending),
        ("", Disposition::Pending),
    ] {
        let env = scratch(&format!("asked-{answer}"));
        let _ = store::set(&env, MEDIA_SERVER_MODE_KEY, "docker");
        let typing = lemonfiber_fixtures::typing::Typing::answering(answer);
        let context = ctx(Some(env.to_path_buf()), Environment::MacOs).with_asking(typing.clone());

        let report = run(&context, set(Preset::Maximum, None, false)).await;

        assert_eq!(report.disposition, disposition, "{answer:?}");
        assert_eq!(typing.asked().len(), 1, "{answer:?}");
        let recorded = env.with_file_name(crate::config::paths::QUALITY).exists();
        assert_eq!(recorded, disposition == Disposition::Recorded, "{answer:?}");

        let _ = run(&context, set(Preset::Balanced, None, false)).await;
        let _ = run(&context, asked(Preset::Maximum, None)).await;
        assert_eq!(typing.asked().len(), 1, "nothing else is asked about");
    }
}
