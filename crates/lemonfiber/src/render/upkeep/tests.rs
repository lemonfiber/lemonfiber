use lemonfiber_core::app::upkeep::UpkeepReport;
use lemonfiber_core::bandwidth::{weigh, Measured};
use lemonfiber_core::model::UpdateReport;

use super::upkept;

fn woke(read: bool) -> UpkeepReport {
    UpkeepReport {
        line: read.then(|| weigh(&Measured::default())),
        unread: (!read).then(|| "no stack is set up here".to_owned()),
        update: UpdateReport {
            running: "0.13.0".to_owned(),
            offered: Some("0.13.0".to_owned()),
            ..UpdateReport::default()
        },
        rehearsed: true,
    }
}

#[test]
fn a_wake_that_read_the_line_shows_it_and_then_where_this_copy_stands() {
    let said = upkept(&woke(true)).text();
    let placed = (said.find("The line —"), said.find("lemonfiber 0.13.0"));
    assert!(
        matches!(placed, (Some(line), Some(copy)) if line < copy),
        "{said}"
    );
}

#[test]
fn a_wake_that_could_not_read_the_line_says_why() {
    let said = upkept(&woke(false)).text();
    assert!(
        said.starts_with("The line could not be read: no stack is set up here"),
        "{said}"
    );
    assert!(said.contains("lemonfiber 0.13.0"), "{said}");
}
