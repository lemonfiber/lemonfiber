use lemonfiber_fixtures::scratch::Scratch;

use super::*;
use crate::config::paths::SETTINGS;
use crate::config::Settings;

/// A machine whose settings file holds `settings`, where it is given.
fn machine(name: &str, settings: Option<&str>) -> Ctx {
    let project = Scratch::named(name);
    let env = project.join(".env");
    let _ = std::fs::create_dir_all(&*project);
    let _ = std::fs::write(&env, "");
    if let Some(settings) = settings {
        let _ = std::fs::write(env.with_file_name(SETTINGS), settings);
    }
    crate::test_support::a_context()
        .holding(project)
        .settings(Settings {
            env_file: Some(env),
            ..Settings::default()
        })
        .build()
}

/// The settings file recording `values`.
fn recording(name: &str, values: &[(&str, &str)]) -> Ctx {
    let ctx = machine(name, None);
    let at = ctx.settings.env_file.clone().unwrap_or_default();
    let values = values.iter().map(|(name, value)| (*name, Some(*value)));
    let kept = crate::settings::store::recorded(&at.with_file_name(SETTINGS), &values.collect());
    assert!(kept.is_ok());
    ctx
}

#[tokio::test]
async fn settings_that_read_pass_and_each_that_does_not_is_named_with_what_is_done_meanwhile() {
    for ctx in [
        machine("unread-none", None),
        recording(
            "unread-read",
            &[(MEMBER_HISTORY, "off"), (CROSS_SEED_EXCLUDED, "A Source")],
        ),
    ] {
        assert_eq!(verdict(&ctx), Verdict::Pass { note: None });
    }
    let bad = recording(
        "unread-bad",
        &[
            (MEMBER_HISTORY, "maybe"),
            (CROSS_SEED_EXCLUDED, "A Source,"),
        ],
    );
    let damaged = machine("unread-damaged", Some("{"));
    for ctx in [bad, damaged] {
        let findings = UnreadSettingsCheck::new(ctx).run().await;
        let [finding] = findings.as_slice() else {
            unreachable!("{findings:?}")
        };
        assert_eq!(finding.check, CHECK);
        assert!(
            matches!(&finding.verdict, Verdict::Warn(problem)
                if problem.summary.contains(MEMBER_HISTORY)
                    && problem.summary.contains(CROSS_SEED_EXCLUDED)
                    && problem.meaning.contains("counts as off")
                    && problem.meaning.contains("No indexer is handed")),
            "{finding:?}"
        );
    }
}
