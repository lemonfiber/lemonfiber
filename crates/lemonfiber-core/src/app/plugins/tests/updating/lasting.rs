//! An update undone long after it: what the change record keeps for it, and what the undo says
//! goes unfilled.

use std::sync::Arc;

use lemonfiber_fixtures::heard::Heard;

use super::super::{journalled, on};
use super::keeping::{EARLIER, held, kept};
use super::undoing::{last, moved};
use crate::app::Ctx;
use crate::app::plugins::aside;
use crate::app::plugins::tests::undo;
use crate::instant::{DAY, Instant};
use crate::journal::{Change, Kind, RUNS_KEPT};

/// `many` runs of another act on `ctx`'s record, the first at `from`.
fn acted(ctx: &Ctx, from: Instant, many: usize) {
    let journal = crate::app::targets::layout(ctx).map(|paths| paths.journal());
    let journal = journal.unwrap_or_default();
    for at in (0_u64..).take(many) {
        let change = Change {
            at: from.later(at),
            operation: "apply".to_owned(),
            target: ".env".to_owned(),
            kind: Kind::Restarted {
                service: "sonarr".to_owned(),
            },
        };
        assert!(crate::app::recover::journalled(&journal, &[change]).is_ok());
    }
}

/// The machine updated, the version before it kept for `days`.
async fn kept_for(name: &str, days: &str) -> (Ctx, Instant) {
    let ctx = moved(name).await;
    crate::test_support::settings_recorded(&ctx, &[("LEMONFIBER_PLUGIN_UNDO_DAYS", days)]);
    let at = last(&ctx).unwrap_or_else(|| unreachable!("the update is on the record"));
    (ctx, at)
}

/// Whether `ctx`'s record holds the update made at `at`.
fn recorded(ctx: &Ctx, at: Instant) -> bool {
    journalled(ctx).iter().any(|change| change.at == at)
}

/// More acts than the record keeps leave an update undoable for the days set, and once they
/// are over both its run and the version before it go.
#[tokio::test]
async fn an_update_can_be_undone_for_its_days_however_many_acts_came_after_it() {
    let (ctx, at) = kept_for("lasting-days", "30").await;
    acted(&ctx, at.later(60), RUNS_KEPT + 5);
    aside::swept(&ctx);
    assert_eq!(kept(&ctx), vec!["komga"]);

    let back = undo(&ctx, Some(at)).await;

    assert!(back.is_ok(), "{back:?}");
    assert_eq!(on(&ctx).await.as_deref(), Some("1.2.0"));
    assert_eq!(held(&ctx).as_deref(), Some(EARLIER));

    let (mut ctx, at) = kept_for("lasting-over", "3").await;
    acted(&ctx, at.later(60), RUNS_KEPT);
    assert!(recorded(&ctx, at));
    let over = at.later(3 * DAY);
    ctx.seams.clock = lemonfiber_fixtures::ports::Stopped::at(over.seconds());
    acted(&ctx, over, 1);
    aside::swept(&ctx);
    assert!(!recorded(&ctx, at) && kept(&ctx).is_empty());
}

/// Settings and a plugin record that cannot be read let no update go.
#[tokio::test]
async fn an_update_stays_on_the_record_while_what_is_set_cannot_be_read() {
    let (ctx, at) = kept_for("lasting-unread", "30").await;
    let beside = |name| crate::app::targets::beside_env(&ctx, name).unwrap_or_default();
    let settings = beside(crate::config::paths::SETTINGS);
    for unread in [beside(crate::config::paths::PLUGINS), settings] {
        assert!(std::fs::write(unread, "not a record").is_ok());
    }

    acted(&ctx, at.later(60), RUNS_KEPT + 5);

    assert!(recorded(&ctx, at));
}

/// A capability only the newer version fills is named by the rehearsal of the undo, before
/// the undo stops anything, and in what it came to.
#[tokio::test]
async fn an_undo_names_what_nothing_fills_once_the_earlier_version_is_on() {
    let ctx = moved("lasting-unfilled").await;
    let record = crate::app::plugins::kept_at(&ctx).unwrap_or_default();
    let text = std::fs::read_to_string(&record).unwrap_or_default();
    let mut register: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
    let filled = register.pointer_mut("/installed/0/provides");
    assert!(filled.is_some(), "{text}");
    if let Some(filled) = filled {
        *filled = serde_json::json!(["shelf.only"]);
    }
    assert!(std::fs::write(&record, register.to_string()).is_ok());
    let heard = Arc::new(Heard::default());
    let ctx = ctx.with_narrator(heard.clone());
    let named = |undone: crate::app::putting_back::Reversal| {
        let mut noted = undone.noted.into_iter();
        noted.any(|one| {
            one.target == "shelf.only" && one.because.why().contains("komga is on 1.2.0")
        })
    };

    let rehearsed = undo(&ctx.clone().rehearsing(), last(&ctx)).await;
    assert_eq!(rehearsed.ok().map(named), Some(true));
    assert_eq!(on(&ctx).await.as_deref(), Some("1.3.0"));

    let undone = undo(&ctx, last(&ctx)).await;
    assert_eq!(undone.ok().map(named), Some(true));
    let said = heard.said();
    let stopping = said
        .iter()
        .find(|line| line.starts_with("putting komga back"));
    assert!(
        stopping.is_some_and(|line| line.contains("nothing fills shelf.only")
            && line.contains("komga: stopped until 1.2.0 is on")),
        "{said:?}"
    );
}
