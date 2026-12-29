use crate::app::Ctx;
use crate::config::credentials::{Ordinals, ORDINALS_KEY};
use crate::config::store;
use crate::journal::Kind;
use crate::test_support::{a_context, env_without_password};

/// Two services of the stack this build ships that provide one capability.
const ALIKE: [&str; 2] = ["nzbhydra2", "prowlarr"];

/// The capability they provide.
const SHARED: &str = "indexer.search";

/// A machine with the stack this build ships, its environment file holding `pairs`.
fn holding(name: &str, pairs: &[(&str, &str)]) -> Ctx {
    let env = env_without_password(&format!("numbering-{name}"));
    for (key, value) in pairs {
        assert!(store::set(&env, key, value).is_ok());
    }
    a_context()
        .settings(crate::config::Settings {
            env_file: Some(env.to_path_buf()),
            stack_dir: Some(env.with_file_name("data").join("stack")),
            ..crate::config::Settings::default()
        })
        .holding(env)
        .build()
}

/// The ordinals recorded on the machine of `ctx`, as they are written.
fn recorded(ctx: &Ctx) -> Option<String> {
    ctx.settings
        .env_file
        .as_deref()
        .and_then(|env| store::read(env).ok())
        .and_then(|file| file.get(ORDINALS_KEY).map(str::to_owned))
}

/// The ordinal each of [`ALIKE`] is recorded with on the machine of `ctx`.
fn alike(ctx: &Ctx) -> [Option<u32>; 2] {
    let ordinals = Ordinals::read(recorded(ctx).as_deref());
    ALIKE.map(|one| ordinals.of(one, SHARED))
}

/// Each value the journal of `ctx` says the ordinals held before a change of them.
fn before(ctx: &Ctx) -> Vec<Option<String>> {
    crate::app::targets::layout(ctx)
        .and_then(|paths| crate::app::recover::journal_at(&paths.journal()).ok())
        .map(|journal| {
            journal
                .changes()
                .iter()
                .filter_map(|change| match &change.kind {
                    Kind::Set { key, previous, .. } if key == ORDINALS_KEY => {
                        Some(previous.clone())
                    }
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn every_service_is_numbered_the_first_time_and_once_in_the_order_the_stack_gives() {
    let ctx = holding("once", &[]);

    assert!(super::numbered(&ctx).is_ok());

    let first = recorded(&ctx);
    let ordinals = Ordinals::read(first.as_deref());
    for one in ["sonarr", "radarr"] {
        assert_eq!(ordinals.of(one, "library.curate"), Some(1), "{first:?}");
    }
    assert_eq!(alike(&ctx), [Some(1), Some(2)], "{first:?}");
    assert_eq!(before(&ctx), [None]);

    assert!(super::numbered(&ctx).is_ok());

    assert_eq!(recorded(&ctx), first);
    assert_eq!(before(&ctx), [None], "nothing is journalled twice");
    let again = holding("once-more", &[]);
    assert!(super::numbered(&again).is_ok());
    assert_eq!(
        recorded(&again),
        first,
        "another machine numbers them alike"
    );
}

#[test]
fn a_service_that_comes_later_leaves_the_plain_name_to_the_one_before_it() {
    for (first, wanted) in [
        ("nzbhydra2", [Some(1), Some(2)]),
        ("prowlarr", [Some(2), Some(1)]),
    ] {
        let ctx = holding(
            &format!("later-{first}"),
            &[(ORDINALS_KEY, &format!("{first}@{SHARED}=1"))],
        );

        assert!(super::numbered(&ctx).is_ok());

        assert_eq!(alike(&ctx), wanted, "{:?}", recorded(&ctx));
    }
}

#[test]
fn the_number_of_a_service_that_left_is_kept_for_it() {
    let ctx = holding("left", &[(ORDINALS_KEY, &format!("jackett@{SHARED}=1"))]);

    assert!(super::numbered(&ctx).is_ok());

    assert_eq!(alike(&ctx), [Some(2), Some(3)], "{:?}", recorded(&ctx));
    let ordinals = Ordinals::read(recorded(&ctx).as_deref());
    assert_eq!(ordinals.of("jackett", SHARED), Some(1));
}

/// An undo puts back what the ordinals held before a change of them, and a restore what
/// they held when the backup was made.
#[test]
fn a_number_taken_back_by_an_undo_or_a_restore_is_given_to_the_same_service_again() {
    let ctx = holding(
        "taken-back",
        &[(ORDINALS_KEY, &format!("prowlarr@{SHARED}=1"))],
    );
    let env = ctx.settings.env_file.clone().unwrap_or_default();
    let backed_up = std::fs::read(&env).unwrap_or_default();
    assert!(super::numbered(&ctx).is_ok());
    let numbered = recorded(&ctx);
    assert_eq!(alike(&ctx), [Some(2), Some(1)], "{numbered:?}");

    let undone = before(&ctx).pop().flatten().unwrap_or_default();
    assert!(store::set(&env, ORDINALS_KEY, &undone).is_ok());
    assert_eq!(alike(&ctx), [None, Some(1)]);
    assert!(super::numbered(&ctx).is_ok());
    assert_eq!(recorded(&ctx), numbered, "after an undo");

    assert!(std::fs::write(&env, backed_up).is_ok());
    assert!(super::numbered(&ctx).is_ok());
    assert_eq!(recorded(&ctx), numbered, "after a restore");
}

#[test]
fn a_rehearsal_a_machine_not_set_up_and_one_with_nowhere_to_journal_record_nothing() {
    let rehearsed = holding("rehearsed", &[]).rehearsing();
    assert!(super::numbered(&rehearsed).is_ok());
    assert_eq!(recorded(&rehearsed), None);

    assert!(super::numbered(&a_context().build()).is_ok());

    let env = env_without_password("numbering-nowhere");
    let nowhere = a_context()
        .settings(crate::config::Settings {
            env_file: Some(env.to_path_buf()),
            ..crate::config::Settings::default()
        })
        .holding(env)
        .build();
    assert!(super::numbered(&nowhere).is_ok());
    assert_eq!(recorded(&nowhere), None);
}

#[tokio::test]
async fn an_ordinal_the_journal_will_not_take_is_not_recorded_and_that_is_said() {
    let heard = std::sync::Arc::new(lemonfiber_fixtures::heard::Heard::default());
    let ctx = holding("unjournalled", &[]).with_narrator(heard.clone());
    let journal = crate::app::targets::layout(&ctx).map(|paths| paths.journal());
    assert!(journal.is_some_and(|at| std::fs::create_dir_all(at).is_ok()));

    crate::settings::filing::everything(&ctx).await;

    assert_eq!(recorded(&ctx), None);
    let said = heard.said();
    assert!(
        said.iter()
            .any(|line| line.contains("keeps the plain name")),
        "{said:?}"
    );
}
