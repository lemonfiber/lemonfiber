//! What the last boot left, said once at the next thing the operator does.

use super::CHECK;
use crate::alert::{Alert, Moment};
use crate::app::Ctx;
use crate::condition::Condition;

/// Say what the last boot left, once, at the next thing the operator does.
///
/// The other half of the requirement, and the half a log file cannot do: a boot that
/// failed at four in the morning is a thing nobody was there for, so the only moment
/// it can reach them is the next one they are present at. Said through the narrator
/// rather than folded into the answer of whatever they typed, because it is not about
/// what they asked for — and every surface has one, so all three say it.
///
/// Once. The outbox records which spell of this fault the operator has been told
/// about, so a machine that has been failing to come back for a fortnight says so at
/// the next interaction and then stops, rather than prefixing every command they type
/// for a fortnight.
pub(crate) async fn reported(ctx: &Ctx) {
    // A rehearsal changes nothing, and marking an alert delivered is a change.
    if ctx.dry_run {
        return;
    }
    let conditions = crate::app::conditions::load(ctx);
    let Some(condition) = conditions.get(CHECK) else {
        return;
    };
    let mut outbox = crate::app::outbox::load(ctx);
    if !condition.is_worth_saying(outbox.told(CHECK)) {
        return;
    }
    outbox.owe(vec![owed(condition)]);
    ctx.narrator.say(&said(condition)).await;
    // Delivered because the narrator cannot fail: whatever else happens, the operator
    // has the sentence and the outbox has the history of its having been given.
    outbox.delivered(&|_| condition.recurrences);
    crate::app::outbox::save(ctx, &outbox);
}

/// The alert a standing boot failure amounts to.
fn owed(condition: &Condition) -> Alert {
    Alert {
        id: Some(Alert::named(CHECK, condition.recurrences)),
        check: CHECK.to_owned(),
        kind: condition.kind.clone(),
        notification: crate::alert::Notification::of(&condition.kind, condition.severity),
        moment: Moment::Onset,
        severity: condition.severity,
        summary: condition.summary.clone(),
        meaning: condition.meaning.clone(),
        remedies: condition.remedies.clone(),
        affected: vec![CHECK.to_owned()],
        exit: condition.exit,
    }
}

/// The sentence itself: what happened, when it started happening, and what puts it right.
///
/// The date is the point. "The stack did not come back" is a thing to look into this
/// morning; "the stack has not come back since the fourteenth" is a fortnight of
/// downloads that never happened, and the two lead to different afternoons.
fn said(condition: &Condition) -> String {
    let way = condition.remedies.first().map(|remedy| {
        let command = (remedy.detail.iter())
            .map(|command| format!(" ({command})"))
            .collect::<String>();
        format!(". {}{command}", remedy.action)
    });
    format!(
        "at the last restart of this machine, {} (first seen {}){}",
        condition.summary,
        condition.since,
        way.unwrap_or_default()
    )
}
