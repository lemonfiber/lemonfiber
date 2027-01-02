use std::path::{Path, PathBuf};

use lemonfiber_manifest::Manifest;

use super::{Action, Plan, Settings, build};
use crate::config::Protocols;
use crate::platform::Environment;
use crate::stack::closure::resolve;

const STACK: &str = lemonfiber_bundled::STACK;

fn stack_dir() -> &'static Path {
    Path::new("/opt/lemonfiber/stack")
}

fn plan(forms: &[&str]) -> Option<Plan> {
    let named: Vec<String> = forms.iter().map(|form| (*form).to_owned()).collect();
    Manifest::from_toml(STACK)
        .ok()
        .and_then(|manifest| resolve(&manifest, &named, Protocols::both()).ok())
}

fn line(forms: &[&str], action: &Action, settings: &Settings) -> Option<String> {
    plan(forms)
        .map(|plan| build(&plan, settings, stack_dir(), action, Environment::MacOs).join(" "))
}

/// A run aimed at another machine names it on the invocation, ahead of the
/// subcommand, where it is a global flag.
///
/// The endpoint beats whatever the shell exported, which is the whole reason it
/// is named here rather than left to the environment: Compose is a subprocess and
/// would inherit one, and an inherited endpoint is a second opinion about which
/// machine this run is about. Everything else is the invocation a local run
/// builds, unchanged.
#[test]
fn a_run_aimed_elsewhere_names_the_machine_ahead_of_the_subcommand() {
    let settings = Settings {
        docker: crate::ports::docker::Target::at(
            "ssh://media@nas.local",
            crate::ports::docker::Origin::Variable,
        ),
        ..Settings::default()
    };
    assert_eq!(
        line(&["library"], &Action::Up, &settings).as_deref(),
        Some(concat!(
            "docker --host ssh://media@nas.local compose ",
            "--project-name lemonfiber ",
            "--project-directory /opt/lemonfiber/stack ",
            "--file /opt/lemonfiber/stack/compose.generated.yml ",
            "--file /opt/lemonfiber/stack/compose.labels.yml ",
            "--profile media --profile notify --profile proxy --profile watch up --detach --no-recreate"
        ))
    );
}

#[test]
fn starts_a_form_detached_with_its_profiles() {
    assert_eq!(
        line(&["library"], &Action::Up, &Settings::default()).as_deref(),
        Some(concat!(
            "docker compose --project-name lemonfiber ",
            "--project-directory /opt/lemonfiber/stack ",
            "--file /opt/lemonfiber/stack/compose.generated.yml ",
            "--file /opt/lemonfiber/stack/compose.labels.yml ",
            "--profile media --profile notify --profile proxy --profile watch up --detach --no-recreate"
        ))
    );
}

/// The other half of switching image fetching off. A fetch asked for on its own
/// is refused before it reaches here; a start would fetch whatever is missing
/// without being told not to, and a setting that only stopped the first would be
/// a setting that means half of what it says.
#[test]
fn a_start_is_told_never_to_pull_where_fetching_is_switched_off() {
    let refusing = Settings {
        reaching: crate::config::Reaching::without(crate::config::REACH_REGISTRY_KEY),
        ..Settings::default()
    };
    let said = line(&["library"], &Action::Up, &refusing);
    assert_eq!(
        said.as_deref()
            .map(|command| command.ends_with("up --detach --no-recreate --pull never")),
        Some(true),
        "{said:?}"
    );
    let narrowed = line(
        &["library"],
        &Action::Start(vec!["jellyfin".to_owned()]),
        &refusing,
    );
    assert_eq!(
        narrowed
            .as_deref()
            .map(|command| command.ends_with("up --detach --no-recreate --pull never -- jellyfin")),
        Some(true),
        "{narrowed:?}"
    );
}

/// And a machine that allows fetching says nothing about pulling at all, so
/// Compose keeps its own default of fetching what is missing.
#[test]
fn a_start_that_may_fetch_is_told_nothing_about_pulling() {
    for action in [Action::Up, Action::Start(vec!["jellyfin".to_owned()])] {
        let said = line(&["library"], &action, &Settings::default());
        assert_eq!(
            said.as_deref().map(|command| command.contains("--pull")),
            Some(false),
            "{said:?}"
        );
    }
}

#[test]
fn the_same_request_always_produces_the_same_command() {
    let first = line(&["tv"], &Action::Up, &Settings::default());
    let second = line(&["tv"], &Action::Up, &Settings::default());
    assert_eq!(first, second);
    assert_eq!(
        first.as_deref().map(|command| command.contains(concat!(
            "--profile notify --profile proxy --profile search --profile subs ",
            "--profile torrent --profile tv --profile usenet --profile watch"
        ))),
        Some(true),
        "profiles are sorted: {first:?}"
    );
}

#[test]
fn naming_forms_in_a_different_order_produces_the_same_command() {
    assert_eq!(
        line(&["search", "library"], &Action::Up, &Settings::default()),
        line(&["library", "search"], &Action::Up, &Settings::default())
    );
}

#[test]
fn the_environment_file_is_never_handed_to_compose() {
    let settings = Settings {
        env_file: Some(PathBuf::from("/home/op/.config/lemonfiber/.env")),
        ..Settings::default()
    };
    assert_eq!(
        line(&["library"], &Action::Up, &settings)
            .as_deref()
            .map(|command| command.contains("--env-file") || command.contains(".env")),
        Some(false)
    );
}

/// The operator's own overlay is merged last, over the project lemonfiber generates, so
/// it wins every key it writes.
#[test]
fn the_operators_overlay_is_layered_after_the_generated_project() {
    let settings = Settings {
        overlays: vec![PathBuf::from("/home/op/.config/lemonfiber/overlay.yml")],
        ..Settings::default()
    };
    assert_eq!(
        line(&["library"], &Action::Up, &settings)
            .as_deref()
            .map(|command| command.contains(concat!(
                "--file /opt/lemonfiber/stack/compose.generated.yml ",
                "--file /opt/lemonfiber/stack/compose.labels.yml ",
                "--file /home/op/.config/lemonfiber/overlay.yml"
            ))),
        Some(true)
    );
}

/// The project is read from the directory this invocation calls the project root, so a
/// stack of the operator's own is run from the project written inside it.
#[test]
fn the_project_is_read_from_the_root_the_invocation_names() {
    let theirs = Path::new("/srv/their-own-stack");
    let command = plan(&["library"]).map(|plan| {
        build(
            &plan,
            &Settings::default(),
            theirs,
            &Action::Up,
            Environment::MacOs,
        )
        .join(" ")
    });
    assert_eq!(
        command.as_deref().map(|line| line.contains(concat!(
            "--project-directory /srv/their-own-stack ",
            "--file /srv/their-own-stack/compose.generated.yml"
        ))),
        Some(true)
    );
}

/// One project, its labels where it starts and the overlay where there is one: no file of
/// the stack's own and no document per plugin is ever handed to Compose.
#[test]
fn no_static_compose_file_is_handed_to_compose() {
    let said = line(&["library"], &Action::Up, &Settings::default()).unwrap_or_default();
    let stopping = line(&["library"], &Action::Down, &Settings::default()).unwrap_or_default();
    assert_eq!(said.matches("--file ").count(), 2, "{said}");
    assert_eq!(stopping.matches("--file ").count(), 1, "{stopping}");
    assert!(!said.contains("compose.yml"), "{said}");
    assert!(!said.contains("compose/"), "{said}");
}

/// A start read from other files reads those alone, the labels left out with the rest.
#[test]
fn a_command_reads_the_files_it_is_given_alone() {
    let settings = Settings {
        overlays: vec![PathBuf::from("/home/op/.config/lemonfiber/overlay.yml")],
        ..Settings::default()
    };
    let own = line(&["library"], &Action::Up, &settings).unwrap_or_default();
    let words = own.split(' ').map(str::to_owned).collect();
    let files = ["/one.yml", "/two.yml"].map(str::to_owned);

    let read = super::read_from(words, &files).join(" ");

    assert!(
        read.contains(concat!(
            "--project-directory /opt/lemonfiber/stack ",
            "--file /one.yml --file /two.yml --profile"
        )),
        "{read}"
    );
    assert_eq!(read.matches("--file ").count(), 2, "{read}");
    assert!(read.ends_with("up --detach --no-recreate"), "{read}");
}

/// What an action is called is what a report says it did, and every one of them
/// has to have an answer — a word missing here is a run an operator cannot name.
#[test]
fn every_action_says_what_it_is_called() {
    assert_eq!(Action::Up.name(), "up");
    assert_eq!(Action::Start(Vec::new()).name(), "up");
    assert_eq!(Action::Down.name(), "down");
    assert_eq!(Action::Stop(Vec::new()).name(), "stop");
    assert_eq!(Action::Remove(Vec::new()).name(), "rm");
    assert_eq!(Action::Create(Vec::new()).name(), "create");
    assert_eq!(Action::Renew(Vec::new()).name(), "up");
    assert_eq!(Action::Restart(Vec::new()).name(), "restart");
    assert_eq!(Action::Pull(Vec::new()).name(), "pull");
    assert_eq!(Action::Config.name(), "config");
}

#[test]
fn each_action_becomes_its_own_subcommand() {
    let settings = Settings::default();
    let ending = |action: &Action| {
        line(&["library"], action, &settings).and_then(|command| {
            command
                .split("--profile watch ")
                .nth(1)
                .map(ToOwned::to_owned)
        })
    };

    assert_eq!(
        ending(&Action::Up).as_deref(),
        Some("up --detach --no-recreate")
    );
    assert_eq!(ending(&Action::Down).as_deref(), Some("down"));
    assert_eq!(ending(&Action::Stop(Vec::new())).as_deref(), Some("stop"));
    assert_eq!(
        ending(&Action::Remove(vec!["kiosk".to_owned()])).as_deref(),
        Some("rm --force --stop -- kiosk"),
        "a container has to be stopped before it can be removed, and the question \
         it would otherwise ask is put to a terminal nobody is watching"
    );
    assert_eq!(ending(&Action::Pull(Vec::new())).as_deref(), Some("pull"));
    assert_eq!(
        ending(&Action::Pull(vec!["sonarr".to_owned()])).as_deref(),
        Some("pull -- sonarr"),
        "fetching for part of the stack names only that part, fenced the same way"
    );
    assert_eq!(ending(&Action::Config).as_deref(), Some("config"));
    assert_eq!(
        ending(&Action::Restart(vec!["sonarr".to_owned()])).as_deref(),
        Some("restart -- sonarr"),
        "named services are fenced off from option parsing"
    );
    assert_eq!(
        ending(&Action::Restart(Vec::new())).as_deref(),
        Some("restart"),
        "restarting nothing in particular restarts the form"
    );
    assert_eq!(
        ending(&Action::Stop(vec!["qbittorrent".to_owned()])).as_deref(),
        Some("stop -- qbittorrent"),
        "stopping part of what is up names only that part, fenced the same way"
    );
    assert_eq!(
        ending(&Action::Start(vec!["sonarr".to_owned()])).as_deref(),
        Some("up --detach --no-recreate -- sonarr"),
        "a start aimed at services keeps the detach and fences the names after it"
    );
    assert_eq!(
        ending(&Action::Create(vec!["sonarr".to_owned()])).as_deref(),
        Some("create --no-recreate -- sonarr"),
        "a container created alone is not started"
    );
}

#[test]
fn a_run_to_completion_removes_its_container_starts_nothing_else_and_fetches_only_where_allowed() {
    let once = Action::Once("configarr".to_owned());
    assert_eq!(
        once.argv(true).join(" "),
        "run --rm --no-deps --no-TTY -- configarr"
    );
    assert_eq!(
        once.argv(false).join(" "),
        "run --rm --no-deps --no-TTY --pull never -- configarr"
    );
}

#[test]
fn every_action_reports_the_name_it_runs_under() {
    for (action, name) in [
        (Action::Up, "up"),
        (Action::Start(Vec::new()), "up"),
        (Action::Down, "down"),
        (Action::Stop(Vec::new()), "stop"),
        (Action::Restart(Vec::new()), "restart"),
        (Action::Pull(Vec::new()), "pull"),
        (Action::Once("configarr".to_owned()), "run"),
        (Action::Config, "config"),
    ] {
        assert_eq!(action.name(), name);
        assert_eq!(
            action.argv(true).first().map(String::as_str),
            Some(name),
            "the name and the subcommand must not drift apart"
        );
    }
}

#[test]
fn the_project_name_is_what_correlates_containers_back_to_services() {
    let settings = Settings {
        project: "housemedia".to_owned(),
        ..Settings::default()
    };
    assert_eq!(
        line(&["library"], &Action::Up, &settings)
            .as_deref()
            .map(|command| command.contains("--project-name housemedia")),
        Some(true)
    );
}

#[test]
fn a_start_names_what_it_starts_and_what_it_turns_on_and_can_be_given_others() {
    let words = |text: &str| -> Vec<String> { text.split(' ').map(str::to_owned).collect() };
    let whole = words("docker compose --profile tv --profile web up --detach --no-recreate");
    let one = words("docker compose up --detach --no-recreate -- web");
    let stop = words("docker compose stop -- books");

    assert_eq!(super::started(&whole), Some(&[][..]));
    assert_eq!(super::started(&one), Some(&["web".to_owned()][..]));
    assert_eq!(super::started(&stop), None);
    let on: Vec<String> = super::profiles(&whole).into_iter().collect();
    assert_eq!(on, ["tv", "web"]);
    let named = ["books", "tv"].map(str::to_owned);
    assert_eq!(
        super::naming(&one, &named),
        words("docker compose up --detach --no-recreate -- books tv")
    );
    assert_eq!(
        super::naming(&whole, &[]),
        words("docker compose --profile tv --profile web config --quiet")
    );
}

#[test]
fn a_container_created_again_keeps_its_volumes_and_is_not_started() {
    let renewing = Action::Renew(vec!["books".to_owned()]);

    assert_eq!(
        renewing.argv(true).join(" "),
        "up --no-start --no-deps --force-recreate -- books"
    );
    assert_eq!(
        renewing.argv(false).join(" "),
        "up --no-start --no-deps --force-recreate --pull never -- books"
    );
}
