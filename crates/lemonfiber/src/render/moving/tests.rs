use lemonfiber_core::app::plugins::MoveOffered;
use lemonfiber_core::app::{unstarted, InstallOffered, Offline};

use super::{installing, offered};

/// What a start that answered none of the installs `offline` offers says it did.
fn unstarted_over(offline: Offline) -> String {
    let plan = crate::render::fixtures::a_plan("library", Vec::new());
    super::unanswered(&unstarted("up", plan, offline))
        .map(|lines| lines.text())
        .unwrap_or_default()
}

/// A start with an install on offer says so, and names the offer that takes it.
#[test]
fn a_start_with_an_offer_says_how_to_answer_it() {
    let said = unstarted_over(Offline {
        installs: vec![InstallOffered {
            taking: Vec::new(),
            approvals: Vec::new(),
            plugin: "jellyfin".to_owned(),
            offer: Some("a-part".to_owned()),
            why: None,
        }],
        offer: Some("the-offer".to_owned()),
        coming: Vec::new(),
    });
    assert!(
        said.contains("nothing was written or started — an install is on offer"),
        "{said}"
    );
    assert!(said.contains("--offer the-offer"), "{said}");
}

/// A start whose install could not be read says why, and names no offer to run it with.
#[test]
fn a_start_with_no_offer_says_an_install_could_not_be_read() {
    let said = unstarted_over(Offline {
        installs: vec![InstallOffered {
            taking: Vec::new(),
            approvals: Vec::new(),
            plugin: "jellyfin".to_owned(),
            offer: None,
            why: Some("its tree could not be written".to_owned()),
        }],
        offer: None,
        coming: Vec::new(),
    });
    assert!(
        said.contains("nothing was written or started — an install could not be read"),
        "{said}"
    );
    assert!(said.contains("its tree could not be written"), "{said}");
    assert!(!said.contains("--offer"), "{said}");
}

/// Nothing on offer says nothing.
#[test]
fn nothing_on_offer_says_nothing() {
    assert!(offered(&[]).text().is_empty());
}

/// A move on offer names the part and the update that takes it.
#[test]
fn a_move_on_offer_names_the_part_and_the_reading_that_takes_it() {
    let said = offered(&[MoveOffered {
        taking: Vec::new(),
        approvals: Vec::new(),
        plugin: "jellyfin".to_owned(),
        service: "jellyfin".to_owned(),
        configured_by: None,
    }])
    .text();
    assert!(said.contains("runs jellyfin as a plugin"), "{said}");
    assert!(
        said.contains("`lemonfiber update stack` shows the move"),
        "{said}"
    );
}

/// A move whose kept part its adapter configures says what the part starts without.
#[test]
fn a_move_whose_adapter_configures_the_part_says_it_starts_without_that() {
    let said = offered(&[MoveOffered {
        taking: Vec::new(),
        approvals: Vec::new(),
        plugin: "unpackerr".to_owned(),
        service: "unpackerr".to_owned(),
        configured_by: Some("unpackerr-adapter".to_owned()),
    }])
    .text();
    assert!(
        said.contains("Until it moves, unpackerr runs without unpackerr-adapter")
            && said.contains("the credentials it reaches other services with"),
        "{said}"
    );
}

/// A move taken says the plugin now runs in the service's place, and one not taken says
/// why it still runs as the stack's own.
#[test]
fn a_move_taken_or_not_says_which_and_why() {
    let said = super::moved(&[
        lemonfiber_core::update::run::Moved {
            plugin: "jellyfin".to_owned(),
            service: "jellyfin".to_owned(),
            taken: true,
            why: None,
        },
        lemonfiber_core::update::run::Moved {
            plugin: "bindery".to_owned(),
            service: "bindery".to_owned(),
            taken: false,
            why: Some("a value it sends needs approving".to_owned()),
        },
    ])
    .text();
    assert!(
        said.contains(
            "Moved: jellyfin now runs as its plugin in the place of the stack's own jellyfin."
        ),
        "{said}"
    );
    assert!(
        said.contains("Not moved: bindery still runs as the stack's own service, because a value it sends needs approving."),
        "{said}"
    );
}

/// A guard moved says it moved for good, one still to move says which run moves it, and
/// one refused says why and that it stays on offer.
#[test]
fn a_guard_moved_still_to_move_or_refused_says_which() {
    let guard = |taken, why: Option<&str>| lemonfiber_core::update::run::Moved {
        plugin: "decline".to_owned(),
        service: "decline".to_owned(),
        taken,
        why: why.map(str::to_owned),
    };
    let said = super::guards(&[
        guard(true, None),
        guard(false, None),
        guard(false, Some("a value it sends needs approving")),
    ])
    .text();
    assert!(
        said.contains("Moved for good: decline now runs as its plugin in the place of the stack's own decline. Neither an undo nor a removal puts it back."),
        "{said}"
    );
    assert!(
        said.contains("To move: decline moves onto its plugin decline with the next run that leaves the stack running, for good and with no yes of its own."),
        "{said}"
    );
    assert!(
        said.contains("Not moved: decline still runs as the stack's own service, because a value it sends needs approving. It stays on offer"),
        "{said}"
    );
    assert!(super::guards(&[]).text().is_empty());
}

fn render_for_jellyfin() -> lemonfiber_core::plugin::Taking {
    lemonfiber_core::plugin::Taking {
        service: "jellyfin".to_owned(),
        shape: lemonfiber_core::plugin::Shape::Render,
        grants: Vec::new(),
        devices: vec!["/dev/dri".to_owned()],
        grouped: true,
        approval: "render@jellyfin".to_owned(),
    }
}

#[test]
fn an_install_on_offer_taking_a_shape_says_what_it_gives_and_answers_with_its_approval() {
    let said = installing(
        &[InstallOffered {
            plugin: "jellyfin".to_owned(),
            offer: Some("its-install".to_owned()),
            why: None,
            taking: vec![render_for_jellyfin()],
            approvals: vec!["render@jellyfin".to_owned()],
        }],
        Some(("up", "the-offer")),
    )
    .text();
    assert!(
        said.contains("approve with --approve render@jellyfin"),
        "{said}"
    );
    assert!(
        said.contains("with `--offer the-offer` --approve render@jellyfin to install"),
        "{said}"
    );
}

#[test]
fn a_move_taking_a_shape_says_what_it_gives() {
    let said = offered(&[MoveOffered {
        plugin: "jellyfin".to_owned(),
        service: "jellyfin".to_owned(),
        configured_by: None,
        taking: vec![render_for_jellyfin()],
        approvals: vec!["render@jellyfin".to_owned()],
    }])
    .text();
    assert!(
        said.contains("approve with --approve render@jellyfin"),
        "{said}"
    );
}
