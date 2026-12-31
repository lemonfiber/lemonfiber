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
            reaching: Vec::new(),
            approvals: Vec::new(),
            plugin: "jellyfin".to_owned(),
            offer: Some("a-part".to_owned()),
            why: None,
        }],
        offer: Some("the-offer".to_owned()),
        coming: Vec::new(),
        restarts: Vec::new(),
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
            reaching: Vec::new(),
            approvals: Vec::new(),
            plugin: "jellyfin".to_owned(),
            offer: None,
            why: Some("its tree could not be written".to_owned()),
        }],
        offer: None,
        coming: Vec::new(),
        restarts: Vec::new(),
    });
    assert!(
        said.contains("nothing was written or started — an install could not be read"),
        "{said}"
    );
    assert!(said.contains("its tree could not be written"), "{said}");
    assert!(!said.contains("--offer"), "{said}");
}

/// A start that would start others again names them beside what it offers to install.
#[test]
fn a_start_with_an_offer_names_what_it_starts_again() {
    let said = unstarted_over(Offline {
        installs: vec![InstallOffered {
            taking: Vec::new(),
            reaching: Vec::new(),
            approvals: Vec::new(),
            plugin: "jellyfin".to_owned(),
            offer: Some("a-part".to_owned()),
            why: None,
        }],
        offer: Some("the-offer".to_owned()),
        coming: Vec::new(),
        restarts: vec!["guard".to_owned(), "client".to_owned()],
    });
    assert!(said.contains("also starts guard, client again"), "{said}");
}

/// What a first setup says of a start over `install` that nobody agreed to.
fn first_over(install: InstallOffered, offer: Option<&str>) -> String {
    let plan = crate::render::fixtures::a_plan("tv", Vec::new());
    super::unstarted(&unstarted(
        "up",
        plan,
        Offline {
            installs: vec![install],
            offer: offer.map(str::to_owned),
            coming: Vec::new(),
            restarts: Vec::new(),
        },
    ))
    .map(|lines| lines.text())
    .unwrap_or_default()
}

/// A first setup names the whole command that installs and starts, each approval as a shell
/// takes it, on a line of its own.
#[test]
fn a_first_setup_names_the_whole_command_that_goes_on() {
    let said = first_over(
        InstallOffered {
            taking: Vec::new(),
            reaching: Vec::new(),
            approvals: vec!["render@jellyfin".to_owned(), "two words@door".to_owned()],
            plugin: "jellyfin".to_owned(),
            offer: Some("a-part".to_owned()),
            why: None,
        },
        Some("the-offer"),
    );
    assert!(
        said.lines().any(|line| line
            == "  lemonfiber up tv --offer the-offer --approve render@jellyfin \
                --approve \"two words@door\""),
        "{said}"
    );
    assert!(said.ends_with("  lemonfiber seed"), "{said}");
}

/// A first setup whose install could not be read says why, and names the start to run once
/// that is put right, with no offer.
#[test]
fn a_first_setup_whose_install_could_not_be_read_names_the_start_alone() {
    let said = first_over(
        InstallOffered {
            taking: Vec::new(),
            reaching: Vec::new(),
            approvals: Vec::new(),
            plugin: "jellyfin".to_owned(),
            offer: None,
            why: Some("its tree could not be written".to_owned()),
        },
        None,
    );
    assert!(said.contains("its tree could not be written"), "{said}");
    assert!(
        said.lines().any(|line| line == "  lemonfiber up tv"),
        "{said}"
    );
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
        reaching: Vec::new(),
        approvals: Vec::new(),
        plugin: "jellyfin".to_owned(),
        service: "jellyfin".to_owned(),
        interrupts: Vec::new(),
        configured_by: None,
        from: None,
        shipped_in: None,
        withdrawn: None,
        changes: Vec::new(),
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
        reaching: Vec::new(),
        interrupts: Vec::new(),
        approvals: Vec::new(),
        plugin: "unpackerr".to_owned(),
        service: "unpackerr".to_owned(),
        configured_by: Some("unpackerr-adapter".to_owned()),
        from: None,
        shipped_in: None,
        withdrawn: None,
        changes: Vec::new(),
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
            from: None,
            taken: true,
            why: None,
            unsettled: Vec::new(),
            watched: None,
        },
        lemonfiber_core::update::run::Moved {
            plugin: "bindery".to_owned(),
            service: "bindery".to_owned(),
            from: None,
            taken: false,
            why: Some("a value it sends needs approving".to_owned()),
            unsettled: Vec::new(),
            watched: None,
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
        from: None,
        taken,
        why: why.map(str::to_owned),
        unsettled: Vec::new(),
        watched: None,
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
            reaching: Vec::new(),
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
        interrupts: Vec::new(),
        configured_by: None,
        from: None,
        shipped_in: None,
        withdrawn: None,
        changes: Vec::new(),
        taking: vec![render_for_jellyfin()],
        reaching: Vec::new(),
        approvals: vec!["render@jellyfin".to_owned()],
    }])
    .text();
    assert!(
        said.contains("approve with --approve render@jellyfin"),
        "{said}"
    );
}

/// A plugin that is behind says the copy it runs, where that came from, what taking the
/// update changes, and that nothing stops until then.
#[test]
fn a_plugin_that_is_behind_says_what_it_runs_and_what_updating_it_changes() {
    let mut one = MoveOffered {
        plugin: "seerr".to_owned(),
        service: "seerr".to_owned(),
        interrupts: vec!["seerr".to_owned(), "seerr-adapter".to_owned()],
        configured_by: None,
        from: Some("0.19.2".to_owned()),
        shipped_in: Some("0.19.2".to_owned()),
        withdrawn: Some("it handed out its key".to_owned()),
        changes: vec![lemonfiber_core::update::Change {
            service: "seerr".to_owned(),
            current: "3.2.0".to_owned(),
            target: "3.3.0".to_owned(),
            jump: lemonfiber_core::migration::version::Jump::Minor,
            irreversible: true,
            refused: false,
            because: "it migrates its state".to_owned(),
        }],
        taking: Vec::new(),
        reaching: Vec::new(),
        approvals: Vec::new(),
    };
    let said = offered(std::slice::from_ref(&one)).text();

    assert!(
        said.contains("seerr is installed at 0.19.2, as lemonfiber 0.19.2 shipped it"),
        "{said}"
    );
    assert!(said.contains("keeps running as it is until then"), "{said}");
    assert!(said.contains("withdrawn"), "{said}");
    assert!(
        said.contains("stops seerr, seerr-adapter once more, after the backup"),
        "{said}"
    );
    assert!(said.contains("seerr  3.2.0 to 3.3.0"), "{said}");
    assert!(said.contains("it migrates its state"), "{said}");
    assert!(!said.contains("lemonfiber history"), "{said}");

    for change in &mut one.changes {
        change.irreversible = false;
    }
    let undoable = offered(std::slice::from_ref(&one)).text();
    assert!(
        undoable.contains("`lemonfiber history` shows the update and what undoes it"),
        "{undoable}"
    );
}

/// A plugin updated, one still to update and one that could not be say which, among the
/// guards as among the rest.
#[test]
fn a_plugin_brought_along_or_not_says_which_and_why() {
    let updated = |taken, why: Option<&str>| lemonfiber_core::update::run::Moved {
        plugin: "decline".to_owned(),
        service: "decline".to_owned(),
        from: Some("0.19.2".to_owned()),
        taken,
        why: why.map(str::to_owned),
        unsettled: Vec::new(),
        watched: None,
    };
    let every = [
        updated(true, None),
        updated(false, None),
        updated(false, Some("its update was put back")),
    ];
    for said in [super::moved(&every).text(), super::guards(&every).text()] {
        assert!(
            said.contains("Updated: decline runs the copy this release ships, in place of 0.19.2."),
            "{said}"
        );
        assert!(
            said.contains("To update: decline, installed at 0.19.2, moves to the copy"),
            "{said}"
        );
        assert!(
            said.contains("Not updated: decline stays at 0.19.2, because its update was put back."),
            "{said}"
        );
    }
}

/// The charts plugin asking to reach lemonfiber from behind its fence.
fn letting_charts_through() -> lemonfiber_core::plugin::Reaching {
    lemonfiber_core::plugin::Reaching {
        plugin: "charts".to_owned(),
        approval: "core@charts".to_owned(),
        services: vec![lemonfiber_core::plugin::ReachingService {
            service: "charts-adapter".to_owned(),
            needs: "metrics.render".to_owned(),
        }],
    }
}

/// An update that has a service reach lemonfiber from behind its fence says which, what it
/// opens and how it is approved.
#[test]
fn an_update_letting_a_service_reach_lemonfiber_says_which_and_how_it_is_approved() {
    let said = offered(&[MoveOffered {
        plugin: "charts".to_owned(),
        service: "charts".to_owned(),
        configured_by: None,
        from: Some("0.19.2".to_owned()),
        shipped_in: None,
        withdrawn: None,
        changes: Vec::new(),
        interrupts: Vec::new(),
        taking: Vec::new(),
        reaching: vec![letting_charts_through()],
        approvals: vec!["core@charts".to_owned()],
    }])
    .text();
    for wanted in [
        "charts-adapter, to ",
        "Everything else stays closed",
        "--approve core@charts",
        "lemonfiber credentials revoke charts core takes it back later",
    ] {
        assert!(said.contains(wanted), "{wanted}: {said}");
    }
}

/// A plugin no start installs says so, rather than that its install could not be read.
#[test]
fn a_plugin_no_start_installs_says_why_and_names_no_approval_to_answer_with() {
    let said = installing(
        &[InstallOffered {
            plugin: "charts".to_owned(),
            offer: None,
            why: Some("only you approve that".to_owned()),
            taking: Vec::new(),
            reaching: vec![letting_charts_through()],
            approvals: Vec::new(),
        }],
        None,
    )
    .text();
    assert!(
        said.contains("no start installs it: only you approve that")
            && !said.contains("could not be read"),
        "{said}"
    );
}
