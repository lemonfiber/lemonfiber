//! Taking the configuration off while Docker does not answer: only on a yes of its own, with a
//! file left in the place of each service's own directories until the containers are gone.

use std::sync::Arc;

use lemonfiber_core::app::{dispatch, Command, Outcome, Removing};
use lemonfiber_core::error::codes::gone::{ANOTHER_READING, NOT_BACKED_UP};
use lemonfiber_core::error::Problem;
use lemonfiber_core::ports::docker::{Health, Lifecycle};
use lemonfiber_core::stored::{Removal as Forgotten, Stored};
use lemonfiber_core::uninstall::{Removal, Tier, Uninstall};
use lemonfiber_fixtures::heard::Heard;
use lemonfiber_fixtures::support::Reporting;

use crate::laid_out::{write, Machine};

/// The project of the stack each machine here is laid out with.
const PROJECT: &str = "services:
  sonarr:
    volumes:
      - /srv/media:/data
      - ./config/sonarr:/config
  radarr:
    volumes:
      - ./config/radarr:/config
  caddy:
    volumes:
      - ./mounts/caddy/site:/site
";

/// Each place a file is left in.
const PLACES: [&str; 3] = ["config/radarr", "config/sonarr", "mounts/caddy/site"];

/// `machine` with `engine` behind it.
fn over(mut machine: Machine, engine: Reporting) -> Machine {
    machine.ctx.seams.engine = Arc::new(engine);
    machine
}

/// A machine laid out as an install lays it out, on which Docker does not answer.
fn silent(name: &str) -> Machine {
    let mut machine = Machine::laid_out(name, false);
    write(&machine.project.join("compose.generated.yml"), PROJECT);
    let library = machine.scratch.path().join("library");
    write(&library.join("media/tv/an episode.mkv"), "an episode");
    machine.ctx.settings.data_root = Some(library);
    over(machine, Reporting::absent())
}

/// What asking for a removal of the configuration comes to.
async fn asked(machine: &Machine, asked: Removing) -> Result<Uninstall, Box<Problem>> {
    match dispatch(Command::Uninstall(asked), &machine.ctx).await {
        Ok(Outcome::Uninstall(report)) => Ok(report),
        Ok(other) => unreachable!("not a removal: {other:?}"),
        Err(refused) => Err(refused),
    }
}

/// The removal of the configuration, as it is asked for.
fn configuration() -> Removing {
    Removing::surveying(Tier::Configuration)
}

/// The configuration of `machine` taken off without a backup.
async fn taken_off(machine: &Machine) -> Uninstall {
    let read = asked(machine, configuration()).await;
    let Ok(read) = read else {
        unreachable!("the removal was not read: {read:?}")
    };
    let agreed = configuration().unbacked(Some(read.manifest.agreement));
    match asked(machine, agreed).await {
        Ok(report) => report,
        Err(refused) => unreachable!("the removal was refused: {refused:?}"),
    }
}

/// What forgetting everything comes to, listed only or agreed to under the name `unseen`.
async fn forgotten(machine: &Machine, unseen: Option<String>) -> Stored {
    let asked = Command::Forget {
        confirm: false,
        unseen,
    };
    match dispatch(asked, &machine.ctx).await {
        Ok(Outcome::Stored(stored)) => stored,
        other => unreachable!("nothing was forgotten: {other:?}"),
    }
}

/// Which of [`PLACES`] a file of lemonfiber's stands in.
fn standing(machine: &Machine) -> Vec<&'static str> {
    PLACES
        .into_iter()
        .filter(|place| {
            machine
                .read(place)
                .is_some_and(|text| text.starts_with("lemonfiber put this file in the place"))
        })
        .collect()
}

#[tokio::test]
async fn without_a_yes_of_its_own_it_is_refused_naming_what_is_lost_and_both_ways_on() {
    let machine = silent("unbacked-refused");
    let read = asked(&machine, configuration()).await;
    let Ok(read) = read else {
        unreachable!("the removal was not read: {read:?}")
    };
    let lost = read.manifest.unbacked.as_ref();
    let named = lost.map(|lost| {
        let services = lost.services.iter();
        services.map(|one| one.service.as_str()).collect::<Vec<_>>()
    });
    assert_eq!(named, Some(vec!["caddy", "radarr", "sonarr"]));

    let mut name = read.manifest.agreement;
    for is_named in [false, true] {
        let yes = configuration().confirmed(true);
        let yes = yes.agreeing(is_named.then(|| name.clone()));
        let refused = asked(&machine, yes).await.err();
        let Some(refused) = refused else {
            unreachable!("the ordinary yes took the only copy")
        };
        assert_eq!(refused.code, NOT_BACKED_UP);
        assert!(
            refused.meaning.contains("caddy, radarr, sonarr"),
            "{refused:?}"
        );
        assert!(
            refused.meaning.contains("docker compose --project-name"),
            "{refused:?}"
        );
        let ways: Vec<&str> = refused
            .remedies
            .iter()
            .filter_map(|remedy| remedy.detail.as_deref())
            .collect();
        let now = asked(&machine, configuration()).await;
        name = now.map(|now| now.manifest.agreement).unwrap_or_default();
        assert_eq!(
            ways,
            [
                "lemonfiber uninstall configuration --confirm".to_owned(),
                format!("lemonfiber uninstall configuration --without-backup {name}"),
            ]
        );
    }

    let another = configuration().unbacked(Some("another".to_owned()));
    let refused = asked(&machine, another).await.err();
    assert_eq!(refused.map(|why| why.code), Some(ANOTHER_READING));
    assert_eq!(
        machine.read("config/sonarr/config.xml").as_deref(),
        Some("sonarr")
    );
}

#[tokio::test]
async fn it_leaves_a_file_in_each_services_place_and_the_library_as_it_was() {
    let machine = silent("unbacked-taken");

    let report = taken_off(&machine).await;

    let Removal::Partial {
        not_backed_up,
        left,
        ..
    } = &report.removal
    else {
        unreachable!("said to be complete: {report:?}")
    };
    assert!(not_backed_up);
    assert_eq!(left.len(), 1, "{left:?}");
    let Some(unseen) = &report.unseen else {
        unreachable!("the containers are not spoken of: {report:?}")
    };
    assert!(left.iter().all(|one| one.by_hand == unseen.clean_up));
    let places = PLACES.map(|place| machine.project.join(place).display().to_string());
    assert_eq!(unseen.in_place, places);
    assert_eq!(standing(&machine), PLACES);
    let library = machine.scratch.path().join("library");
    let episode = std::fs::read_to_string(library.join("media/tv/an episode.mkv"));
    assert_eq!(episode.ok().as_deref(), Some("an episode"));
    assert!(!machine.scratch.path().join("cfg/lemonfiber").exists());
}

#[tokio::test]
async fn a_docker_that_answers_again_has_the_backup_made_first() {
    let machine = silent("unbacked-answering");
    let read = asked(&machine, configuration()).await;
    let name = read.ok().map(|read| read.manifest.agreement);
    let machine = over(
        machine,
        Reporting::holding(&["sonarr"], Lifecycle::Exited, Health::None),
    );

    let report = asked(&machine, configuration().unbacked(name)).await;

    let Ok(report) = report else {
        unreachable!("the removal was refused: {report:?}")
    };
    let (Removal::Complete {
        not_backed_up,
        backups,
        ..
    }
    | Removal::Partial {
        not_backed_up,
        backups,
        ..
    }) = report.removal
    else {
        unreachable!("nothing was removed")
    };
    assert!(!not_backed_up);
    assert_eq!(backups.map(|left| left.archives), Some(1));
    assert_eq!(report.unseen, None);
    assert!(standing(&machine).is_empty());
}

#[tokio::test]
async fn the_library_is_not_taken_on_the_yes_for_the_configuration() {
    let machine = silent("unbacked-media");
    let media = || Removing::surveying(Tier::Media);
    let name = asked(&machine, media()).await;
    let name = name.ok().map(|read| read.manifest.agreement);
    let yes = media()
        .confirmed(true)
        .agreeing(name.clone())
        .unbacked(name.clone());

    let refused = asked(&machine, yes).await.err();
    assert_eq!(refused.map(|why| why.code), Some(NOT_BACKED_UP));
    let read = asked(&machine, media().unbacked(name)).await;
    assert!(read.is_ok_and(|read| read.removal == Removal::Surveyed));
    assert!(standing(&machine).is_empty());
}

/// A second run while Docker is still silent leaves the files; one that finds containers
/// leaves them too; the first that finds none takes them away.
#[tokio::test]
async fn the_files_go_with_the_first_act_that_finds_no_container_left() {
    let machine = silent("unbacked-again");
    let archive = machine
        .project
        .with_file_name("backups/lemonfiber-full-1.tar.gz");
    write(&archive, "an earlier archive");
    let _ = taken_off(&machine).await;

    let again = asked(&machine, configuration().confirmed(true)).await;
    assert!(again.is_ok_and(|report| report.unseen.is_some()));
    assert_eq!(standing(&machine), PLACES);

    let held = Reporting::holding(&["sonarr"], Lifecycle::Running, Health::None);
    let machine = over(machine, held);
    let held = asked(&machine, configuration().confirmed(true)).await;
    let unseen = held.as_ref().ok().and_then(|report| report.unseen.as_ref());
    assert!(unseen.is_some(), "{held:?}");
    assert_eq!(standing(&machine), PLACES);

    let none = Reporting::holding(&[], Lifecycle::Exited, Health::None);
    let machine = over(machine, none);
    let read = asked(&machine, configuration()).await;
    assert!(read.is_ok());
    assert_eq!(standing(&machine), PLACES, "a reading took them away");
    let last = asked(&machine, configuration().confirmed(true)).await;
    assert!(last.is_ok_and(|report| {
        report.unseen.is_none() && matches!(report.removal, Removal::Complete { .. })
    }));
    assert!(standing(&machine).is_empty());
    assert!(!machine.project.exists());
    assert!(archive.exists());
}

#[tokio::test]
async fn forgetting_everything_leaves_the_same_files_and_says_so_before_and_after() {
    let machine = silent("unbacked-forgotten");

    let before = forgotten(&machine, None).await;
    assert!(before.agreement.is_some());
    let agreement = before.agreement.clone();
    assert!(before
        .unseen
        .is_some_and(|unseen| unseen.in_place.is_empty() && !unseen.clean_up.is_empty()));

    let after = forgotten(&machine, agreement).await;

    assert!(matches!(after.removal, Forgotten::Done { ref left, .. } if left.is_empty()));
    assert_eq!(
        after.unseen.map(|unseen| unseen.in_place.len()),
        Some(PLACES.len())
    );
    assert_eq!(standing(&machine), PLACES);
    let listed = dispatch(Command::Stored, &machine.ctx).await;
    let Ok(Outcome::Stored(listed)) = listed else {
        unreachable!("nothing was listed: {listed:?}")
    };
    assert!(listed.services.is_empty(), "{:?}", listed.services);
}

/// A restore takes the files away and puts each service's own back; what somebody put in one
/// of their places refuses it, with every other file left standing.
#[tokio::test]
async fn a_restore_takes_the_files_away_and_leaves_what_is_not_lemonfibers() {
    let machine = Machine::laid_out("unbacked-restored", false);
    write(&machine.project.join("compose.generated.yml"), PROJECT);
    let taken = machine.taken(None).await;
    let machine = over(machine, Reporting::absent());
    let _ = taken_off(&machine).await;
    let stopped = Reporting::holding(&["sonarr"], Lifecycle::Exited, Health::None);
    let machine = over(machine, stopped);
    write(&machine.project.join("config/radarr"), "somebody's own");

    let refused = machine.asked_back(&taken.path).await.err();
    assert!(refused.is_some_and(|why| {
        why.detail
            .is_some_and(|detail| detail.ends_with("config/radarr"))
    }));
    assert_eq!(standing(&machine), ["config/sonarr", "mounts/caddy/site"]);
    assert_eq!(
        machine.read("config/radarr").as_deref(),
        Some("somebody's own")
    );

    assert!(std::fs::remove_file(machine.project.join("config/radarr")).is_ok());
    machine.put_back(&taken.path).await;

    assert_eq!(
        machine.read("config/sonarr/config.xml").as_deref(),
        Some("sonarr")
    );
    assert!(standing(&machine).is_empty());
    assert!(machine.aside().is_empty(), "{:?}", machine.aside());
}

/// Where a service's directory would not go, no file can stand in for it: both removals name
/// that place beside what else stays.
#[cfg(unix)]
#[tokio::test]
async fn a_directory_that_would_not_go_is_named_as_a_place_without_a_file() {
    use std::os::unix::fs::PermissionsExt as _;
    for is_everything in [false, true] {
        let machine = silent(&format!("unbacked-stuck-{is_everything}"));
        let at = machine.project.join("config/sonarr");
        let locked = at.join("MediaCover/1");
        let mode = |mode| {
            let set = std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(mode));
            assert!(set.is_ok(), "{set:?}");
        };
        let agreement = if is_everything {
            forgotten(&machine, None).await.agreement
        } else {
            None
        };

        mode(0o500);
        let (left, unseen) = if is_everything {
            let report = forgotten(&machine, agreement).await;
            let Forgotten::Done { left, .. } = report.removal else {
                unreachable!("nothing was forgotten")
            };
            let left: Vec<String> = left.into_iter().map(|one| one.at).collect();
            (left, report.unseen)
        } else {
            let report = taken_off(&machine).await;
            let Removal::Partial { left, .. } = report.removal else {
                unreachable!("said to be complete")
            };
            let why = "no file could be left here";
            let named = left.into_iter().filter(|one| one.why.contains(why));
            (named.map(|one| one.name).collect(), report.unseen)
        };
        mode(0o700);

        let at = at.display().to_string();
        assert!(left.contains(&at), "{is_everything}: {left:?}");
        assert!(unseen.is_some_and(|unseen| !unseen.in_place.contains(&at)));
        assert!(!standing(&machine).contains(&"config/sonarr"));
    }
}

/// What somebody put in one of the places since is said when the files are taken away, and stays
/// until something it is told to take goes there.
#[tokio::test]
async fn what_somebody_put_in_a_place_is_said_when_the_files_go() {
    let mut machine = silent("unbacked-somebodys");
    let _ = taken_off(&machine).await;
    write(&machine.project.join("config/radarr"), "somebody's own");
    let heard = Arc::new(Heard::default());
    machine.ctx = machine
        .ctx
        .with_narrator(Arc::clone(&heard) as Arc<dyn lemonfiber_core::ports::Narrator>);
    let machine = over(
        machine,
        Reporting::holding(&[], Lifecycle::Exited, Health::None),
    );

    let _ = asked(&machine, configuration().confirmed(true)).await;

    let theirs = machine.project.join("config/radarr").display().to_string();
    let said = heard.said();
    assert!(
        said.iter()
            .any(|line| line.contains("It stays") && line.contains(&theirs)),
        "{said:?}"
    );
}
