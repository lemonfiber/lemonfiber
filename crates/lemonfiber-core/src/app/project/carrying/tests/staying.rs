//! What waits with a service whose files could not be carried over, and what goes on.

use std::sync::Mutex;

use super::*;

#[tokio::test]
async fn what_runs_in_the_network_of_a_service_left_out_is_left_out_with_it() {
    let mut machine = created_since("networkless", &[]).await;
    let inside = "  reader:\n    image: reader:1\n    network_mode: \"service:books\"\n  deeper:\n    \
                  image: deeper:1\n    network_mode: \"service:reader\"\n";
    let project = machine.project.join(crate::project::FILE);
    assert!(std::fs::write(project, format!("{PROJECT}{inside}")).is_ok());
    machine.standing.lost("books");
    machine.ctx.seams.trees = Handing::unpacking_nothing();

    let started = crate::app::project::renewed(&machine.ctx, &[], &[], |gone| gone).await;

    assert!(started.is_ok(), "{started:?}");
    let absent = machine.ctx.carrying.absent();
    let absent: Vec<&str> = absent.iter().map(String::as_str).collect();
    assert_eq!(absent, ["books", "deeper", "reader"]);
    let start = ["up", "--detach", "--", "books", "tv"].map(str::to_owned);
    let started = crate::app::project::without(&machine.ctx, &start);
    assert_eq!(started, ["up", "--detach", "--", "tv"]);
    let over = machine.ctx.carrying.taken();
    let said: Vec<String> = over.left_out.iter().map(LeftOut::said).collect();
    assert!(
        matches!(said.as_slice(), [first, second, third]
            if first.starts_with("books is not started: it waits for its files, ")
                && second == "reader is not started: it waits for books, which it runs through"
                && third == "deeper is not started: it waits for reader, which it runs through"),
        "one cause, said once: {said:?}"
    );
}

#[tokio::test]
async fn a_refused_service_runs_on_with_the_one_it_runs_inside_and_both_are_on_record() {
    let mut machine = running("runs-on");
    let project = PROJECT.replace(
        "    image: books:2\n",
        "    image: books:2\n    network_mode: \"service:tv\"\n",
    );
    let at = machine.project.join(crate::project::FILE);
    assert!(std::fs::write(at, project).is_ok());
    machine.ctx.seams.trees = Handing::unpacking_nothing();

    let started = crate::app::project::renewed(&machine.ctx, &[], &[], |gone| gone).await;

    assert!(started.is_ok(), "{started:?}");
    let standing = crate::app::project::left_out::standing(&machine.ctx, &[]).await;
    let standing = standing.unwrap_or_default();
    let named: Vec<(&str, bool)> = standing
        .iter()
        .map(|one| (one.service.as_str(), one.runs_on))
        .collect();
    assert_eq!(named, [("books", true), ("tv", true)], "{standing:?}");
    assert!(machine.standing.of("books").is_some() && machine.standing.of("tv").is_some());
}

#[tokio::test]
async fn what_runs_in_the_network_of_a_service_an_act_replaces_comes_along_and_starts_again() {
    let machine = running("beside");
    let project = PROJECT.replace(
        "    image: books:2\n",
        "    image: books:2\n    network_mode: \"service:tv\"\n",
    );
    let at = machine.project.join(crate::project::FILE);
    assert!(std::fs::write(at, project).is_ok());
    let host = ["tv".to_owned()];

    let over = crate::app::project::insiders_carried(&machine.ctx, &host).await;

    let carried: Vec<&str> = over
        .carried
        .iter()
        .map(|one| one.service.as_str())
        .collect();
    assert_eq!(carried, ["books"], "{over:?}");
    assert_eq!(machine.standing.of("books"), Some(Lifecycle::Exited));
    let again = crate::app::project::with_running_insiders(&machine.ctx, &host).await;
    assert_eq!(again, ["tv", "books"], "stopped for its files alone");
    let mut anew = machine.ctx.clone();
    anew.carrying = Arc::default();
    let others = crate::app::project::with_running_insiders(&anew, &host).await;
    assert_eq!(others, ["tv"], "one that was off stays off");
}

#[tokio::test]
async fn a_stopped_one_whose_files_cannot_come_along_keeps_no_guard_waiting_and_no_start_names_it()
{
    let mut machine = machine(
        "off",
        Standing::doing(&["books", "tv"], Lifecycle::Running),
        Handing::unpacking_nothing(),
    );
    let project = PROJECT.replace(
        "    image: books:2\n",
        "    image: books:2\n    network_mode: \"service:tv\"\n",
    );
    let at = machine.project.join(crate::project::FILE);
    assert!(std::fs::write(at, project).is_ok());
    machine.standing.does("books", Lifecycle::Exited);

    for turn in ["the first start", "a later one"] {
        machine.ctx.carrying = Arc::default();
        let taken = Mutex::new(Vec::new());
        let removing = |gone: Vec<String>| {
            if let Ok(mut taken) = taken.lock() {
                taken.extend(gone.clone());
            }
            gone
        };
        let started = crate::app::project::renewed(&machine.ctx, &[], &[], removing).await;

        assert!(started.is_ok(), "{turn}: {started:?}");
        let taken = taken.lock().map(|taken| taken.clone()).unwrap_or_default();
        assert_eq!(taken, ["tv"], "{turn}: the guard gets its change");
        let start = ["up", "--detach"].map(str::to_owned);
        let start = crate::app::project::without(&machine.ctx, &start);
        assert_eq!(start, ["up", "--detach", "--", "tv"], "{turn}");
        let said: Vec<String> = machine
            .ctx
            .carrying
            .left()
            .iter()
            .map(LeftOut::said)
            .collect();
        assert!(
            matches!(said.as_slice(), [one]
                if one.starts_with("books is not started: it waits for its files, ")),
            "{turn}: {said:?}"
        );
        let standing = crate::app::project::left_out::standing(&machine.ctx, &[]).await;
        assert_eq!(standing.map(|left| left.len()).ok(), Some(1), "{turn}");
        assert_eq!(
            machine.standing.of("books"),
            Some(Lifecycle::Exited),
            "{turn}"
        );
    }
}

/// The project with `shelf`, which waits for `books` to be healthy, and `guide`, which waits for
/// `shelf`; `shelf` from the operator's overlay where `layered`, answered beside it.
fn needing(layered: bool) -> (String, Option<String>) {
    let one = |service: &str, needs: &str| {
        format!(
            "  {service}:\n    image: {service}:1\n    depends_on:\n      {needs}:\n        \
             condition: service_healthy\n"
        )
    };
    let (shelf, guide) = (one("shelf", "books"), one("guide", "shelf"));
    if layered {
        return (
            [PROJECT, &guide].concat(),
            Some(format!("services:\n{shelf}")),
        );
    }
    ([PROJECT, &shelf, &guide].concat(), None)
}

#[tokio::test]
async fn what_needs_a_service_left_out_waits_with_it_down_a_chain_and_keeps_running_where_it_runs()
{
    for (name, runs, layered) in [
        ("needing", false, false),
        ("needing-runs", true, false),
        ("needing-layered", false, true),
    ] {
        let mut machine = created_since(name, &[]).await;
        let (project, overlay) = needing(layered);
        let at = machine.project.join(crate::project::FILE);
        assert!(std::fs::write(at, project).is_ok());
        if let Some(overlay) = overlay {
            let at = machine.project.join("overlay.yml");
            assert!(std::fs::write(&at, overlay).is_ok());
            machine.ctx.settings.overlays = vec![at];
        }
        machine.standing.lost("books");
        if runs {
            machine.standing.does("shelf", Lifecycle::Running);
        }
        machine.ctx.seams.trees = Handing::unpacking_nothing();
        let told = machine.standing.heard().len();
        let taken = Mutex::new(Vec::new());

        let started = crate::app::project::renewed(&machine.ctx, &[], &[], |gone| {
            if let Ok(mut taken) = taken.lock() {
                taken.extend(gone.clone());
            }
            gone
        })
        .await;

        assert!(started.is_ok(), "{name}: {started:?}");
        let taken = taken.lock().map(|taken| taken.clone()).unwrap_or_default();
        assert_eq!(taken, ["tv"], "{name}: no container but this one goes");
        let since: Vec<String> = machine.standing.heard().split_off(told);
        assert!(
            !since.iter().any(|one| one.contains("shelf")),
            "{name}: it is neither stopped nor started again: {since:?}"
        );
        let start = ["up", "--detach"].map(str::to_owned);
        let start = crate::app::project::without(&machine.ctx, &start);
        assert_eq!(start, ["up", "--detach", "--", "tv"], "{name}");
        let left: Vec<(String, bool, Wanted)> = machine
            .ctx
            .carrying
            .left()
            .into_iter()
            .map(|one| (one.service, one.runs_on, one.wants))
            .collect();
        let beside = |service: &str| Wanted::Beside {
            service: service.to_owned(),
        };
        assert!(
            matches!(left.as_slice(), [
                (books, false, Wanted::Files { .. }),
                (shelf, shelf_runs, for_books),
                (guide, false, for_shelf),
            ] if books == "books"
                && shelf == "shelf" && *shelf_runs == runs && *for_books == beside("books")
                && guide == "guide" && *for_shelf == beside("shelf")),
            "{name}: {left:?}"
        );
    }
}

/// No directory can be named after the path of its volume and its image makes none there, so it
/// would start without its files: it keeps its container, and that.
#[tokio::test]
async fn a_service_whose_volume_no_directory_can_be_named_after_keeps_its_container() {
    let machine = running("placeless-start");
    machine.volumes.had("books", &later(), "/");
    machine.volumes.wrote(&later(), "a.jpg", "a cover");

    let started =
        crate::app::project::renewed(&machine.ctx, &[], &["books".to_owned()], |gone| gone).await;

    assert!(started.is_ok(), "{started:?}");
    let left = machine.ctx.carrying.left();
    assert!(
        matches!(left.as_slice(), [one] if one.service == "books" && one.runs_on
            && one.said().contains("named after /")),
        "{left:?}"
    );
    assert!(machine.standing.of("books").is_some());
}
