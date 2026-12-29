use std::path::{Path, PathBuf};
use std::sync::Arc;

use lemonfiber_contract::adapter::KEY_FILE;
use lemonfiber_fixtures::probing::Probing;
use lemonfiber_fixtures::support::Reporting;
use lemonfiber_manifest::container::UserMode;

use super::{changing, commands, given_back, locked_out, stranded, Stranded};
use crate::app::Ctx;
use crate::config::{PGID_KEY, PUID_KEY};
use crate::doctor::stranded::StrandedCheck;
use crate::doctor::{Check as _, Verdict};
use crate::error::codes::storage::FILES_OUT_OF_REACH;
use crate::platform::Environment;
use crate::ports::docker::{Health, Lifecycle};
use crate::ports::filesystem::Ownership;
use crate::project::FILE;
use crate::test_support::Holds as _;

/// A shelf that starts as the operator's ids, its adapter, a reader whose image hands its
/// files over itself, and the door this build carries, which speaks a contract.
const PROJECT: &str = r#"
services:
  shelf:
    user: "1000:1000"
    volumes:
      - /srv/media:/data
      - ./config/shelf:/config
      - ./mounts/shelf/cache:/cache
      - ./mounts/shelf/never-made:/never
  shelf-adapter:
    user: "1000:1000"
    volumes:
      - ./config/shelf-adapter:/config
  reader:
    environment:
      PUID: "1000"
      PGID: "1000"
    volumes:
      - ./config/reader:/config
  door:
    user: "1000:1000"
    volumes:
      - ./config/door:/config
"#;

/// A machine in `environment` running [`PROJECT`], every file on it `owner`'s, whose
/// environment file names 1000 for both ids; and where the project directory is.
fn machine(name: &str, environment: Environment, owner: Option<u32>) -> (Ctx, PathBuf) {
    machine_running(
        name,
        environment,
        owner,
        &["shelf", "shelf-adapter", "door"],
    )
}

/// The same, with only `running` of its services running.
fn machine_running(
    name: &str,
    environment: Environment,
    owner: Option<u32>,
    running: &[&str],
) -> (Ctx, PathBuf) {
    let env = crate::test_support::env_without_password(name);
    let project = env.with_file_name("stack");
    for made in [
        "config/shelf",
        "config/shelf-adapter",
        "config/reader",
        "config/door",
        "mounts/shelf/cache",
    ] {
        assert!(std::fs::create_dir_all(project.join(made)).is_ok());
    }
    assert!(std::fs::write(project.join(FILE), PROJECT).is_ok());
    assert!(std::fs::write(&env, "PUID=1000\nPGID=1000\n").is_ok());
    let mut ctx = crate::test_support::a_context()
        .over(crate::test_support::embedded())
        .engine(Arc::new(Reporting::holding(
            running,
            Lifecycle::Running,
            Health::Healthy,
        )))
        .build()
        .with_filesystem(Arc::new(Probing {
            owner: owner.map(|uid| Ownership {
                uid,
                gid: uid,
                mode: 0o755,
            }),
            ..Probing::linking()
        }));
    ctx.environment = environment;
    ctx.settings.stack_dir = Some(project.clone());
    ctx.settings.env_file = Some(env.to_path_buf());
    let mut shelf = crate::test_support::a_placed("shelf", &[], None);
    shelf.fields.user_mode = Some(UserMode::Uid);
    let mut adapter = crate::test_support::a_placed("shelf-adapter", &[], None);
    adapter.speaks = vec!["library.serve@1".to_owned()];
    let reader = crate::test_support::a_placed("reader", &[], None);
    let mut register = crate::plugin::Register::empty();
    let mut door = crate::test_support::a_placed("door", &[], None);
    door.speaks = vec!["stream.guard@1".to_owned()];
    let brought = crate::test_support::an_installed("shelving", vec![shelf, adapter, reader, door]);
    assert!(register.record(brought).is_ok());
    let kept = crate::app::plugins::kept_at(&ctx).unwrap_or_default();
    assert!(std::fs::write(kept, register.to_json().unwrap_or_default()).is_ok());
    (ctx.holding(env), project)
}

/// `path` beneath `project` as it is said.
fn shown(project: &Path, path: &str) -> String {
    project.join(path).display().to_string()
}

#[tokio::test]
async fn a_change_of_user_names_what_it_strands_and_the_commands_in_an_order_that_works() {
    let (ctx, project) = machine("stranding-said", Environment::LinuxNative, Some(1000));

    let said = changing(&ctx, PUID_KEY, "1005", false)
        .await
        .unwrap_or_default();

    let typed = format!(
        "lemonfiber down --service shelf; sudo chown -hR 1005:1000 '{}' '{}'; \
         lemonfiber config set PUID '1005' --confirm; lemonfiber up --service shelf",
        shown(&project, "config/shelf"),
        shown(&project, "mounts/shelf/cache"),
    );
    assert!(said.contains(&typed), "{said}");
    assert!(said.contains("another user owns, and cannot read them: shelf."));
    for unnamed in [
        "adapter",
        "reader",
        "door",
        "/srv/media",
        "never-made",
        "itself runs",
    ] {
        assert!(!said.contains(unnamed), "{unnamed}: {said}");
    }
}

#[tokio::test]
async fn a_service_that_does_not_run_is_given_its_files_and_neither_stopped_nor_started() {
    let (ctx, project) =
        machine_running("stranding-idle", Environment::LinuxNative, Some(1000), &[]);

    let said = changing(&ctx, PUID_KEY, "1005", false)
        .await
        .unwrap_or_default();

    let typed = format!(
        "makes the change too: sudo chown -hR 1005:1000 '{}' '{}'; \
         lemonfiber config set PUID '1005' --confirm. They",
        shown(&project, "config/shelf"),
        shown(&project, "mounts/shelf/cache"),
    );
    assert!(said.contains(&typed), "{said}");
}

/// `ctx`'s project holding a key of lemonfiber's beside the shelf's files, and who owns it.
fn keeping(project: &Path) -> Option<u32> {
    let kept = project.join("config/shelf").join(KEY_FILE);
    assert!(std::fs::write(kept, "").is_ok());
    crate::plugin::adapting::owner(project).map(|owner| owner.0)
}

#[tokio::test]
async fn what_lemonfiber_can_no_longer_do_is_said_before_anything_else() {
    let (ctx, project) = machine("stranding-kept", Environment::LinuxNative, Some(1000));
    let mine = keeping(&project);

    let said = changing(&ctx, PUID_KEY, "4005", false)
        .await
        .unwrap_or_default();

    assert_eq!(
        said.starts_with("With the services running as 4005 and lemonfiber as")
            && said.contains("the keys and certificates it keeps for: shelf."),
        mine.is_some_and(|uid| uid != 0),
        "{said}"
    );
    assert!(said.contains("These services start as 4005:1000"), "{said}");
}

#[tokio::test]
async fn nothing_is_lost_where_the_services_run_as_the_user_lemonfiber_is() {
    let (ctx, project) = machine("stranding-same", Environment::LinuxNative, Some(1000));
    let mine = keeping(&project).unwrap_or_default();

    assert_eq!(locked_out(&ctx, Some(mine)), None);
}

/// What the doctor says of the services' own files on `ctx`.
async fn examined(ctx: &Ctx) -> Option<Verdict> {
    let check = StrandedCheck::new(ctx.clone());
    assert_eq!(check.category(), crate::doctor::Category::Storage);
    let reported = check.reports().map(|one| one.check);
    let found = check.run().await.into_iter().next()?;
    assert_eq!(reported.as_deref(), Some(found.check.as_str()));
    Some(found.verdict)
}

#[tokio::test]
async fn the_doctor_names_who_cannot_write_its_own_files_and_what_to_type() {
    let (ctx, _) = machine("stranding-doctor", Environment::LinuxNative, Some(1002));

    let verdict = examined(&ctx).await;

    let Some(Verdict::Fail(problem)) = verdict else {
        unreachable!("{verdict:?}");
    };
    assert_eq!(problem.code, FILES_OUT_OF_REACH);
    assert!(
        problem.summary.contains("another user owns: shelf"),
        "{problem:?}"
    );
    let typed = problem
        .remedies
        .last()
        .and_then(|one| one.detail.as_deref());
    assert!(
        typed.is_some_and(|typed| typed.contains("sudo chown -hR 1000:1000")),
        "{problem:?}"
    );
}

#[tokio::test]
async fn the_doctor_says_which_keys_lemonfiber_cannot_read_after_a_change_by_hand() {
    let (ctx, project) = machine("stranding-hand", Environment::LinuxNative, Some(4005));
    let mine = keeping(&project);
    let env = ctx.settings.env_file.clone().unwrap_or_default();
    assert!(std::fs::write(env, "PUID=4005\nPGID=1000\n").is_ok());

    let verdict = examined(&ctx).await;

    let said = match &verdict {
        Some(Verdict::Fail(problem)) => problem.summary.contains("it keeps for: shelf"),
        _ => false,
    };
    assert_eq!(said, mine.is_some_and(|uid| uid != 0), "{verdict:?}");
}

#[tokio::test]
async fn the_doctor_finds_nothing_wrong_skips_or_says_it_could_not_read() {
    let (fine, _) = machine("stranding-fine", Environment::LinuxNative, Some(1000));
    let (mapped, _) = machine("stranding-skipped", Environment::MacOs, Some(1002));
    let (unread, _) = machine("stranding-unsaid", Environment::LinuxNative, None);

    assert!(matches!(examined(&fine).await, Some(Verdict::Pass { .. })));
    assert!(matches!(
        examined(&mapped).await,
        Some(Verdict::Skipped { .. })
    ));
    assert!(matches!(
        examined(&unread).await,
        Some(Verdict::Unverified { .. })
    ));
}

#[tokio::test]
async fn a_change_already_made_is_said_with_what_is_still_to_type() {
    let (ctx, _) = machine("stranding-made", Environment::LinuxNative, Some(1000));

    let said = changing(&ctx, PUID_KEY, "1005", true)
        .await
        .unwrap_or_default();

    assert!(said.contains("Type these in order: lemonfiber down"));
    assert!(!said.contains("config set"), "{said}");
}

#[tokio::test]
async fn nothing_is_said_where_nobody_is_stranded() {
    let (linux, _) = machine("stranding-none", Environment::LinuxNative, Some(1000));
    let (mapped, _) = machine("stranding-mapped", Environment::MacOs, Some(1000));

    assert_eq!(changing(&linux, PUID_KEY, "1000", false).await, None);
    assert_eq!(changing(&linux, PGID_KEY, "1005", false).await, None);
    assert_eq!(changing(&linux, "TZ", "Europe/Paris", false).await, None);
    assert_eq!(changing(&mapped, PUID_KEY, "1005", false).await, None);
}

#[tokio::test]
async fn an_owner_that_cannot_be_read_is_said_and_gives_no_command() {
    let (ctx, project) = machine("stranding-unread", Environment::LinuxNative, None);

    let found = stranded(&ctx, &[], None).await;

    assert_eq!(
        found,
        [Stranded {
            service: "shelf".to_owned(),
            uid: 1000,
            gid: 1000,
            directories: Vec::new(),
            unread: ["config/shelf", "mounts/shelf/cache"]
                .map(|path| shown(&project, path))
                .to_vec(),
            commands: Vec::new(),
        }]
    );
    assert!(commands(&found, &[], &[]).is_empty());
}

#[tokio::test]
async fn only_the_services_asked_for_are_judged_by_the_ids_in_force() {
    let (ctx, _) = machine("stranding-asked", Environment::LinuxNative, Some(1002));

    assert!(stranded(&ctx, &["reader".to_owned()], None)
        .await
        .is_empty());

    let found = stranded(&ctx, &["shelf".to_owned()], None).await;
    assert_eq!(found.len(), 1);
    assert!(found.iter().all(|one| {
        one.commands.first().map(String::as_str) == Some("lemonfiber down --service shelf")
            && one.commands.last().map(String::as_str) == Some("lemonfiber up --service shelf")
            && one.commands.len() == 3
    }));
}

/// After a restore, with the stack stopped, what came back as another user's is named with the
/// one command that gives it back; nothing is stopped or started.
#[tokio::test]
async fn what_came_back_as_another_users_is_named_with_the_command_that_gives_it_back() {
    let (ctx, project) = machine_running(
        "stranding-restored",
        Environment::LinuxNative,
        Some(1002),
        &[],
    );

    let (theirs, typed) = given_back(&ctx, &["shelf".to_owned()]).await;

    assert_eq!(
        theirs
            .iter()
            .map(|one| one.service.as_str())
            .collect::<Vec<_>>(),
        ["shelf"]
    );
    assert_eq!(
        typed,
        [format!(
            "sudo chown -hR 1000:1000 {} {}",
            crate::shell::posix(&shown(&project, "config/shelf")),
            crate::shell::posix(&shown(&project, "mounts/shelf/cache"))
        )]
    );

    let (ctx, _) = machine_running("stranding-own", Environment::LinuxNative, Some(1000), &[]);
    let (theirs, typed) = given_back(&ctx, &[]).await;
    assert!(
        theirs.is_empty() && typed.is_empty(),
        "{theirs:?} {typed:?}"
    );
}

/// Where nothing says who the services run as, no service is named.
#[tokio::test]
async fn nothing_is_stranded_where_nobody_says_who_the_services_run_as() {
    let mut ctx = crate::test_support::a_context()
        .over(crate::test_support::embedded())
        .build();
    ctx.settings.stack_dir = None;
    ctx.settings.env_file = None;
    assert_eq!(crate::app::project::operated(&ctx), None);

    let found = stranded(&ctx, &[], None).await;

    assert!(found.is_empty(), "{found:?}");
}

/// Setting the user says what the change affects and then what it strands.
#[tokio::test]
async fn a_change_of_user_put_to_the_settings_says_what_it_affects_and_what_it_strands() {
    let (ctx, _) = machine("stranding-set", Environment::LinuxNative, Some(1000));

    let answered =
        crate::app::configuring::set(&ctx, crate::app::Setting::to(PUID_KEY, "1005")).await;

    let said = answered
        .ok()
        .and_then(|report| report.consequence)
        .unwrap_or_default();
    let affects = said.find("changing this affects");
    let strands = said.find(". These services start as 1005:1000");
    assert!(affects.is_some() && affects < strands, "{said}");
}
