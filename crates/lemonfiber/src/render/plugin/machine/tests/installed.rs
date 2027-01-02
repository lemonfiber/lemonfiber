//! What an install and its rehearsal say.

use super::*;

/// A listing of `installed`, with nothing else on the page.
pub(super) fn listing(installed: Vec<Installed>) -> Installs {
    Installs {
        demand: None,
        nonconforming: Vec::new(),
        proof: None,
        rehearsed: false,
        agreement: None,
        removal: None,
        installed,
        install: None,
        update: None,
        substituted: Vec::new(),
        sources: Vec::new(),
        unvetted: None,
        guards: Vec::new(),
        unsettled: Vec::new(),
        watched: None,
        unproxied: false,
        carried_over: lemonfiber_core::model::CarriedOver::default(),
    }
}

/// One declared override, as the report states it.
fn override_of() -> Overriding {
    Overriding {
        setting: "seerr.settings".to_owned(),
        why: "a request for a comic has to reach the library that holds comics".to_owned(),
    }
}

#[test]
fn an_install_leads_with_what_it_recorded_and_says_what_it_joined() {
    let one = recorded("komga", Some(household()));
    let said = installs(&Installs {
        demand: None,
        nonconforming: Vec::new(),
        proof: None,
        rehearsed: false,
        agreement: None,
        removal: None,
        installed: vec![one.clone()],
        install: Some(Box::new(install(one, true))),
        update: None,
        substituted: Vec::new(),
        sources: Vec::new(),
        unvetted: None,
        guards: Vec::new(),
        unsettled: Vec::new(),
        watched: None,
        unproxied: false,
        carried_over: lemonfiber_core::model::CarriedOver::default(),
    })
    .text();
    assert!(said.starts_with("Installed komga 1.2.0:"), "{said}");
    assert!(said.contains("One plugin is installed:"), "{said}");
    assert!(!said.contains("Nothing was written"), "{said}");
}

/// The container is shown with the install, and it is the one the core writes.
///
/// Asserted against the core's own answer rather than against a copy of the text,
/// so this holds the renderer to showing what is generated rather than to a
/// second rendering of it that could drift. What is checked here is the framing —
/// that each line arrives indented under the install, under a heading saying what
/// it is — because that is this renderer's share of the answer and the rest is
/// the generator's.
#[test]
fn the_install_shows_the_container_that_is_written_for_it() {
    let one = recorded("komga", Some(household()));
    let said = installs(&Installs {
        demand: None,
        nonconforming: Vec::new(),
        proof: None,
        rehearsed: false,
        agreement: None,
        removal: None,
        installed: vec![one.clone()],
        install: Some(Box::new(install(one.clone(), true))),
        update: None,
        substituted: Vec::new(),
        sources: Vec::new(),
        unvetted: None,
        guards: Vec::new(),
        unsettled: Vec::new(),
        watched: None,
        unproxied: false,
        carried_over: lemonfiber_core::model::CarriedOver::default(),
    })
    .text();
    assert!(
        said.contains("The container lemonfiber writes for it"),
        "{said}"
    );
    for line in one.preview().lines() {
        assert!(said.contains(&format!("      {line}")), "{line} in {said}");
    }
    assert!(said.contains("      services:"), "{said}");
}

/// A rehearsal is shown the same container the real run is.
///
/// What installing decides is what a rehearsal settles, so a rehearsal that
/// showed less of it would be a rehearsal of something else — and the one an
/// operator most wants the container for is the one before anything is written.
#[test]
fn a_rehearsal_is_shown_the_same_container_the_install_is() {
    let one = recorded("komga", Some(household()));
    let shown = |recorded: bool| {
        installs(&Installs {
            demand: None,
            nonconforming: Vec::new(),
            proof: None,
            rehearsed: false,
            agreement: None,
            removal: None,
            installed: Vec::new(),
            install: Some(Box::new(install(one.clone(), recorded))),
            update: None,
            substituted: Vec::new(),
            sources: Vec::new(),
            unvetted: None,
            guards: Vec::new(),
            unsettled: Vec::new(),
            watched: None,
            unproxied: false,
            carried_over: lemonfiber_core::model::CarriedOver::default(),
        })
        .text()
    };
    let written = one.preview();
    for line in written.lines() {
        let indented = format!("      {line}");
        assert!(shown(false).contains(&indented), "{line}");
        assert!(shown(true).contains(&indented), "{line}");
    }
}

/// The three accounts a rehearsal owes: where every change lands, what has to
/// hold, and what of the stack's it would change. Each in the tense of a run that
/// has not happened.
#[test]
fn a_rehearsal_states_every_change_every_proof_and_every_override() {
    let one = recorded("komga", Some(household()));
    let said = installs(&Installs {
        demand: None,
        nonconforming: Vec::new(),
        proof: None,
        rehearsed: false,
        agreement: None,
        removal: None,
        installed: Vec::new(),
        install: Some(Box::new(Install {
            changes: writes(),
            proofs: vec![proof()],
            overrides: vec![override_of()],
            ..install(one, false)
        })),
        update: None,
        substituted: Vec::new(),
        sources: Vec::new(),
        unvetted: None,
        guards: Vec::new(),
        unsettled: Vec::new(),
        watched: None,
        unproxied: false,
        carried_over: lemonfiber_core::model::CarriedOver::default(),
    })
    .text();
    assert!(
        said.contains("What it would put on this machine:"),
        "{said}"
    );
    assert!(
        said.contains("a directory  /opt/lemonfiber/stack/config/komga"),
        "{said}"
    );
    assert!(
        said.contains("a document   /opt/lemonfiber/stack/compose/plugins/komga.yml"),
        "{said}"
    );
    assert!(said.contains("What would have to hold for it:"), "{said}");
    assert!(said.contains("answers — the library API answers"), "{said}");
    assert!(
        said.contains("asks GET /api/v1/libraries, of komga"),
        "{said}"
    );
    assert!(
        said.contains("What of the stack's it would change, which is all it may:"),
        "{said}"
    );
    assert!(said.contains("seerr.settings"), "{said}");
}

/// An adapter service's key is named by the file it lands in, and the line ends at
/// the path: a rehearsal has no key to show, and an install shows none.
#[test]
fn a_rehearsal_names_an_adapter_services_key_file_and_nothing_of_the_key() {
    let mut one = recorded("komga", Some(household()));
    for service in &mut one.services {
        service.speaks = vec!["library.curate@1".to_owned()];
        service.listens = Some(25600);
    }
    let key = "/opt/lemonfiber/stack/config/komga/lemonfiber.key";
    let said = installs(&Installs {
        demand: None,
        nonconforming: Vec::new(),
        proof: None,
        rehearsed: false,
        agreement: None,
        removal: None,
        installed: Vec::new(),
        install: Some(Box::new(Install {
            changes: vec![
                Changing {
                    path: key.to_owned(),
                    puts: Puts::Key,
                    placeholders: Vec::new(),
                },
                Changing {
                    path: "/home/op/.config/lemonfiber/env/komga.env".to_owned(),
                    puts: Puts::Secrets,
                    placeholders: Vec::new(),
                },
                Changing {
                    path: "/opt/lemonfiber/stack/config/komga/application.yml".to_owned(),
                    puts: Puts::Starting,
                    placeholders: Vec::new(),
                },
                Changing {
                    path: "/opt/lemonfiber/stack/config/komga-adapter/upstream.json".to_owned(),
                    puts: Puts::Upstream,
                    placeholders: Vec::new(),
                },
            ],
            ..install(one, false)
        })),
        update: None,
        substituted: Vec::new(),
        sources: Vec::new(),
        unvetted: None,
        guards: Vec::new(),
        unsettled: Vec::new(),
        watched: None,
        unproxied: false,
        carried_over: lemonfiber_core::model::CarriedOver::default(),
    })
    .text();
    let keyed = said
        .lines()
        .filter(|line| line.contains("lemonfiber.key"))
        .map(str::trim)
        .collect::<Vec<&str>>();
    assert_eq!(keyed, [format!("a key        {key}")], "{said}");
    assert!(
        said.contains("secrets file /home/op/.config/lemonfiber/env/komga.env"),
        "{said}"
    );
    assert!(
        said.contains("a file       /opt/lemonfiber/stack/config/komga/application.yml"),
        "{said}"
    );
    assert!(
        said.contains("credentials  /opt/lemonfiber/stack/config/komga-adapter/upstream.json"),
        "{said}"
    );
}

/// The same three, in the tense of a run that happened. A rehearsal that said
/// more or less than the install would be a rehearsal of something else.
#[test]
fn an_install_states_the_same_three_in_the_past_tense() {
    let one = recorded("komga", Some(household()));
    let said = installs(&Installs {
        demand: None,
        nonconforming: Vec::new(),
        proof: None,
        rehearsed: false,
        agreement: None,
        removal: None,
        installed: vec![one.clone()],
        install: Some(Box::new(Install {
            changes: writes(),
            proofs: vec![proof()],
            overrides: vec![override_of()],
            ..install(one, true)
        })),
        update: None,
        substituted: Vec::new(),
        sources: Vec::new(),
        unvetted: None,
        guards: Vec::new(),
        unsettled: Vec::new(),
        watched: None,
        unproxied: false,
        carried_over: lemonfiber_core::model::CarriedOver::default(),
    })
    .text();
    assert!(said.contains("What it put on this machine:"), "{said}");
    assert!(said.contains("What had to hold for it:"), "{said}");
    assert!(
        said.contains("What of the stack's it changed, which is all it may:"),
        "{said}"
    );
}

/// A plugin that proves nothing and changes nothing of the stack's says both,
/// rather than heading two lists with nothing under them. The second of those is
/// the common case and the one an operator most wants stated.
#[test]
fn a_plugin_that_proves_nothing_and_overrides_nothing_says_so() {
    let said = installs(&Installs {
        demand: None,
        nonconforming: Vec::new(),
        proof: None,
        rehearsed: false,
        agreement: None,
        removal: None,
        installed: Vec::new(),
        install: Some(Box::new(Install {
            changes: writes(),
            ..install(recorded("komga", Some(household())), false)
        })),
        update: None,
        substituted: Vec::new(),
        sources: Vec::new(),
        unvetted: None,
        guards: Vec::new(),
        unsettled: Vec::new(),
        watched: None,
        unproxied: false,
        carried_over: lemonfiber_core::model::CarriedOver::default(),
    })
    .text();
    assert!(
        said.contains("It declares no proof, so nothing about it was established."),
        "{said}"
    );
    assert!(
        said.contains("It changes nothing the stack ships, and may not."),
        "{said}"
    );
    assert!(!said.contains("would have to hold"), "{said}");
    assert!(
        !said.contains("would change, which is all it may"),
        "{said}"
    );
}

/// A secret only the operator holds that the plugin's adapter runs without is named with
/// what it is for and what gives it, by the install and by the plugin's own page alike;
/// one nothing is handed is only said to be held.
#[test]
fn what_an_adapter_runs_without_is_named_with_why_and_the_command_that_gives_it() {
    let mut would = recorded("komga", None);
    let secret = |id: &str| lemonfiber_core::plugin::Secret {
        serves: None,
        id: id.to_owned(),
        of: "komga".to_owned(),
        why: "Announce to your trackers".to_owned(),
        minted: false,
        was: None,
        needs: lemonfiber_manifest::container::choices::Needs::new(),
        needed_to_start: false,
        lapses_s: None,
        captured: false,
    };
    would.declared.secrets = vec![secret("tracker-keys"), secret("unhanded")];
    for placed in &mut would.services {
        placed
            .upstream
            .insert("tracker_keys".to_owned(), "tracker-keys".to_owned());
    }
    let service = would
        .services
        .first()
        .map(|placed| placed.service.clone())
        .unwrap_or_default();
    let said = super::super::answering::offered(&would).text();
    assert!(
        said.contains("What it takes where you give it, and runs without otherwise:"),
        "{said}"
    );
    assert!(
        said.contains(&format!(
            "tracker-keys, for {service} — Announce to your trackers"
        )),
        "{said}"
    );
    assert!(
        said.contains("lemonfiber settings secret komga:tracker-keys"),
        "{said}"
    );
    assert!(!said.contains("unhanded"), "{said}");
    let listed = installs(&listing(vec![would])).text();
    assert!(
        listed.contains(
            "takes      tracker-keys where you give it, with lemonfiber settings secret \
             komga:tracker-keys"
        ),
        "{listed}"
    );
    assert!(!listed.contains("takes      unhanded"), "{listed}");
    assert!(
        super::super::answering::offered(&recorded("bare", None))
            .text()
            .is_empty()
    );
}

/// A rehearsal says it was not written in the same breath as what it settled.
/// An operator who reads only the first half must not read it as done.
#[test]
fn a_rehearsed_install_says_it_would_and_says_nothing_was_written() {
    let one = recorded("komga", Some(household()));
    let said = installs(&Installs {
        demand: None,
        nonconforming: Vec::new(),
        proof: None,
        rehearsed: true,
        agreement: None,
        removal: None,
        installed: vec![one.clone()],
        install: Some(Box::new(install(one, false))),
        update: None,
        substituted: Vec::new(),
        sources: Vec::new(),
        unvetted: None,
        guards: Vec::new(),
        unsettled: Vec::new(),
        watched: None,
        unproxied: false,
        carried_over: lemonfiber_core::model::CarriedOver::default(),
    })
    .text();
    assert!(said.starts_with("Would install komga 1.2.0:"), "{said}");
    assert!(
        said.contains("Nothing was written, because this was a rehearsal."),
        "{said}"
    );
}

/// A plugin nobody reviewed is said to be one by the install itself, in every tense,
/// rather than only by the listing a rehearsal leaves it out of.
#[test]
fn an_install_says_where_the_plugin_came_from_and_that_nobody_vouched_for_it() {
    let one = Installed {
        from: "/home/ana/komga".to_owned(),
        ..recorded("komga", Some(household()))
    };
    for recorded in [false, true] {
        let said = installs(&Installs {
            demand: None,
            nonconforming: Vec::new(),
            proof: None,
            rehearsed: false,
            agreement: None,
            removal: None,
            installed: Vec::new(),
            install: Some(Box::new(install(one.clone(), recorded))),
            update: None,
            substituted: Vec::new(),
            sources: Vec::new(),
            unvetted: None,
            guards: Vec::new(),
            unsettled: Vec::new(),
            watched: None,
            unproxied: false,
            carried_over: lemonfiber_core::model::CarriedOver::default(),
        })
        .text();
        let header = said.lines().nth(1).unwrap_or_default();
        assert_eq!(
            header, "    from /home/ana/komga — unreviewed: nobody vouched for it",
            "{said}"
        );
    }
}

/// A rehearsal on a machine with nothing on it says so, rather than heading a
/// list of none — and never counts the plugin it did not install.
#[test]
fn a_rehearsed_install_on_an_empty_machine_still_says_none_are_installed() {
    let said = installs(&Installs {
        demand: None,
        nonconforming: Vec::new(),
        proof: None,
        rehearsed: true,
        agreement: None,
        removal: None,
        installed: Vec::new(),
        install: Some(Box::new(install(
            recorded("komga", Some(household())),
            false,
        ))),
        update: None,
        substituted: Vec::new(),
        sources: Vec::new(),
        unvetted: None,
        guards: Vec::new(),
        unsettled: Vec::new(),
        watched: None,
        unproxied: false,
        carried_over: lemonfiber_core::model::CarriedOver::default(),
    })
    .text();
    assert!(
        said.contains("Nothing was written, because this was a rehearsal."),
        "{said}"
    );
    assert!(said.contains("No plugins are installed."), "{said}");
    assert!(!said.contains("is installed:"), "{said}");
}

/// Through the dispatcher rather than by calling this module, because what the
/// terminal draws is what the printer chose for the outcome.
#[test]
fn the_printer_reaches_this_renderer_for_this_outcome() {
    let drawn = crate::render::shaped(&lemonfiber_core::app::Outcome::Plugins(Installs {
        demand: None,
        nonconforming: Vec::new(),
        proof: None,
        rehearsed: false,
        agreement: None,
        removal: None,
        installed: vec![recorded("komga", Some(household()))],
        install: None,
        update: None,
        substituted: Vec::new(),
        sources: Vec::new(),
        unvetted: None,
        guards: Vec::new(),
        unsettled: Vec::new(),
        watched: None,
        unproxied: false,
        carried_over: lemonfiber_core::model::CarriedOver::default(),
    }))
    .text();
    assert!(drawn.contains("komga 1.2.0"), "{drawn}");
}
