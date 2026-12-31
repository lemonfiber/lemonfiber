//! Whom an undo names since their older password works again, and to whom.

use std::path::Path;
use std::sync::Arc;

use lemonfiber_fixtures::heard::Heard;
use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::support::Reporting;

use super::undoing::{holding_accounts, last, moved};
use crate::app::putting_back::{undo, Reversal};
use crate::app::{dispatch, Command, Ctx};
use crate::ports::docker::{Health, Lifecycle};
use crate::test_support::media;

/// What is said of somebody whose older password works again.
const AGAIN: &str = "the older one opens";

/// An undo on the machine `name`, whose media server answers `changed` where it is asked whose
/// password was changed: what it answers, what was narrated meanwhile, and the machine.
async fn undone(name: &str, changed: Answer) -> (Reversal, Vec<String>, Ctx) {
    let (mut ctx, _) = holding_accounts(moved(name).await);
    media::moved_in(&ctx);
    ctx.seams.engine = Arc::new(
        Reporting::holding(&["komga"], Lifecycle::Running, Health::Healthy)
            .alongside(media::running()),
    );
    let mut ada = media::member("a7f3", "Ada", true);
    ada.access.administrator = true;
    let all = media::answered(&[&ada]);
    let mut routes = vec![
        (media::identity("household"), vec![all]),
        (media::identity("passwords_changed"), vec![changed]),
    ];
    routes.extend(media::household(&[], &ada, &[]));
    routes.push(("/api/v1/libraries", vec![Answer::reply(200, "[]")]));
    let heard = Arc::new(Heard::default());
    let ctx = ctx
        .with_http(Fake::by_path_in_turn(routes))
        .with_narrator(heard.clone());
    let undone = undo(&ctx, last(&ctx)).await;
    let undone = undone.unwrap_or_else(|why| unreachable!("the undo goes through: {why:?}"));
    (undone, heard.said(), ctx)
}

/// Whether a file beneath `at` holds `text`.
fn is_kept(at: &Path, text: &str) -> bool {
    let entries = std::fs::read_dir(at).into_iter().flatten().flatten();
    entries.map(|one| one.path()).any(|path| {
        if path.is_dir() {
            is_kept(&path, text)
        } else {
            std::fs::read(&path).is_ok_and(|held| String::from_utf8_lossy(&held).contains(text))
        }
    })
}

/// The name is in the undo's own answer and nowhere else: not in what is narrated, not in the
/// history, and in no file, so in no backup, no bundle and nothing read from one later.
#[tokio::test(start_paused = true)]
async fn an_undo_names_whose_older_password_works_in_its_own_answer_alone() {
    let changed = serde_json::json!({
        "reaches_back": true,
        "changed": [{ "member": "a7f3", "at": null }],
    });
    let (undone, heard, ctx) = undone("naming-whose", media::answered(&changed)).await;

    let named: Vec<&str> = undone
        .noted
        .iter()
        .filter(|one| one.because.why().contains(AGAIN))
        .map(|one| one.target.as_str())
        .collect();
    assert_eq!(named, ["Ada"]);
    assert!(
        heard
            .iter()
            .all(|line| !line.contains(AGAIN) && !line.contains("Ada")),
        "{heard:?}"
    );
    let history = dispatch(Command::History, &ctx).await;
    let history = history.unwrap_or_else(|why| unreachable!("the history is read: {why:?}"));
    let history = serde_json::to_string(&history).unwrap_or_default();
    assert!(!history.is_empty() && !history.contains(AGAIN) && !history.contains("Ada"));
    let env_file = ctx.settings.env_file.clone().unwrap_or_default();
    let Some(home) = env_file.parent() else {
        unreachable!("the machine keeps its files somewhere")
    };
    assert!(is_kept(home, "komga"), "nothing was looked through");
    assert!(!is_kept(home, AGAIN));
}

/// A record of changes that cannot be read is said to tell nothing, never that nobody changed one,
/// and does not stop the undo.
#[tokio::test(start_paused = true)]
async fn an_undo_that_cannot_tell_whose_password_changed_says_so() {
    let (undone, _, _) = undone("naming-untold", media::refusing()).await;

    let mut noted = undone.noted.iter();
    let said = noted.find(|one| one.because.why().contains("whose password was changed"));
    let because = said.map(|one| one.because.why()).unwrap_or_default();
    assert!(because.contains("did not say"), "{:?}", undone.noted);
    assert!(because.contains("nobody can be named"), "{because}");
    assert!(undone
        .noted
        .iter()
        .all(|one| !one.because.why().contains(AGAIN)));
}
