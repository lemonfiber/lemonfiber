use std::path::PathBuf;
use std::sync::Arc;

use lemonfiber_fixtures::http::{Answer, Fake};

use super::super::tests::{agreed, asked, at, machine, serving, told, who, ID};
use super::{sight, Held, READS};
use crate::app::targets::connected::{recorded, Account, Connected};
use crate::app::{record, Ctx, Owning};
use crate::config::paths::CONNECTED;
use crate::error::codes::connect as codes;
use crate::model::{ConnectionFolder, FolderSight};
use crate::ports::service::{FolderSeen, LetIn};
use crate::settings::media_folder_there;
use crate::test_support::adapted::{answered, unavailable};

const FILM: &str = "Sintel (2010)/Sintel.mkv";

/// The machine `name` with the server connected and lemonfiber let in, `sees` answered as
/// `sees` says, and where its media is.
async fn connected(name: &str, sees: Answer) -> (Ctx, Arc<Fake>, PathBuf) {
    let http = serving(who(ID, true), &[]);
    let ctx = machine(name, &http, &crate::test_support::egress::ran());
    assert!(Box::pin(agreed(&ctx)).await.is_ok());
    let env = ctx.settings.env_file.clone().unwrap_or_default();
    let root = env.with_file_name("data");
    assert!(crate::config::store::set(
        &env,
        crate::config::DATA_ROOT_KEY,
        &root.display().to_string()
    )
    .is_ok());
    assert!(
        record::changed::<Option<Connected>>(&ctx, CONNECTED, &mut |kept| {
            if let Some(kept) = kept {
                kept.account = Some(Account {
                    name: "lemonfiber-a1b2c3".to_owned(),
                    id: "77".to_owned(),
                });
            }
        })
        .is_ok()
    );
    let asking = Fake::by_path(vec![(at("sees"), sees)]);
    let ctx = ctx.with_http(Arc::clone(&asking) as Arc<dyn crate::ports::http::Http>);
    (ctx, asking, root.join("media"))
}

fn seen(seen: bool, read_by: &[&str]) -> Answer {
    answered(&FolderSeen {
        seen,
        read_by: read_by.iter().map(|name| (*name).to_owned()).collect(),
        exactly: true,
    })
}

/// A film put in the folder `media_type` beneath `media`.
fn film(media: &std::path::Path, media_type: &str) {
    let at = media.join(media_type).join(FILM);
    let made = at.parent().map(std::fs::create_dir_all);
    assert!(made.is_some_and(|made| made.is_ok()));
    assert!(std::fs::write(at, "").is_ok());
}

async fn folders(ctx: &Ctx, asked: &Owning) -> Vec<ConnectionFolder> {
    let report = told(ctx, asked).await;
    report.map(|report| report.folders).unwrap_or_default()
}

fn named<'a>(folders: &'a [ConnectionFolder], media_type: &str) -> Option<&'a ConnectionFolder> {
    folders.iter().find(|one| {
        std::path::Path::new(&one.path).file_name() == Some(std::ffi::OsStr::new(media_type))
    })
}

#[tokio::test(start_paused = true)]
async fn a_folder_is_asked_about_at_its_own_path_by_a_file_that_is_in_it() {
    let (ctx, http, media) = connected("folders", seen(true, &["Films", "Mo\u{202e}vies"])).await;
    film(&media, "movies");

    let read = folders(&ctx, &Owning::Read).await;

    let movies = named(&read, "movies");
    let path = media.join("movies").display().to_string();
    assert_eq!(
        movies,
        Some(&ConnectionFolder {
            path: path.clone(),
            there: path,
            seen: FolderSight::Seen,
            libraries: vec!["Films".to_owned(), r"Mo\e2\80\aevies".to_owned()],
            compared_exactly: true,
        })
    );
    assert!(read
        .iter()
        .filter(|one| Some(*one) != movies)
        .all(|one| one.seen == FolderSight::Empty
            && one.libraries.is_empty()
            && !one.compared_exactly));
    assert!(read.len() > 1);
    let bodies: Vec<String> = asked(&http, "sees")
        .into_iter()
        .filter_map(|one| one.body)
        .collect();
    assert!(bodies.len() == 1 && bodies.iter().all(|body| body.contains(FILM)));
}

#[tokio::test(start_paused = true)]
async fn the_path_it_is_known_under_is_recorded_asked_about_and_taken_back() {
    let (ctx, http, media) = connected("folders-known", seen(false, &[])).await;
    film(&media, "movies");
    let known = Owning::Folder(" /library/ ".to_owned());

    let rehearsed = folders(&ctx.clone().rehearsing(), &known).await;
    assert_eq!(
        named(&rehearsed, "movies").map(|one| one.there.as_str()),
        Some("/library/movies")
    );
    assert_eq!(media_folder_there(&ctx), None);

    let before = recorded(&ctx);
    let said = folders(&ctx, &known).await;
    assert_eq!(
        named(&said, "movies").map(|one| (one.there.as_str(), one.seen)),
        Some(("/library/movies", FolderSight::NotSeen))
    );
    assert_eq!(media_folder_there(&ctx).as_deref(), Some("/library/"));
    assert_eq!(recorded(&ctx), before);
    assert_eq!(asked(&http, "sees").len(), http.requests().len());

    let journal = crate::app::targets::layout(&ctx)
        .and_then(|paths| std::fs::read_to_string(paths.journal()).ok())
        .unwrap_or_default();
    assert_eq!(journal.matches("LEMONFIBER_MEDIA_FOLDER_THERE").count(), 2);
    assert_eq!(folders(&ctx, &known).await, said);
    let again = crate::app::targets::layout(&ctx)
        .and_then(|paths| std::fs::read_to_string(paths.journal()).ok());
    assert_eq!(again, Some(journal));

    let run = crate::app::targets::layout(&ctx)
        .and_then(|paths| crate::app::recover::journal_at(&paths.journal()).ok())
        .and_then(|journal| journal.changes().last().map(|change| change.at));
    assert!(run.is_some());
    let undone = Box::pin(crate::app::putting_back::undo(
        &ctx,
        run,
        &crate::app::putting_back::Agreed::Unasked,
    ))
    .await;
    assert!(undone.is_ok());
    assert_eq!(media_folder_there(&ctx), None);
}

/// What the server is asked is written as its own computer writes a path, whatever this one
/// writes.
#[tokio::test(start_paused = true)]
async fn a_server_on_another_system_is_asked_as_that_system_writes_a_path() {
    for (nth, known, movies) in [
        (0, r"D:\Media", r"D:\Media\movies"),
        (1, "/library", "/library/movies"),
    ] {
        let (ctx, http, media) = connected(&format!("folders-system-{nth}"), seen(true, &[])).await;
        film(&media, "movies");

        let said = folders(&ctx, &Owning::Folder(known.to_owned())).await;

        assert_eq!(
            named(&said, "movies").map(|one| one.there.as_str()),
            Some(movies)
        );
        let written = serde_json::json!(movies).to_string();
        assert!(asked(&http, "sees")
            .into_iter()
            .filter_map(|one| one.body)
            .all(|body| body.contains(&written)));
        assert_eq!(asked(&http, "sees").len(), 1);
    }
}

#[tokio::test(start_paused = true)]
async fn a_path_that_is_no_whole_one_is_refused_and_nothing_is_kept_or_asked() {
    let (ctx, http, media) = connected("folders-refused", seen(true, &[])).await;
    film(&media, "movies");
    for path in ["media", "/srv/../etc", "/me\u{202e}dia"] {
        assert_eq!(
            told(&ctx, &Owning::Folder(path.to_owned())).await.err(),
            Some(codes::NOT_A_FOLDER)
        );
    }
    assert_eq!(media_folder_there(&ctx), None);
    assert!(http.requests().is_empty());
}

#[tokio::test(start_paused = true)]
async fn no_path_is_taken_where_nothing_is_connected() {
    let http = serving(who(ID, true), &[]);
    let ctx = machine("folders-none", &http, &crate::test_support::egress::ran());
    assert_eq!(
        told(&ctx, &Owning::Folder("/media".to_owned())).await.err(),
        Some(codes::NOT_CONNECTED)
    );
    assert!(folders(&ctx, &Owning::Read).await.is_empty());
}

/// A server that does not answer about the first folder is asked about no other, and none of
/// them reads as not seen.
#[tokio::test(start_paused = true)]
async fn a_server_that_does_not_answer_is_asked_once_and_every_folder_says_so() {
    let (ctx, http, media) = connected("folders-silent", unavailable()).await;
    let kinds = folders(&ctx, &Owning::Read).await;
    for one in &kinds {
        let kind = std::path::Path::new(&one.path).file_name();
        film(
            &media,
            kind.and_then(|kind| kind.to_str()).unwrap_or_default(),
        );
    }

    let read = folders(&ctx, &Owning::Read).await;

    assert!(read.len() > 1);
    assert!(read.iter().all(|one| one.seen == FolderSight::NotAsked));
    assert!(!asked(&http, "sees").is_empty());
    let first = read
        .first()
        .map(|one| one.there.clone())
        .unwrap_or_default();
    assert!(asked(&http, "sees")
        .into_iter()
        .filter_map(|one| one.body)
        .all(|body| body.contains(&serde_json::json!(first).to_string())));
}

#[tokio::test(start_paused = true)]
async fn a_server_that_let_nobody_in_yet_is_not_asked() {
    let http = serving(who(ID, true), &[LetIn::Waiting {}]);
    let ctx = machine(
        "folders-waiting",
        &http,
        &crate::test_support::egress::ran(),
    );
    assert!(Box::pin(agreed(&ctx)).await.is_ok());
    let env = ctx.settings.env_file.clone().unwrap_or_default();
    let root = env.with_file_name("data");
    let set = crate::config::store::set(
        &env,
        crate::config::DATA_ROOT_KEY,
        &root.display().to_string(),
    );
    assert!(set.is_ok());
    film(&root.join("media"), "movies");

    let read = folders(&ctx, &Owning::Read).await;

    assert_eq!(
        named(&read, "movies").map(|one| one.seen),
        Some(FolderSight::NotAsked)
    );
    assert!(asked(&http, "sees").is_empty());
}

#[test]
fn what_cannot_be_told_never_reads_as_not_seen() {
    let answer = |seen| FolderSeen {
        seen,
        read_by: Vec::new(),
        exactly: true,
    };
    let film = Held::File(FILM.to_owned());
    for (holds, answered, sees) in [
        (&film, Some(answer(true)), FolderSight::Seen),
        (&film, Some(answer(false)), FolderSight::NotSeen),
        (&film, None, FolderSight::NotAsked),
        (&Held::Unread, None, FolderSight::NotAsked),
        (&Held::Nothing, None, FolderSight::Empty),
    ] {
        assert_eq!(sight(holds, answered.as_ref()), sees);
    }
}

#[test]
fn the_offer_says_that_every_library_is_read_and_which_are_kept() {
    assert!(READS
        .iter()
        .any(|said| said.contains("every library on that server") && said.contains("keeps only")));
}
