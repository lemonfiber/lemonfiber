use lemonfiber_core::app::putting_back::Reversal;
use lemonfiber_core::journal::{Action, Undo};
use lemonfiber_core::migration::version::Jump;
use lemonfiber_core::plugin::{
    Changing, Evidence, Form, Install, Installed, Installs, Overriding, Placed, Placeholding,
    Proving, Puts, Reached, Removal, Reshipping, Restored, Unfilled, Update, Verdict, Verification,
};
use lemonfiber_core::update::Change;

use super::{installs, stood};
use lemonfiber_core::doctor::{Category, Finding, Verdict as Checked};

/// One plugin's record, as an install settles it.
///
/// The library is mounted for a service that is reached and not for one that is
/// not, which is not a rule — it is the pair of shapes this renderer draws
/// differently, arranged so one listing exercises both.
pub(super) fn recorded(plugin: &str, reached: Option<Reached>) -> Installed {
    Installed {
        granted: Vec::new(),
        declined: Vec::new(),
        plugin: plugin.to_owned(),
        version: "1.2.0".to_owned(),
        name: None,
        description: None,
        services: vec![Placed {
            fields: lemonfiber_core::plugin::Fields::default(),
            service: plugin.to_owned(),
            image: format!("example.invalid/{plugin}"),
            digest: "sha256:4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945"
                .to_owned(),
            tag: "1.11.0".to_owned(),
            built_on: None,
            config_path: "/app/data".to_owned(),
            takes_data: reached.is_some(),
            reached,
            provides: Vec::new(),
            name: "Komga".to_owned(),
            description: "Reads comics".to_owned(),
            icon: None,
            hidden: false,
            health: None,
            listens: None,
            contract: None,
            media_types: Vec::new(),
            networks: Vec::new(),
            speaks: Vec::new(),
            fronts: None,
            upstream: std::collections::BTreeMap::new(),
            native: None,
            replaces: None,
            shape: None,
            asks: Vec::new(),
            reaches: None,
            asks_for: None,
            memory_mib: None,
            offers: std::collections::BTreeMap::new(),
            starting: None,
        }],
        provides: Vec::new(),
        contributions: Vec::new(),
        run_proofs: Vec::new(),
        request_proofs: Vec::new(),
        owed: Vec::new(),
        marked: Vec::new(),
        declared: lemonfiber_core::plugin::Declaration::default(),
        recipes: Vec::new(),
        from: String::new(),
        revision: String::new(),
        signed: String::new(),
        images: Vec::new(),
        manifest: String::new(),
        tree: String::new(),
        installed_at: None,
        forms: Vec::new(),
    }
}

/// What an install came to, with the three accounts the case under test needs.
///
/// A helper rather than five literals, so that a field added to the report is one
/// edit here and every case keeps saying what it was written to say.
fn install(would: Installed, recorded: bool) -> Install {
    Install {
        would,
        recorded,
        changes: Vec::new(),
        proofs: Vec::new(),
        against: None,
        verified: None,
        overrides: Vec::new(),
        reversed: None,
        asks: Vec::new(),
        contests: Vec::new(),
        standing_by: Vec::new(),
        recipes_ran: Vec::new(),
        awaits: Vec::new(),
        core: None,
        ended: Vec::new(),
        taking: Vec::new(),
        reaching: Vec::new(),
        granting: Vec::new(),
        sharing: Vec::new(),
        restarts: Vec::new(),
        waiting: Vec::new(),
        secured: None,
    }
}

/// What an install writes, as the report states it.
fn writes() -> Vec<Changing> {
    vec![
        Changing {
            path: "/opt/lemonfiber/stack/config/komga".to_owned(),
            puts: Puts::Directory,
            placeholders: Vec::new(),
        },
        Changing {
            path: "/opt/lemonfiber/stack/compose/plugins/komga.yml".to_owned(),
            puts: Puts::Document,
            placeholders: Vec::new(),
        },
    ]
}

/// One proof, as the report states it.
fn proof() -> Proving {
    Proving {
        proof: "answers".to_owned(),
        establishes: "the library API answers".to_owned(),
        of: Some("komga".to_owned()),
        asks: "GET /api/v1/libraries".to_owned(),
        why: "a plugin whose service does not answer is not installed".to_owned(),
        came_to: None,
        said: Vec::new(),
    }
}

/// A household service, as the record carries one.
fn household() -> Reached {
    Reached::Household {
        port: 25600,
        hostname: "comics".to_owned(),
        group: Some("Library".to_owned()),
    }
}

/// An update built for the page: from one version to the next, with whatever it
/// came to.
fn moving(recorded: bool, restored: Option<Restored>, stopped: Option<&str>) -> Installs {
    let mut next = self::recorded("komga", None);
    next.version = "1.3.0".to_owned();
    Installs {
        demand: None,
        nonconforming: Vec::new(),
        proof: None,
        rehearsed: false,
        agreement: None,
        installed: vec![self::recorded("komga", None)],
        install: None,
        removal: None,
        update: Some(Box::new(Update {
            plugin: "komga".to_owned(),
            from: "1.2.0".to_owned(),
            to: "1.3.0".to_owned(),
            interrupts: vec!["komga".to_owned()],
            went_back: Reversal {
                rehearsed: !recorded && restored.is_none(),
                ..Reversal::default()
            },
            install: Install {
                reversed: restored.as_ref().map(|_| Reversal::default()),
                ..install(next, recorded)
            },
            steps: Vec::new(),
            reshipped: Vec::new(),
            stopped: stopped.map(str::to_owned),
            restored,
        })),
        substituted: Vec::new(),
        sources: Vec::new(),
        unvetted: None,
        guards: Vec::new(),
        unsettled: Vec::new(),
        watched: None,
        unproxied: false,
    }
}

/// What an install or an update starts again of the other parts is named before it is agreed
/// to and once it is done, and nothing is said where it starts none.
#[test]
fn what_an_install_or_an_update_starts_again_is_named_before_and_after() {
    let named = |recorded: bool, restarts: Vec<String>| {
        let mut updating = moving(recorded, None, None);
        if let Some(update) = updating.update.as_mut() {
            update.install.restarts = restarts.clone();
        }
        let mut installing = moving(recorded, None, None);
        installing.install = installing.update.take().map(|update| {
            Box::new(Install {
                restarts,
                ..update.install
            })
        });
        [installs(&updating).text(), installs(&installing).text()]
    };
    let both = || vec!["guard".to_owned(), "client".to_owned()];
    for (recorded, heading) in [(false, "Would start again:"), (true, "Started again:")] {
        for said in named(recorded, both()) {
            assert!(said.contains(&format!("{heading} guard, client")), "{said}");
        }
        for said in named(recorded, Vec::new()) {
            assert!(!said.contains(heading), "{said}");
        }
    }
}

/// An adapter writing its upstream's files is said to, in the tense the install or the
/// update is in.
#[test]
fn an_adapter_writing_its_upstreams_files_is_said_to() {
    let shared = vec![lemonfiber_core::plugin::Sharing {
        adapter: "komga".to_owned(),
        upstream: "komga-server".to_owned(),
        at: "/upstream".to_owned(),
    }];
    let installing = |recorded: bool| {
        let mut report = moving(recorded, None, None);
        report.update = None;
        report.install = Some(Box::new(Install {
            sharing: shared.clone(),
            ..install(self::recorded("komga", None), recorded)
        }));
        installs(&report).text()
    };
    let updating = {
        let mut report = moving(true, None, None);
        if let Some(update) = report.update.as_mut() {
            update.install.sharing.clone_from(&shared);
        }
        installs(&report).text()
    };
    let line = "komga writes komga-server's own files, its whole configuration directory \
                mounted at /upstream";
    for said in [installing(true), updating] {
        assert!(
            said.contains("The files of another service it writes:") && said.contains(line),
            "{said}"
        );
    }
    let rehearsed = installing(false);
    assert!(
        rehearsed.contains("The files of another service it would write:"),
        "{rehearsed}"
    );
    assert!(
        !installs(&moving(true, None, None))
            .text()
            .contains("files of another service"),
        "nothing is said where nothing is shared"
    );
}

/// The forms a plugin waits for are said on an install and an update alike, and nothing
/// where it waits for none.
#[test]
fn the_forms_a_plugin_waits_for_are_said() {
    let line = "None of its forms is running, so its services were stopped again; they start \
                with books or full.";
    let awaits = vec!["books".to_owned(), "full".to_owned()];
    let mut installed = moving(true, None, None);
    installed.update = None;
    installed.install = Some(Box::new(Install {
        awaits: awaits.clone(),
        core: None,
        ..install(recorded("komga", None), true)
    }));
    let mut updated = moving(true, None, None);
    if let Some(update) = updated.update.as_mut() {
        update.install.awaits.clone_from(&awaits);
    }
    for said in [installs(&installed).text(), installs(&updated).text()] {
        assert!(said.contains(line), "{said}");
    }
    assert!(!installs(&moving(true, None, None))
        .text()
        .contains("None of its forms"));
}

/// What asking the egress guard to hold its control credential came to is said on an
/// install and an update alike.
#[test]
fn a_guard_restarted_to_take_up_its_control_credential_is_said_to_have_been() {
    let said = "gluetun restarted to take up the control credential it was handed";
    let installing = {
        let mut report = moving(true, None, None);
        report.update = None;
        report.install = Some(Box::new(Install {
            secured: Some(said.to_owned()),
            ..install(self::recorded("komga", None), true)
        }));
        installs(&report).text()
    };
    let updating = {
        let mut report = moving(true, None, None);
        if let Some(update) = report.update.as_mut() {
            update.install.secured = Some(said.to_owned());
        }
        installs(&report).text()
    };
    for text in [installing, updating] {
        assert!(text.contains(said), "{text}");
    }
    assert!(!installs(&moving(true, None, None))
        .text()
        .contains("control credential"));
}

mod installed;
mod listed;
mod proven;
mod reached;
mod reversed;

/// One placeholder naming `secret` in `form`.
fn placeholder(secret: &str, form: Form) -> Placeholding {
    Placeholding {
        secret: secret.to_owned(),
        form,
    }
}

/// A starting file is drawn with each placeholder it names, and an update with each
/// starting file it ships naming secrets differently, as it was and as it is now.
#[test]
fn a_starting_files_placeholders_are_drawn_and_an_updates_changed_ones_set_side_by_side() {
    let mut report = moving(false, None, None);
    if let Some(update) = report.update.as_mut() {
        update.install.changes.push(Changing {
            path: "/opt/lemonfiber/stack/config/komga/application.yml".to_owned(),
            puts: Puts::Starting,
            placeholders: vec![placeholder("api-key", Form::Pbkdf2)],
        });
        update.reshipped = vec![Reshipping {
            path: "/opt/lemonfiber/stack/config/komga/application.yml".to_owned(),
            was: vec![placeholder("api-key", Form::Plain)],
            becomes: vec![placeholder("api-key", Form::Pbkdf2)],
        }];
    }
    let said = installs(&report).text();
    for line in [
        "a file       /opt/lemonfiber/stack/config/komga/application.yml",
        "holding the placeholder for secret api-key in the pbkdf2 form",
        "Starting files it ships naming secrets differently, left as they are:",
        "was: the placeholder for secret api-key in the plain form",
        "now: the placeholder for secret api-key in the pbkdf2 form",
    ] {
        assert!(said.contains(line), "{line}: {said}");
    }

    if let Some(update) = report.update.as_mut() {
        if let Some(file) = update.reshipped.first_mut() {
            file.becomes = Vec::new();
        }
    }
    assert!(installs(&report).text().contains("now: no placeholder"));
    assert!(!installs(&moving(false, None, None))
        .text()
        .contains("naming secrets differently"));
}

/// What became of a plugin's services reaching lemonfiber is said of an install and of an update.
#[test]
fn what_became_of_reaching_lemonfiber_is_said_last() {
    let core = Some(lemonfiber_core::credential::CoreReached {
        closed: Some("no port is drawn".to_owned()),
        wirings: Vec::new(),
    });
    let mut report = moving(true, None, None);
    if let Some(update) = report.update.as_mut() {
        update.install.core.clone_from(&core);
    }
    let updated = installs(&report).text();
    report.update = None;
    report.install = Some(Box::new(Install {
        core,
        ..install(self::recorded("komga", None), true)
    }));
    let installed = installs(&report).text();

    for said in [updated, installed] {
        assert!(
            said.contains("stays closed to lemonfiber for now: no port is drawn"),
            "{said}"
        );
    }
}

/// What a service wrote last is drawn beneath the proof that asked it, a line each, with
/// nothing in it that moves the terminal; a proof with none says nothing of it.
#[test]
fn what_a_service_wrote_last_is_drawn_beneath_its_proof() {
    let wrote = ["migrating".to_owned(), "\u{1b}[2Jno room".to_owned()];

    let said = super::said(&wrote).text();

    assert!(said.contains("It last said:"), "{said}");
    assert!(said.contains("migrating"), "{said}");
    assert!(said.contains("no room"), "{said}");
    assert!(!said.contains('\u{1b}'), "{said}");
    assert_eq!(super::said(&[]).text(), "");
}

/// What an update would stop is its own services and each it starts again, once each, and
/// one already carried out stops nothing more.
#[test]
fn an_update_only_read_names_each_service_it_would_stop_once() {
    let stopped = |recorded| {
        let mut report = moving(recorded, None, None);
        if let Some(update) = report.update.as_mut() {
            update.install.restarts = vec!["komga".to_owned(), "gluetun".to_owned()];
        }
        crate::engine::stopped_by(&lemonfiber_core::app::Outcome::Plugins(report))
    };

    assert_eq!(stopped(false), ["komga", "gluetun"]);
    assert!(stopped(true).is_empty());
}

/// The reading of an update says what leads back from it, and its account once it is made no
/// longer does.
#[test]
fn the_reading_of_an_update_says_what_leads_back_from_it() {
    let kept = "1.11.0 is kept with its data for 30 days at most";
    let said = |recorded: bool| {
        let mut report = moving(recorded, None, None);
        if let Some(update) = report.update.as_mut() {
            update.steps = vec![Change {
                service: "komga".to_owned(),
                current: "1.11.0".to_owned(),
                target: "1.12.0".to_owned(),
                jump: Jump::Minor,
                irreversible: false,
                refused: false,
                because: kept.to_owned(),
            }];
        }
        installs(&report).text()
    };

    let line = format!("Going back afterwards:\n      komga: {kept}");
    assert!(said(false).contains(&line), "{}", said(false));
    assert!(!said(true).contains(kept), "{}", said(true));
}
