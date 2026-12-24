//! A part already there before a start that does not address it: neither claimed nor
//! stopped by that start, whether it was paused or the engine could not say what it held.

use std::sync::Arc;

use lemonfiber_fixtures::support::{Question, Reporting};

use super::{answering, asked_at, claiming, ADAPTER, CLAIM};
use crate::app::engine::first::started;
use crate::app::engine::Containers;
use crate::model::FirstStart;
use crate::ports::docker::{Health, Lifecycle};

#[tokio::test(start_paused = true)]
async fn a_start_that_does_not_address_a_part_already_there_neither_claims_nor_stops_it() {
    let http = answering(&["ours"], &["ours"]);
    let machine = claiming("unrelated", http.clone());
    let mut unlisted = machine.ctx.clone();
    unlisted.seams.engine = Arc::new(Reporting::absent().refusing(&[Question::List]));
    let mut pausing = machine.ctx.clone();
    pausing.seams.engine = Arc::new(Reporting::holding(
        &["answering", ADAPTER],
        Lifecycle::Paused,
        Health::None,
    ));
    let unread = Containers::read(&unlisted).await;
    let paused = Containers::read(&pausing).await;
    assert!(unread.unread());
    assert!(!paused.unread() && paused.live("answering"));
    let elsewhere = ["elsewhere".to_owned()];

    let after_unread = started(&machine.ctx, &unread, &elsewhere).await;
    let after_paused = started(&machine.ctx, &paused, &elsewhere).await;

    assert_eq!(after_unread, FirstStart::default());
    assert_eq!(after_paused, FirstStart::default());
    assert_eq!(asked_at(&http, CLAIM), 0);
    assert!(!machine.runner.ran("stop"), "{:?}", machine.runner.seen());
}
