use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use lemonfiber_contract::adapter::{UPSTREAM_FILE, UPSTREAM_PASSWORD};
use lemonfiber_fixtures::http::{Answer, Fake};

use super::{forgotten, is_any_pending, pending, promoted, settle, settled};
use crate::app::credentials::OPERATION;
use crate::app::targets::{record_secret, recorded_secret, service_config_dir, MediaServer};
use crate::app::Ctx;
use crate::config;
use crate::test_support::{a_contracted_media_server, contracted_context, MEDIA_ADAPTER};

mod returning;

/// What a settled replacement left: the password under the server's setting, what was
/// still pending, and the credential the adapter reads its upstream's from.
struct Settled {
    recorded: Option<String>,
    left_pending: Option<String>,
    handed: BTreeMap<String, String>,
}

/// Settle a replacement left pending for a contracted media server, its adapter
/// answering each sign-in in turn.
async fn settled_over_its_contract(name: &str, signs_in: Vec<Answer>) -> Settled {
    let (ctx, server, project, _) = left_part_way(name, Some("in-force"), signs_in);

    settle(&ctx, &server).await;

    let upstream = service_config_dir(&project, MEDIA_ADAPTER).join(UPSTREAM_FILE);
    Settled {
        recorded: recorded_secret(&ctx, &server.setting),
        left_pending: recorded_secret(&ctx, &pending(&server.setting)),
        handed: std::fs::read(&upstream)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default(),
    }
}

/// A contracted media server for which a run that stopped part-way left a replacement
/// pending, beside `in_force` where one is, its adapter answering each sign-in in turn:
/// the context, the server, the stack's directory, and what was asked.
fn left_part_way(
    name: &str,
    in_force: Option<&str>,
    signs_in: Vec<Answer>,
) -> (Ctx, MediaServer, PathBuf, Arc<Fake>) {
    let env = crate::test_support::env_without_password(name);
    let project = env
        .parent()
        .unwrap_or(std::path::Path::new("."))
        .join("stack");
    let asking = Fake::by_path_in_turn(vec![("identity.source/v1/whoever", signs_in)]);
    let ctx = contracted_context(&project, MEDIA_ADAPTER, true)
        .settings(config::Settings {
            env_file: Some(env.to_path_buf()),
            stack_dir: Some(project.clone()),
            ..config::Settings::default()
        })
        .holding(env)
        .build()
        .with_http(asking.clone());
    let server = crate::test_support::stack()
        .manifest()
        .ok()
        .and_then(|manifest| {
            MediaServer::of(&crate::wiring::Fillers::of(
                &manifest,
                &[a_contracted_media_server(Some("upstream"))],
                &crate::wiring::Chosen::read(Some("identity.source=media-adapter")),
                Some(&project),
            ))
        });
    let Some(server) = server else {
        unreachable!("the contracted media server fills the identity source");
    };
    if let Some(in_force) = in_force {
        let _ = record_secret(&ctx, &server.setting, in_force, OPERATION);
    }
    let _ = record_secret(&ctx, &pending(&server.setting), "replacement", OPERATION);
    (ctx, server, project, asking)
}

/// A replacement for a server nothing is recorded in force for, as a first run cut off
/// before it was seen to finish leaves one, is asked about alone and moved into place.
#[tokio::test]
async fn a_first_run_cut_off_after_the_server_took_its_password_is_settled_with_it() {
    let (ctx, server, _, asked) = left_part_way(
        "pending-first-run",
        None,
        vec![Answer::reply(200, r#"{"id":"admin","token":"granted"}"#)],
    );

    settle(&ctx, &server).await;

    assert_eq!(
        recorded_secret(&ctx, &server.setting).as_deref(),
        Some("replacement")
    );
    assert_eq!(recorded_secret(&ctx, &pending(&server.setting)), None);
    assert_eq!(asked.requests().len(), 1, "{:?}", asked.requests());
}

/// A run cut off after the replacement was moved into place and before its pending copy
/// went leaves one password under both names, and settles to it.
#[tokio::test]
async fn a_move_cut_off_before_the_pending_copy_went_is_settled_with_the_one_in_place() {
    let (ctx, server, _, _) = left_part_way(
        "pending-both-names",
        Some("replacement"),
        vec![Answer::reply(200, r#"{"id":"admin","token":"granted"}"#)],
    );

    settle(&ctx, &server).await;

    assert_eq!(
        recorded_secret(&ctx, &server.setting).as_deref(),
        Some("replacement")
    );
    assert_eq!(recorded_secret(&ctx, &pending(&server.setting)), None);
}

/// **A server that takes neither is not asked again at every command.** One that counts
/// wrong passwords would lock its administrator out over it. Both stay, and are asked
/// about again once either is recorded anew.
#[tokio::test]
async fn a_server_that_takes_neither_is_asked_again_only_once_either_is_recorded_anew() {
    for anew in [None, Some("in-force"), Some("replacement")] {
        let (mut ctx, server, _, asked) = left_part_way(
            &format!("pending-neither-{}", anew.unwrap_or("nothing")),
            Some("in-force"),
            vec![Answer::reply(200, "null")],
        );
        for _ in 0..3 {
            settle(&ctx, &server).await;
        }
        assert_eq!(
            asked.requests().len(),
            2,
            "{anew:?}: {:?}",
            asked.requests()
        );
        assert!(super::is_refused(&ctx, &server.setting), "{anew:?}");
        assert_eq!(
            recorded_secret(&ctx, &server.setting).as_deref(),
            Some("in-force")
        );
        assert_eq!(
            recorded_secret(&ctx, &pending(&server.setting)).as_deref(),
            Some("replacement")
        );
        let Some(anew) = anew else {
            continue;
        };
        ctx.seams.clock = lemonfiber_fixtures::ports::Stopped::into_today(60);
        let named = if anew == "in-force" {
            server.setting.clone()
        } else {
            pending(&server.setting)
        };
        let _ = record_secret(&ctx, &named, anew, OPERATION);

        settle(&ctx, &server).await;

        assert_eq!(asked.requests().len(), 4, "{anew}: {:?}", asked.requests());
    }
}

/// **A server that refused both while it had locked the account is asked once more after the
/// lock**, since it refuses the right password too until then, and not again after that.
#[tokio::test]
async fn a_server_that_refused_both_in_a_lock_is_asked_once_more_after_it() {
    let refused = || Answer::reply(200, "null");
    let taken = Answer::reply(200, r#"{"id":"admin","token":"granted"}"#);
    for (after, holds, asks) in [
        (vec![taken], "replacement", 3),
        (vec![refused(), refused()], "in-force", 4),
    ] {
        let answers = [refused(), refused()].into_iter().chain(after).collect();
        let (mut ctx, server, _, asked) =
            left_part_way(&format!("pending-lock-{asks}"), Some("in-force"), answers);
        settle(&ctx, &server).await;
        assert_eq!(asked.requests().len(), 2);

        for later in [200, 400, 4_000] {
            ctx.seams.clock = lemonfiber_fixtures::ports::Stopped::into_today(later);
            settle(&ctx, &server).await;
        }

        assert_eq!(asked.requests().len(), asks);
        let recorded = recorded_secret(&ctx, &server.setting);
        assert_eq!(recorded.as_deref(), Some(holds));
    }
}

/// A replacement that cannot be moved into place says it is kept and that the next
/// command moves it.
#[test]
fn a_replacement_that_cannot_be_moved_into_place_is_said_to_be_kept() {
    let ctx = crate::test_support::a_context().build();

    let said = promoted(
        &ctx,
        config::IDENTITY_SOURCE_ADMIN_PASSWORD_KEY,
        "one",
        OPERATION,
    );

    assert!(
        said.as_ref()
            .is_err_and(|why| why.contains("the next command signs in with it")),
        "{said:?}"
    );
}

/// A replacement the contracted server takes is moved into place and handed to its
/// adapter, so the adapter signs in to its upstream with the password in force.
#[tokio::test]
async fn a_replacement_a_contracted_server_takes_is_handed_to_its_adapter() {
    let settled = settled_over_its_contract(
        "pending-contracted-taken",
        vec![
            Answer::reply(200, r#"{"id":"admin","token":"granted"}"#),
            Answer::reply(200, "null"),
        ],
    )
    .await;

    assert_eq!(settled.recorded.as_deref(), Some("replacement"));
    assert_eq!(settled.left_pending, None);
    assert_eq!(
        settled.handed.get(UPSTREAM_PASSWORD).map(String::as_str),
        Some("replacement")
    );
}

/// A server that takes both keeps the replacement: the one before it may stop opening
/// anything at any moment, and the replacement would be on record nowhere.
#[tokio::test]
async fn a_server_that_takes_both_keeps_the_replacement_on_record() {
    let settled = settled_over_its_contract(
        "pending-contracted-both",
        vec![Answer::reply(200, r#"{"id":"admin","token":"granted"}"#)],
    )
    .await;

    assert_eq!(settled.recorded.as_deref(), Some("replacement"));
    assert_eq!(settled.left_pending, None);
}

/// Where the contracted server takes the password in force alone, the replacement is
/// forgotten and the adapter is handed nothing.
#[tokio::test]
async fn a_contracted_server_still_taking_the_one_in_force_forgets_the_replacement() {
    let settled = settled_over_its_contract(
        "pending-contracted-kept",
        vec![
            Answer::reply(200, "null"),
            Answer::reply(200, r#"{"id":"admin","token":"granted"}"#),
        ],
    )
    .await;

    assert_eq!(settled.recorded.as_deref(), Some("in-force"));
    assert_eq!(settled.left_pending, None);
    assert!(settled.handed.is_empty(), "{:?}", settled.handed);
}

/// A contracted server that will not answer settles nothing: both stay for a later run.
#[tokio::test]
async fn a_contracted_server_that_will_not_answer_leaves_both_for_later() {
    let settled =
        settled_over_its_contract("pending-contracted-silent", vec![Answer::reply(503, "")]).await;

    assert_eq!(settled.recorded.as_deref(), Some("in-force"));
    assert_eq!(settled.left_pending.as_deref(), Some("replacement"));
    assert!(settled.handed.is_empty(), "{:?}", settled.handed);
}

/// What [`settled`] leaves pending under `setting`, where `ctx`'s settings file holds a
/// replacement for it.
async fn left_pending(ctx: &crate::app::Ctx, setting: &str) -> Option<String> {
    let _ = record_secret(ctx, &pending(setting), "replacement", OPERATION);
    settled(ctx).await;
    recorded_secret(ctx, &pending(setting))
}

/// A context keeping its settings in a scratch file unique to `name`.
fn pending_in(name: &str) -> crate::test_support::context::Context {
    let env = crate::test_support::env_without_password(name);
    crate::test_support::a_context()
        .settings(config::Settings {
            env_file: Some(env.to_path_buf()),
            ..config::Settings::default()
        })
        .holding(env)
}

/// A replacement left pending over a stack that cannot be read has no server to ask, so
/// it stays for a later run.
#[tokio::test]
async fn a_replacement_pending_over_an_unreadable_stack_stays_for_later() {
    let ctx = pending_in("pending-unreadable")
        .over(crate::test_support::nowhere())
        .build();

    let left = left_pending(&ctx, config::IDENTITY_SOURCE_ADMIN_PASSWORD_KEY).await;

    assert_eq!(left.as_deref(), Some("replacement"));
}

/// A stack whose media server speaks no contract has no server to settle with, so a
/// replacement left pending stays for a later run.
#[tokio::test]
async fn a_replacement_pending_where_no_media_server_is_reached_stays_for_later() {
    let ctx = pending_in("pending-unhosted").build();

    let left = left_pending(&ctx, config::IDENTITY_SOURCE_ADMIN_PASSWORD_KEY).await;

    assert_eq!(left.as_deref(), Some("replacement"));
}

/// Only the media server's own setting is settled: a pending copy of anything else is
/// asked of no service and left where it is.
#[tokio::test]
async fn a_pending_copy_of_another_setting_is_asked_of_nobody() {
    let ctx = pending_in("pending-another")
        .build()
        .with_http(Fake::silent());
    crate::test_support::media::moved_in(&ctx);

    let left = left_pending(&ctx, config::PROVIDER_PASS_KEY).await;

    assert_eq!(left.as_deref(), Some("replacement"));
}

/// A replacement is pending where the secret store holds one, and where an earlier release
/// left one in the environment file that no run has filed yet; nowhere else.
#[test]
fn a_replacement_is_pending_where_the_store_or_an_unfiled_line_holds_one() {
    let held = pending_in("pending-held").build();
    let setting = config::IDENTITY_SOURCE_ADMIN_PASSWORD_KEY;
    assert!(!is_any_pending(&held));
    let _ = record_secret(&held, setting, "in-force", OPERATION);
    assert!(
        !is_any_pending(&held),
        "a credential in force is not pending"
    );
    let _ = record_secret(&held, &pending(setting), "replacement", OPERATION);
    assert!(is_any_pending(&held));

    let unfiled = pending_in("pending-unfiled").build();
    let env = unfiled.settings.env_file.clone().unwrap_or_default();
    assert!(config::store::set(&env, &pending(setting), "replacement").is_ok());
    assert!(
        !is_any_pending(&unfiled),
        "a line no run has filed is not read"
    );
    assert!(is_any_pending(&unfiled.clone().rehearsing()));
    assert!(is_any_pending(&crate::test_support::filed(unfiled)));
}
