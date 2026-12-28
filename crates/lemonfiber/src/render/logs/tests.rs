use lemonfiber_core::app::exporting::{Exported, UNREPLACED};

use super::exported;

#[test]
fn an_export_says_where_it_went_or_would_have_gone() {
    let written = Exported {
        path: "lemonfiber-logs-1-1.txt".to_owned(),
        rehearsed: false,
        unreplaced: lemonfiber_core::app::exporting::UNREPLACED.to_owned(),
    };
    assert_eq!(
        exported(&written).text(),
        format!("written to lemonfiber-logs-1-1.txt. {UNREPLACED}")
    );
    let rehearsed = Exported {
        rehearsed: true,
        ..written
    };
    assert_eq!(
        exported(&rehearsed).text(),
        format!("would be written to lemonfiber-logs-1-1.txt. {UNREPLACED}")
    );
}
