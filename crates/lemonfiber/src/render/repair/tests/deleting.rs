use lemonfiber_core::app::putting_back::{Became, Deleting, EVERYTHING};
use lemonfiber_core::journal::{Action, Undo};

use super::super::{reversed, Reversal};
use super::putting_back;

/// The files a run deletes are named with their title and number, and with whatever brought
/// them there, before it is done and after.
#[test]
fn an_undo_says_how_many_files_go_with_which_title() {
    let deleting = |became| Deleting {
        target: "lidarr".to_owned(),
        unit: lemonfiber_core::collected::Unit::Music(
            lemonfiber_core::ports::service::MusicUnit::Album,
        ),
        title: "Kind of Blue".to_owned(),
        reference: "mbid-kind-of-blue".to_owned(),
        files: Some(12),
        bytes: Some(356_515_840),
        uncounted: None,
        became,
        at: Vec::new(),
    };
    let said = |rehearsed, deletes| {
        reversed(&Reversal {
            deletes,
            rehearsed,
            ..putting_back(
                vec![Undo {
                    target: ".env".to_owned(),
                    action: Action::Restore {
                        key: "PORT".to_owned(),
                        value: Some("8080".to_owned()),
                        wrote: "6881".to_owned(),
                    },
                }],
                Vec::new(),
            )
        })
        .text()
    };
    let before = said(true, vec![deleting(None)]);
    assert!(
        before.contains("Would delete files, and asks a yes of its own for it:")
            && before.contains("the album Kind of Blue: 12 files, 340.0 MiB.")
            && before.contains(EVERYTHING),
        "{before}"
    );
    let after = said(
        false,
        vec![deleting(Some(Became::Kept {
            files: 3,
            bytes: 1 << 20,
        }))],
    );
    assert!(
        after.contains("The files that went with it:")
            && after.contains("Kind of Blue: 3 files, 1.0 MiB still there"),
        "{after}"
    );
    assert!(!said(false, Vec::new()).contains("The files that went with it"));
}
