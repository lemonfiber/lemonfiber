use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use lemonfiber_fixtures::rooted::{Handed, Rooted};
use lemonfiber_manifest::container::{IdVariables, UserMode};

use super::super::linking::unlinked;
use super::{given, operated};
use crate::app::Ctx;
use crate::error::codes::stack::STACK_NOT_WRITTEN;
use crate::journal::{Change, Kind};
use crate::project::FILE;
use crate::test_support::Holds as _;

/// A proxy running as 1000 that writes its data beneath `/data`, beside the adapter that
/// writes the proxy's configuration, and a service named in no start.
const PROJECT: &str = r#"
services:
  proxy:
    user: "1000:1000"
    volumes:
      - ./config/proxy:/etc/proxy:ro
      - ./mounts/proxy/data:/data
    depends_on:
      proxy-adapter:
        condition: service_healthy
  proxy-adapter:
    user: "1000:1000"
    volumes:
      - ./config/proxy-adapter:/config
      - ./config/proxy:/proxy
  other:
    user: "1000:1000"
    volumes:
      - ./config/other:/config
"#;

/// The user the services run as.
const SERVICES: (u32, u32) = (1000, 1000);

/// A machine on whose disk everything is root's, holding [`PROJECT`] and a data location;
/// where the project directory is, and what is handed over.
fn machine(name: &str, handed: &Handed) -> (Ctx, PathBuf) {
    let mut ctx = crate::test_support::a_context()
        .over(crate::test_support::embedded())
        .build();
    let env = crate::test_support::env_without_password(name);
    let project = env.with_file_name("stack");
    let data = env.with_file_name("media");
    for made in [&project, &data] {
        assert!(std::fs::create_dir_all(made).is_ok());
    }
    assert!(std::fs::write(project.join(FILE), PROJECT).is_ok());
    ctx.settings.stack_dir = Some(project.clone());
    ctx.settings.data_root = Some(data);
    ctx.settings.env_file = Some(env.to_path_buf());
    ctx.seams.confined = Rooted::holding(ctx.seams.confined.clone(), handed.clone());
    (ctx.holding(env), project)
}

/// `path` journalled as made by lemonfiber.
fn journalled(ctx: &Ctx, path: &Path) {
    let made = path.display().to_string();
    noted(ctx, path, Kind::Made { path: made });
}

/// A change of `kind` to `path` journalled.
fn noted(ctx: &Ctx, path: &Path, kind: Kind) {
    let journal = crate::app::targets::layout(ctx)
        .map(|paths| paths.journal())
        .unwrap_or_default();
    let change = Change {
        at: ctx.stamp(),
        operation: "setup".to_owned(),
        target: path.display().to_string(),
        kind,
    };
    assert!(crate::app::recover::journalled(&journal, &[change]).is_ok());
}

/// A start of the proxy.
fn proxy() -> Vec<String> {
    vec!["proxy".to_owned()]
}

#[test]
fn root_gives_each_directory_a_start_mounts_to_the_user_the_service_runs_as() {
    let handed = Handed::default();
    let (ctx, project) = machine("giving-first", &handed);

    assert!(unlinked(&ctx, &proxy()).is_ok());

    let expected: BTreeMap<PathBuf, (u32, u32)> =
        ["config/proxy", "config/proxy-adapter", "mounts/proxy/data"]
            .map(|source| (project.join(source), SERVICES))
            .into();
    assert_eq!(handed.all(), expected);
}

#[test]
fn a_stack_root_set_up_before_is_given_with_what_lemonfiber_made_in_it_and_nothing_else() {
    let handed = Handed::default();
    let (ctx, project) = machine("giving-healed", &handed);
    let service = project.join("config/proxy");
    assert!(std::fs::create_dir_all(&service).is_ok());
    let ours = service.join("proxy.json");
    let certificates = service.join("lemonfiber");
    let certificate = service.join(crate::certificate::internal::INTERNAL);
    assert!(std::fs::create_dir_all(&certificates).is_ok());
    let theirs = service.join("written-by-the-service");
    for file in [&ours, &certificate, &theirs] {
        assert!(std::fs::write(file, "{}").is_ok());
    }
    journalled(&ctx, &ours);
    noted(
        &ctx,
        &theirs,
        Kind::Set {
            key: "written".to_owned(),
            previous: None,
            current: "by the service".to_owned(),
        },
    );

    assert!(unlinked(&ctx, &proxy()).is_ok());

    let handed = handed.all();
    let given =
        [&ours, &certificates, &certificate, &service].map(|path| handed.get(path).copied());
    assert_eq!(given, [Some(SERVICES); 4]);
    assert_eq!(handed.get(&theirs), None);
}

#[test]
fn a_directory_that_is_no_longer_roots_is_left_with_all_that_is_in_it() {
    let handed = Handed::default();
    let (ctx, project) = machine("giving-again", &handed);
    assert!(unlinked(&ctx, &proxy()).is_ok());
    let since = project.join("config/proxy/since");
    assert!(std::fs::write(&since, "{}").is_ok());
    journalled(&ctx, &since);

    assert!(unlinked(&ctx, &proxy()).is_ok());

    assert_eq!(handed.all().get(&since), None);
}

#[test]
fn the_data_location_is_given_where_lemonfiber_made_it_and_left_where_it_was_there() {
    let handed = Handed::default();
    let (ctx, _) = machine("giving-data", &handed);
    let data = ctx.settings.data_root.clone().unwrap_or_default();

    assert!(unlinked(&ctx, &proxy()).is_ok());
    assert_eq!(handed.all().get(&data), None);

    journalled(&ctx, &data);
    assert!(unlinked(&ctx, &proxy()).is_ok());
    assert_eq!(handed.all().get(&data), operated(&ctx).as_ref());
    assert!(handed.all().contains_key(&data));
}

#[test]
fn a_directory_that_cannot_be_given_refuses_the_start_naming_it() {
    let (mut ctx, project) = machine("giving-placed", &Handed::default());
    let held = project.join("mounts/proxy/data");
    let refusing = Handed::default().refusing(&held);
    ctx.seams.confined = Rooted::holding(ctx.seams.confined.clone(), refusing);

    let refused = unlinked(&ctx, &proxy()).err();

    assert_eq!(
        refused.as_ref().map(|problem| problem.code),
        Some(STACK_NOT_WRITTEN)
    );
    assert!(refused
        .as_ref()
        .is_some_and(|problem| problem.summary.contains(&held.display().to_string())));
    assert_eq!(
        refused.and_then(|problem| problem.detail),
        Some("it cannot be handed over".to_owned())
    );
}

#[test]
fn a_rehearsal_gives_nothing() {
    let handed = Handed::default();
    let (mut ctx, project) = machine("giving-rehearsed", &handed);
    let source = project.join("config/proxy");
    assert!(std::fs::create_dir_all(&source).is_ok());
    ctx.dry_run = true;

    assert!(given(&ctx, (&project, PROJECT), &[source], None).is_ok());

    assert!(handed.all().is_empty());
}

#[test]
fn the_services_run_as_the_ids_set_and_as_nobody_known_where_neither_says() {
    let (mut ctx, project) = machine("giving-operated", &Handed::default());
    let owner = crate::plugin::adapting::running_as(&project);
    assert_eq!(operated(&ctx), owner);

    let env = ctx.settings.env_file.clone().unwrap_or_default();
    ctx.settings.stack_dir = Some(project.join("nowhere"));
    assert_eq!(operated(&ctx), None);
    assert!(std::fs::write(&env, "PUID=1004\n").is_ok());
    assert_eq!(operated(&ctx), None);
    assert!(std::fs::write(&env, "PUID=1004\nPGID=1005\n").is_ok());
    assert_eq!(operated(&ctx), Some((1004, 1005)));
}

/// A service whose image reads its ids from variables of its own names, as an install of it
/// and a start of it once installed each find it.
#[test]
fn a_service_with_id_variables_of_its_own_names_is_given_its_directory_as_the_operator() {
    let project_text = r#"
services:
  viewer:
    environment:
      UID: "1005"
      GID: "1006"
    volumes:
      - ./config/viewer:/config
"#;
    let mut viewer = crate::test_support::a_placed("viewer", &[], None);
    viewer.fields.user_mode = Some(UserMode::IdsIn(IdVariables {
        uid_env: "UID".to_owned(),
        gid_env: "GID".to_owned(),
    }));
    let brought = crate::test_support::an_installed("viewing", vec![viewer]);
    for recorded in [false, true] {
        let handed = Handed::default();
        let (ctx, project) = machine(&format!("giving-named-{recorded}"), &handed);
        let source = project.join("config/viewer");
        assert!(std::fs::create_dir_all(&source).is_ok());
        if recorded {
            let mut register = crate::plugin::Register::empty();
            assert!(register.record(brought.clone()).is_ok());
            let kept = crate::app::plugins::kept_at(&ctx).unwrap_or_default();
            assert!(std::fs::write(kept, register.to_json().unwrap_or_default()).is_ok());
        }
        let bringing = (!recorded).then_some(&brought);

        let given = given(
            &ctx,
            (&project, project_text),
            std::slice::from_ref(&source),
            bringing,
        );

        assert!(given.is_ok(), "{given:?}");
        assert_eq!(handed.all().get(&source), Some(&(1005, 1006)), "{recorded}");
    }
}

/// Nothing is given on the word of a journal somebody but root can change, though it names it.
#[test]
fn a_journal_somebody_else_can_change_gives_nothing_away() {
    let (mut ctx, project) = machine("giving-doubted", &Handed::default());
    let journal = crate::app::targets::layout(&ctx)
        .map(|paths| paths.journal())
        .unwrap_or_default();
    let handed = Handed::default().not_roots_alone(&journal);
    ctx.seams.confined = Rooted::holding(ctx.seams.confined.clone(), handed.clone());
    let data = ctx.settings.data_root.clone().unwrap_or_default();
    let service = project.join("config/proxy");
    let named = service.join("named-by-somebody");
    assert!(std::fs::create_dir_all(&service).is_ok());
    assert!(std::fs::write(&named, "{}").is_ok());
    for path in [&data, &named] {
        journalled(&ctx, path);
    }

    assert!(unlinked(&ctx, &proxy()).is_ok());

    let handed = handed.all();
    assert_eq!(handed.get(&data), None);
    assert_eq!(handed.get(&named), None);
    assert_eq!(handed.get(&service), Some(&SERVICES));
}

/// Nothing the project names is given where somebody but root can change the project.
#[test]
fn a_project_somebody_else_can_change_gives_nothing_away() {
    let (mut ctx, project) = machine("giving-doubted-project", &Handed::default());
    let handed = Handed::default().not_roots_alone(&project.join(FILE));
    ctx.seams.confined = Rooted::holding(ctx.seams.confined.clone(), handed.clone());

    assert!(unlinked(&ctx, &proxy()).is_ok());

    assert!(handed.all().is_empty(), "{:?}", handed.all());
}
