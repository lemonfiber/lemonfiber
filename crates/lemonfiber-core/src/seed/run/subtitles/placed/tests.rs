use std::path::PathBuf;
use std::sync::Arc;

use lemonfiber_fixtures::heard::Heard;
use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::ports::Stopped;

use super::super::forgetting::forget_settled;
use super::super::handing::{read_kept, update};
use super::super::testing::{stack, television_at};
use crate::app::Ctx;
use crate::instant::{HOUR, Instant, MINUTE};
use crate::ports::http::Http as _;
use crate::ports::media::Kind;
use crate::ports::service::{
    CuratorId, FoundItem, StandingSubtitle, SubtitlePlacement, SubtitledItem,
};
use crate::test_support::adapted::{answered, asked_at, refusing, taken, unavailable};
use crate::test_support::curators::{TELEVISION, curating};
use crate::test_support::subtitles::{self, operation, unsupported, watching_at};

/// The subtitle the finder placed for item 2, as it names it.
const PLACED: &str = "/data/media/tv/Two/Two - S01E01.en.srt";

/// What the finder wrote into it.
const WRITTEN: &[u8] = b"1\n00:00:01,000 --> 00:00:02,000\ncaf\xe9\n";

/// A stack whose data root is on this machine, and a finder's answers over it.
struct House {
    ctx: Ctx,
    root: PathBuf,
    heard: Arc<Heard>,
}

impl House {
    fn named(name: &str) -> Self {
        let mut ctx = stack(name);
        let env = ctx.settings.env_file.clone().unwrap_or_default();
        let root = env.with_file_name("library");
        let recorded = std::fs::read_to_string(&env).unwrap_or_default();
        let written = std::fs::write(&env, format!("{recorded}DATA_ROOT={}\n", root.display()));
        assert!(written.is_ok());
        let heard = Arc::new(Heard::default());
        ctx = ctx.with_narrator(heard.clone());
        let house = Self { ctx, root, heard };
        house.write(PLACED, WRITTEN);
        house
    }

    fn at(&self, file: &str) -> PathBuf {
        self.root.join(file.trim_start_matches("/data/"))
    }

    fn write(&self, file: &str, holds: &[u8]) {
        let at = self.at(file);
        let made = at.parent().map(std::fs::create_dir_all);
        assert!(made.is_some_and(|made| made.is_ok()));
        assert!(std::fs::write(at, holds).is_ok());
    }

    fn finder(
        &self,
        placements: Vec<Answer>,
        libraries: Vec<Answer>,
        forgets: Vec<Answer>,
    ) -> Arc<Fake> {
        let (host, port) = television_at(&self.ctx);
        Fake::by_path_in_turn(vec![
            (curating(TELEVISION, "library"), libraries),
            (
                operation("watching"),
                vec![answered(&watching_at(&host, port))],
            ),
            (operation("placements"), placements),
            (operation("forget"), forgets),
            ("", vec![refusing()]),
        ])
    }

    async fn passes(&self, http: &Arc<Fake>, seconds: &[u64]) {
        for at in seconds {
            let mut ctx = self.ctx.clone().with_http(http.clone());
            ctx.seams.clock = Stopped::into_today(*at);
            forget_settled(&ctx).await;
        }
    }

    fn remembered(&self) -> Vec<String> {
        read_kept(&self.ctx)
            .placed
            .into_values()
            .flat_map(std::collections::BTreeMap::into_keys)
            .collect()
    }
}

/// A library holding each of `held`, by its id and its catalogue reference.
fn library(held: &[(i64, Option<i64>)]) -> Answer {
    let found: Vec<FoundItem> = held
        .iter()
        .map(|(id, reference)| FoundItem {
            id: CuratorId::integer(*id),
            title: format!("title {id}"),
            year: None,
            monitored: true,
            has_file: Some(true),
            reference: *reference,
        })
        .collect();
    answered(&found)
}

/// Both titles held, and then only the first.
fn dropped() -> Vec<Answer> {
    vec![
        library(&[(1, Some(100)), (2, Some(200))]),
        library(&[(1, Some(100))]),
    ]
}

fn standing(which: Kind, item: i64, file: &str, at: u64) -> StandingSubtitle {
    StandingSubtitle {
        item: SubtitledItem {
            which,
            id: CuratorId::integer(item),
            episode: None,
        },
        placement: SubtitlePlacement {
            language: "en".to_owned(),
            provider: "podnapisi".to_owned(),
            file: file.to_owned(),
        },
        at: Instant::from_seconds(at),
    }
}

fn placed() -> Answer {
    answered(&[standing(Kind::Tv, 2, PLACED, 1)])
}

fn nothing() -> Answer {
    answered(&Vec::<StandingSubtitle>::new())
}

fn asks_of(http: &Fake, asked: &str) -> usize {
    asked_at(&http.requests(), operation(asked)).len()
}

#[tokio::test]
async fn what_was_placed_for_a_title_the_finder_dropped_too_is_removed_and_nothing_beside_it() {
    let house = House::named("placed-dropped");
    let own = "/data/media/tv/Two/Two - S01E01.de.srt";
    house.write(own, b"a person's own");
    let http = house.finder(
        vec![placed(), placed(), nothing()],
        dropped(),
        vec![taken()],
    );

    house.passes(&http, &[HOUR, 2 * HOUR]).await;
    assert!(house.at(PLACED).exists());

    house.passes(&http, &[3 * HOUR]).await;

    assert!(!house.at(PLACED).exists());
    assert!(house.at(own).exists());
    assert_eq!(
        house.heard.said(),
        ["removed 1 subtitle Bazarr placed for item 2, which Sonarr no longer holds"]
    );
    assert!(house.remembered().is_empty());
}

#[tokio::test]
async fn a_subtitle_changed_since_it_was_placed_stays_and_is_said_to() {
    let house = House::named("placed-changed");
    let http = house.finder(
        vec![placed(), placed(), nothing()],
        dropped(),
        vec![taken()],
    );

    house.passes(&http, &[HOUR]).await;
    house.write(PLACED, b"a person's words");
    house.passes(&http, &[2 * HOUR, 3 * HOUR]).await;

    assert!(house.at(PLACED).exists());
    assert_eq!(
        house.heard.said(),
        [
            "left 1 subtitle Bazarr placed for item 2, which Sonarr no longer holds: changed \
             since"
        ]
    );
}

#[tokio::test]
async fn a_subtitle_the_finder_no_longer_vouches_for_once_it_was_read_is_not_remembered() {
    let house = House::named("placed-once");
    let http = house.finder(vec![placed(), nothing()], dropped(), vec![taken()]);

    house.passes(&http, &[HOUR, 2 * HOUR, 3 * HOUR]).await;

    assert!(house.at(PLACED).exists());
    assert_eq!(
        house.heard.said(),
        [
            "Bazarr was asked to remove the subtitles of item 2, which Sonarr no longer holds, \
             and does not say which it removed"
        ]
    );
}

#[tokio::test]
async fn a_finder_that_cannot_say_what_it_placed_has_nothing_removed_or_said_to_be() {
    let house = House::named("placed-untold");
    let http = house.finder(vec![unsupported()], dropped(), vec![taken()]);

    house.passes(&http, &[HOUR, 2 * HOUR, 3 * HOUR]).await;

    assert!(house.at(PLACED).exists());
    assert_eq!(asks_of(&http, "forget"), 1);
    assert!(
        !house
            .heard
            .said()
            .iter()
            .any(|one| one.starts_with("removed"))
    );
}

#[tokio::test]
async fn the_subtitles_of_a_title_held_again_under_another_id_stay_until_that_one_goes() {
    let house = House::named("placed-again");
    let back = library(&[(1, Some(100)), (3, Some(200))]);
    let http = house.finder(
        vec![placed(), placed(), unavailable()],
        vec![
            library(&[(1, Some(100)), (2, Some(200))]),
            library(&[(1, Some(100))]),
            back,
            library(&[(1, Some(100))]),
        ],
        vec![taken()],
    );

    house.passes(&http, &[HOUR, 2 * HOUR, 3 * HOUR]).await;
    assert!(house.at(PLACED).exists());
    assert_eq!(asks_of(&http, "forget"), 0);
    assert!(house.heard.said().is_empty());

    house.passes(&http, &[4 * HOUR, 5 * HOUR]).await;
    assert!(!house.at(PLACED).exists());
    assert_eq!(
        house.heard.said(),
        ["removed 1 subtitle Bazarr placed for item 3, which Sonarr no longer holds"]
    );
}

#[tokio::test]
async fn the_subtitles_of_a_title_its_curator_gave_no_reference_are_only_the_finders_to_remove() {
    let house = House::named("placed-unreferenced");
    let http = house.finder(
        vec![placed(), placed(), nothing()],
        vec![library(&[(1, None), (2, None)]), library(&[(1, None)])],
        vec![taken()],
    );

    house.passes(&http, &[HOUR, 2 * HOUR, 3 * HOUR]).await;

    assert!(house.at(PLACED).exists());
    assert_eq!(asks_of(&http, "forget"), 1);
}

#[tokio::test]
async fn a_folder_its_curator_deleted_has_no_subtitle_said_to_be_removed() {
    let house = House::named("placed-folder-gone");
    let http = house.finder(
        vec![placed(), placed(), nothing()],
        dropped(),
        vec![taken()],
    );

    house.passes(&http, &[HOUR]).await;
    let folder = house.at(PLACED).parent().map(std::fs::remove_dir_all);
    assert!(folder.is_some_and(|removed| removed.is_ok()));
    house.passes(&http, &[2 * HOUR, 3 * HOUR]).await;

    assert!(
        house
            .heard
            .said()
            .iter()
            .all(|one| one.contains("does not say which")),
        "{:?}",
        house.heard.said()
    );
}

#[tokio::test]
async fn a_subtitle_that_cannot_be_looked_at_is_kept_and_removed_at_a_later_read() {
    let house = House::named("placed-unreadable");
    let http = house.finder(
        vec![placed(), placed(), nothing()],
        dropped(),
        vec![taken()],
    );
    let aside = house.root.with_file_name("library-away");

    house.passes(&http, &[HOUR, 2 * HOUR]).await;
    assert!(std::fs::rename(&house.root, &aside).is_ok());
    house.passes(&http, &[3 * HOUR]).await;
    assert!(std::fs::rename(&aside, &house.root).is_ok());
    assert!(std::fs::remove_file(house.at(PLACED)).is_ok());
    assert!(std::fs::create_dir(house.at(PLACED)).is_ok());
    house.passes(&http, &[4 * HOUR]).await;
    assert!(std::fs::remove_dir(house.at(PLACED)).is_ok());
    house.write(PLACED, WRITTEN);
    house.passes(&http, &[5 * HOUR]).await;

    let said = house.heard.said();
    assert_eq!(said.len(), 3, "{said:?}");
    assert!(
        said.iter().take(2).all(|one| one.starts_with(
            "could not remove 1 subtitle Bazarr placed for item 2, which Sonarr no longer \
             holds, and tries again at the next read: "
        )),
        "{said:?}"
    );
    assert!(said.last().is_some_and(|one| one.starts_with("removed 1")));
    assert!(!house.at(PLACED).exists());
}

#[tokio::test]
async fn a_subtitle_the_finder_removes_itself_is_said_to_be_removed() {
    let house = House::named("placed-finder-removes");
    let inner = house.finder(vec![placed()], dropped(), vec![taken()]);
    let (script, file) = (inner.clone(), house.at(PLACED));
    let http = Fake::handing(move |request| {
        if request.url.contains(operation("forget")) {
            let _ = std::fs::remove_file(&file);
        }
        let script = script.clone();
        Box::pin(async move { script.send(&request).await })
    });

    house.passes(&http, &[HOUR, 2 * HOUR, 3 * HOUR]).await;

    assert_eq!(
        house.heard.said(),
        ["removed 1 subtitle Bazarr placed for item 2, which Sonarr no longer holds"]
    );
}

#[tokio::test]
async fn what_was_placed_is_removed_though_the_finder_fails_or_cannot_forget() {
    for (name, forget, more) in [
        ("placed-forget-fails", unavailable(), 1),
        ("placed-forget-unsupported", unsupported(), 0),
    ] {
        let house = House::named(name);
        let http = house.finder(vec![placed(), placed(), nothing()], dropped(), vec![forget]);

        house.passes(&http, &[HOUR, 2 * HOUR, 3 * HOUR]).await;

        let said = house.heard.said();
        assert!(!house.at(PLACED).exists(), "{name}");
        assert_eq!(said.len(), 1 + more, "{said:?}");
        assert!(said.iter().skip(1).all(|one| one.contains(
            "could not be asked to remove the subtitles of item 2, which Sonarr no longer holds"
        )));
    }
}

#[tokio::test]
async fn a_subtitle_placed_again_is_remembered_as_it_stands_now() {
    let house = House::named("placed-twice");
    let again = answered(&[standing(Kind::Tv, 2, PLACED, 2)]);
    let http = house.finder(
        vec![placed(), placed(), again.clone(), again, nothing()],
        dropped(),
        vec![taken()],
    );

    house.passes(&http, &[HOUR]).await;
    house.write(PLACED, b"a better one");
    house
        .passes(&http, &[HOUR + 15 * MINUTE, 2 * HOUR, 3 * HOUR])
        .await;

    assert!(!house.at(PLACED).exists());
}

#[tokio::test]
async fn the_finder_is_asked_what_it_placed_every_quarter_of_an_hour() {
    let house = House::named("placed-paced");
    let http = house.finder(vec![nothing()], dropped(), vec![taken()]);

    house
        .passes(&http, &[HOUR, HOUR + 15 * MINUTE - 1, HOUR + 15 * MINUTE])
        .await;

    assert_eq!(asks_of(&http, "placements"), 2);
}

#[tokio::test]
async fn only_what_can_be_read_beneath_the_data_root_for_a_watched_curator_is_remembered() {
    let house = House::named("placed-elsewhere");
    let all = answered(&[
        standing(Kind::Tv, 2, PLACED, 1),
        standing(Kind::Tv, 2, "/data/media/tv/Two/absent.en.srt", 1),
        standing(Kind::Tv, 2, "/config/outside.en.srt", 1),
        standing(Kind::Movies, 2, "/data/media/movies/Film.en.srt", 1),
    ]);
    let http = house.finder(vec![all], dropped(), vec![taken()]);

    house.passes(&http, &[HOUR]).await;

    assert_eq!(house.remembered(), [PLACED]);
}

#[cfg(unix)]
#[tokio::test]
async fn a_subtitle_reached_through_a_link_is_not_remembered() {
    let house = House::named("placed-linked");
    let linked = "/data/media/tv/Two/linked.en.srt";
    assert!(std::os::unix::fs::symlink(house.at(PLACED), house.at(linked)).is_ok());
    let all = answered(&[
        standing(Kind::Tv, 2, PLACED, 1),
        standing(Kind::Tv, 2, linked, 1),
    ]);
    let http = house.finder(vec![all], dropped(), vec![taken()]);

    house.passes(&http, &[HOUR]).await;

    assert_eq!(house.remembered(), [PLACED]);
}

#[tokio::test]
async fn a_held_title_loses_what_the_finder_no_longer_answers_and_keeps_it_where_it_is_silent() {
    for (name, later, kept) in [
        ("placed-unanswered", nothing(), 0),
        ("placed-silent", unavailable(), 1),
    ] {
        let house = House::named(name);
        let http = house.finder(
            vec![placed(), placed(), later],
            vec![library(&[(1, Some(100)), (2, Some(200))])],
            vec![taken()],
        );

        house.passes(&http, &[HOUR, 2 * HOUR]).await;

        assert_eq!(house.remembered().len(), kept, "{name}");
    }
}

/// A film beside the subtitle, small enough to be read whole.
const FILM: &str = "/data/media/tv/Two/Two - S01E01.mkv";

/// The finder's plugin recorded again with the library mounted for the finder read-only.
fn read_only(ctx: &Ctx) {
    let recorded = subtitles::moved().map(|mut plugin| {
        for placed in &mut plugin.services {
            placed.fields.data_ro = true;
        }
        subtitles::MOVED.moved_in_as(ctx, plugin);
    });
    assert!(recorded.is_some());
}

#[tokio::test]
async fn a_film_the_finder_names_as_a_subtitle_survives_its_title_going() {
    let house = House::named("placed-film");
    house.write(FILM, b"a film");
    let named = answered(&[
        standing(Kind::Tv, 2, FILM, 1),
        standing(Kind::Tv, 2, PLACED, 1),
    ]);
    let http = house.finder(vec![named], dropped(), vec![taken()]);

    house.passes(&http, &[HOUR, 2 * HOUR, 3 * HOUR]).await;

    assert!(house.at(FILM).exists());
    assert!(!house.at(PLACED).exists());
}

#[tokio::test]
async fn a_film_written_into_the_record_by_hand_survives_its_title_going() {
    let house = House::named("placed-film-recorded");
    house.write(FILM, b"a film");
    let http = house.finder(
        vec![placed(), placed(), nothing()],
        dropped(),
        vec![taken()],
    );

    house.passes(&http, &[HOUR, 2 * HOUR]).await;
    update(&house.ctx, |kept| {
        for known in kept.placed.values_mut() {
            if let Some(mut one) = known.get(PLACED).cloned() {
                one.sha256 = crate::ports::digest::sha256_of(b"a film");
                known.insert(FILM.to_owned(), one);
            }
        }
    })
    .await;
    assert_eq!(house.remembered().len(), 2);
    house.passes(&http, &[3 * HOUR]).await;

    assert!(house.at(FILM).exists());
    assert!(!house.at(PLACED).exists());
}

#[tokio::test]
async fn a_finder_that_may_only_read_the_library_has_nothing_remembered_or_removed() {
    let from_the_start = House::named("placed-read-only");
    read_only(&from_the_start.ctx);
    let http = from_the_start.finder(vec![placed()], dropped(), vec![taken()]);
    from_the_start.passes(&http, &[HOUR]).await;
    assert!(from_the_start.remembered().is_empty());
    from_the_start.passes(&http, &[2 * HOUR, 3 * HOUR]).await;
    assert!(from_the_start.at(PLACED).exists());

    let since = House::named("placed-read-only-since");
    let http = since.finder(vec![placed()], dropped(), vec![taken()]);
    since.passes(&http, &[HOUR, 2 * HOUR]).await;
    assert_eq!(since.remembered(), [PLACED]);
    read_only(&since.ctx);
    since.passes(&http, &[3 * HOUR]).await;
    assert!(since.at(PLACED).exists());
}

#[tokio::test]
async fn a_subtitle_named_in_capitals_is_removed_and_one_too_large_is_not_remembered() {
    let house = House::named("placed-capitals");
    let (capitals, large) = (
        "/data/media/tv/Two/TWO.EN.SRT",
        "/data/media/tv/Two/large.en.srt",
    );
    house.write(capitals, WRITTEN);
    let over = usize::try_from(crate::ports::filesystem::READ_LIMIT).unwrap_or_default() + 1;
    house.write(large, &vec![b'a'; over]);
    let named = answered(&[
        standing(Kind::Tv, 2, capitals, 1),
        standing(Kind::Tv, 2, large, 1),
    ]);
    let http = house.finder(vec![named], dropped(), vec![taken()]);

    house.passes(&http, &[HOUR]).await;
    assert_eq!(house.remembered(), [capitals]);
    house.passes(&http, &[2 * HOUR, 3 * HOUR]).await;

    assert!(!house.at(capitals).exists());
    assert!(house.at(large).exists());
}
