use super::{
    Consent, INSTALLING, NOTHING_ON_OFFER, Standing, UPDATING, acting, answered, judged, none_stray,
};

/// An offer of six parts, as an install names one.
fn standing() -> String {
    crate::agreement::parted(&[
        &["plugin"],
        &["writes"],
        &["contests"],
        &["asks"],
        &["a@b"],
        &["restarts"],
    ])
}

/// What the run is refused with, by code.
fn refused(result: &Result<bool, Box<crate::error::Problem>>) -> Option<&str> {
    result.as_ref().err().map(|problem| problem.code.as_str())
}

#[test]
fn no_offer_is_the_reading_and_acts_on_nothing() {
    let ctx = crate::test_support::a_context().build();
    let consent = Consent::default();
    assert!(matches!(
        acting(&ctx, &consent, "kiosk", &standing(), &INSTALLING, &["a@b"]),
        Ok(false)
    ));
}

#[test]
fn the_offer_standing_with_every_pair_approved_acts_and_a_rehearsal_does_not() {
    let consent = Consent {
        agreement: Some(standing()),
        approved: vec!["a@b".to_owned()],
        declined: Vec::new(),
        inputs: crate::app::plugins::Inputs::default(),
    };
    let ctx = crate::test_support::a_context().build();
    assert!(matches!(
        acting(&ctx, &consent, "kiosk", &standing(), &INSTALLING, &["a@b"]),
        Ok(true)
    ));
    assert!(matches!(
        acting(
            &ctx.rehearsing(),
            &consent,
            "kiosk",
            &standing(),
            &INSTALLING,
            &["a@b"]
        ),
        Ok(false)
    ));
}

#[test]
fn an_offer_that_moved_is_refused_naming_only_the_part_that_did() {
    let ctx = crate::test_support::a_context().build();
    let consent = Consent {
        agreement: Some(crate::agreement::parted(&[
            &["plugin"],
            &["other writes"],
            &["contests"],
            &["asks"],
            &["a@b"],
            &["restarts"],
        ])),
        approved: vec!["a@b".to_owned()],
        declined: Vec::new(),
        inputs: crate::app::plugins::Inputs::default(),
    };
    let result = acting(&ctx, &consent, "kiosk", &standing(), &INSTALLING, &["a@b"]);
    assert_eq!(refused(&result), Some("PLUGIN-25"));
    let problem = result.err();
    assert_eq!(problem.as_ref().map(|problem| problem.status()), Some(400));
    assert!(
        problem.is_some_and(|problem| problem.meaning.contains("what it would write")
            && !problem.meaning.contains("the plugin "))
    );
}

#[test]
fn a_pair_not_approved_is_refused_by_name() {
    let ctx = crate::test_support::a_context().build();
    let consent = Consent {
        agreement: Some(standing()),
        approved: Vec::new(),
        declined: Vec::new(),
        inputs: crate::app::plugins::Inputs::default(),
    };
    let result = acting(&ctx, &consent, "kiosk", &standing(), &INSTALLING, &["a@b"]);
    assert_eq!(refused(&result), Some("PLUGIN-26"));
    assert!(
        result
            .err()
            .and_then(|problem| problem.remedies.first().and_then(|one| one.detail.clone()))
            .is_some_and(|detail| detail.contains("a@b"))
    );
}

#[test]
fn an_approval_of_a_pair_nothing_carries_is_refused() {
    let ctx = crate::test_support::a_context().build();
    let consent = Consent {
        agreement: Some(standing()),
        approved: vec!["a@b".to_owned(), "token@elsewhere.example".to_owned()],
        declined: Vec::new(),
        inputs: crate::app::plugins::Inputs::default(),
    };
    let result = acting(&ctx, &consent, "kiosk", &standing(), &INSTALLING, &["a@b"]);
    assert_eq!(refused(&result), Some("PLUGIN-26"));
    assert!(
        result
            .err()
            .is_some_and(|problem| problem.summary.contains("token@elsewhere.example"))
    );
}

/// A pair to a service in the stack carries nothing off the machine and asks for no
/// approval, so an approval written for one names a pair nothing asks about.
#[test]
fn an_approval_of_a_pair_inside_the_stack_is_refused_as_one_nothing_asks_for() {
    let pair = |to: &str, outside: bool| crate::plugin::Pair {
        value: "token".to_owned(),
        origin: "stack-service".to_owned(),
        to: to.to_owned(),
        approval: outside.then(|| crate::plugin::approval("token", to)),
        release: None,
        from: None,
    };
    let recipes = [crate::plugin::Recipe {
        id: "adopt".to_owned(),
        title: "Adopt".to_owned(),
        why: "Held".to_owned(),
        on: lemonfiber_plugin::On::Install,
        inputs: Vec::new(),
        steps: Vec::new(),
        pairs: vec![pair("kiosk", false), pair("meta.example.org", true)],
    }];
    let asked = crate::plugin::Recipe::approvals(&recipes);
    assert_eq!(asked, ["token@meta.example.org"]);

    let ctx = crate::test_support::a_context().build();
    let consent = Consent {
        agreement: Some(standing()),
        approved: vec![
            "token@meta.example.org".to_owned(),
            "token@kiosk".to_owned(),
        ],
        declined: Vec::new(),
        inputs: crate::app::plugins::Inputs::default(),
    };
    let result = acting(&ctx, &consent, "kiosk", &standing(), &INSTALLING, &asked);
    assert_eq!(refused(&result), Some("PLUGIN-26"));
    assert!(
        result
            .err()
            .is_some_and(|problem| problem.summary.contains("token@kiosk"))
    );
}

/// An approval is the asker's own words, so the refusal that repeats one repeats it
/// with nothing in it a terminal would obey.
#[test]
fn a_stray_approval_is_repeated_with_nothing_a_terminal_obeys() {
    let ctx = crate::test_support::a_context().build();
    let consent = Consent {
        agreement: Some(standing()),
        approved: vec!["a@b".to_owned(), "token\u{1b}[2J@elsewhere".to_owned()],
        declined: Vec::new(),
        inputs: crate::app::plugins::Inputs::default(),
    };
    let result = acting(&ctx, &consent, "kiosk", &standing(), &INSTALLING, &["a@b"]);
    assert!(result.err().is_some_and(|problem| {
        problem.summary.contains("token[2J@elsewhere") && !problem.summary.contains('\u{1b}')
    }));
}

/// The plugin, which a stranger writes, is sealed rather than checksummed; and it is
/// sealed over the bytes that were read, so a manifest read differently names another
/// offer.
#[test]
fn the_plugin_is_sealed_over_the_bytes_that_were_read() {
    let would = crate::test_support::an_installed("kiosk", Vec::new());
    let offer = super::installing("aaaa", &would, &[], &Standing::default());
    let plugin = offer.split('-').next().unwrap_or_default();
    assert_eq!(plugin.len(), 32, "{offer}");
    let other = super::installing("bbbb", &would, &[], &Standing::default());
    assert_ne!(other.split('-').next(), Some(plugin));
}

/// What the registry answered about each image is read again by the yes and recorded,
/// not agreed to: an answer that reads differently the second time leaves the offer
/// where it was.
#[test]
fn what_the_registry_said_of_the_images_does_not_move_the_offer() {
    let would = crate::test_support::an_installed("kiosk", Vec::new());
    let answered = crate::plugin::Installed {
        images: vec![crate::plugin::Vouch {
            service: "kiosk".to_owned(),
            image: "example.invalid/kiosk".to_owned(),
            digest: "sha256:4f53".to_owned(),
            held: crate::plugin::Provenance::Unproven {
                why: "the registry could not be reached".to_owned(),
            },
            built_on: None,
        }],
        ..would.clone()
    };

    assert_eq!(
        super::installing("aaaa", &would, &[], &Standing::default()),
        super::installing("aaaa", &answered, &[], &Standing::default())
    );
}

#[test]
fn an_install_or_update_whose_asks_moved_is_refused_naming_that_part_alone() {
    let would = crate::test_support::an_installed("kiosk", Vec::new());
    let was = Standing::default();
    let asking = Standing {
        asks: vec![crate::wiring::Wired {
            by: "kiosk".to_owned(),
            origin: crate::origin::Origin::Plugin {
                named: "kiosk".to_owned(),
            },
            reaches: crate::wiring::Reaches::Asked {
                native: None,
                files: None,
                capability: "library.curate".to_owned(),
                services: Vec::new(),
                settled: crate::wiring::Settled::Unfilled,
                origins: std::collections::BTreeMap::new(),
                media_types: Vec::new(),
            },
        }],
        ..Standing::default()
    };
    let before = super::installing("aaaa", &would, &[], &was);
    let after = super::installing("aaaa", &would, &[], &asking);
    assert_eq!(
        crate::agreement::differs(&before, &after, &INSTALLING),
        vec!["what it would ask for"]
    );
    let before = super::updating("aaaa", &would, &would, &[], &was);
    let after = super::updating("aaaa", &would, &would, &[], &asking);
    assert_eq!(
        crate::agreement::differs(&before, &after, &UPDATING),
        vec!["what it would ask for"]
    );
}

#[test]
fn an_install_or_update_that_would_start_others_again_is_refused_naming_that_part_alone() {
    let would = crate::test_support::an_installed("kiosk", Vec::new());
    let was = Standing::default();
    let more = Standing {
        restarts: vec!["guard".to_owned()],
        ..Standing::default()
    };
    assert_eq!(
        crate::agreement::differs(
            &super::installing("aaaa", &would, &[], &was),
            &super::installing("aaaa", &would, &[], &more),
            &INSTALLING
        ),
        vec!["what it would start again"]
    );
    assert_eq!(
        crate::agreement::differs(
            &super::updating("aaaa", &would, &would, &[], &was),
            &super::updating("aaaa", &would, &would, &[], &more),
            &UPDATING
        ),
        vec!["what it would start again"]
    );
}

#[test]
fn an_approval_given_where_nothing_is_on_offer_is_refused_as_asked_by_nothing() {
    let said = none_stray(&[], &["render@jellyfin".to_owned()]);

    let Err(problem) = said else {
        unreachable!("an approval with nothing on offer is refused")
    };
    assert!(problem.summary.contains(NOTHING_ON_OFFER), "{problem:?}");
}

/// A yes to `standing()` approving `approved` and declining `declined`.
fn answering(approved: &[&str], declined: &[&str]) -> Consent {
    Consent {
        agreement: Some(standing()),
        approved: approved.iter().map(|one| (*one).to_owned()).collect(),
        declined: declined.iter().map(|one| (*one).to_owned()).collect(),
        inputs: crate::app::plugins::Inputs::default(),
    }
}

/// **A credential the reading names is approved or declined, one by one.** Each declined
/// acts as each approved does; one neither is refused as unapproved, one both is refused,
/// and a decline naming no credential the reading names, a wildcard among them, is refused
/// as asked by nothing. A value a recipe sends is never declined in its place.
#[test]
fn each_credential_named_is_approved_or_declined_and_never_both() {
    let ctx = crate::test_support::a_context().build();
    let grants = ["SONARR_API_KEY@comics", "RADARR_API_KEY@comics"];
    let judging = |consent: &Consent| {
        judged(
            &ctx,
            consent,
            "comics",
            (&standing(), &INSTALLING),
            (&["a@b"], &grants),
        )
    };

    let mixed = answering(&["a@b", grants[0]], &[grants[1]]);
    assert!(matches!(judging(&mixed), Ok(true)));

    let undecided = answering(&["a@b", grants[0]], &[]);
    assert_eq!(refused(&judging(&undecided)), Some("PLUGIN-26"));

    let both = answering(&["a@b", grants[0], grants[1]], &[grants[1]]);
    assert_eq!(refused(&judging(&both)), Some("PLUGIN-26"));

    for stray in ["*@comics", "a@b"] {
        let declining = answering(&["a@b", grants[0], grants[1]], &[stray]);
        assert_eq!(
            refused(&judging(&declining)),
            Some("PLUGIN-26"),
            "declining {stray}"
        );
    }
    let wildcard = answering(&["a@b", "*@comics"], &[]);
    assert_eq!(refused(&judging(&wildcard)), Some("PLUGIN-26"));
}

/// **Nothing but a credential is declined.** An act asking only approvals refuses any
/// decline as asked by nothing.
#[test]
fn an_act_naming_no_credential_takes_no_decline() {
    let ctx = crate::test_support::a_context().build();
    let consent = answering(&["a@b"], &["SONARR_API_KEY@comics"]);
    let result = acting(&ctx, &consent, "kiosk", &standing(), &INSTALLING, &["a@b"]);
    assert_eq!(refused(&result), Some("PLUGIN-26"));
}

/// **A grant an install's reading names is decided by its setting and its plugin.** Declined,
/// the install acts; left undecided, it is refused as unapproved.
#[test]
fn a_grant_the_reading_names_is_decided_by_its_setting_and_its_plugin() {
    let ctx = crate::test_support::a_context().build();
    let mut would = crate::test_support::a_crossing_reader();
    would.granted = vec![crate::test_support::a_grant()];
    let decline = crate::test_support::a_grant().approval(&would.plugin);
    let answer = |declined: &[&str]| {
        answered(
            &ctx,
            &answering(&[], declined),
            &would,
            &standing(),
            &INSTALLING,
        )
        .map(|(acts, _)| acts)
    };

    assert!(matches!(answer(&[decline.as_str()]), Ok(true)));
    assert_eq!(refused(&answer(&[])), Some("PLUGIN-26"));
}

#[test]
fn an_offer_moves_with_who_fills_a_capability_and_not_with_whether_that_one_runs() {
    let would = crate::test_support::an_installed("kiosk", Vec::new());
    let named = |service: &str| crate::wiring::Candidate {
        service: service.to_owned(),
        called: service.to_owned(),
    };
    let behind = |filler: &str, running: Option<bool>| Standing {
        idle: vec![crate::wiring::StandingBy {
            capability: "proxy.front".to_owned(),
            candidate: named("kiosk"),
            filler: named(filler),
            running,
        }],
        ..Standing::default()
    };
    let read = super::installing("aaaa", &would, &[], &behind("caddy", Some(false)));

    assert_eq!(
        read,
        super::installing("aaaa", &would, &[], &behind("caddy", Some(true)))
    );
    assert_eq!(
        crate::agreement::differs(
            &read,
            &super::installing("aaaa", &would, &[], &behind("traefik", Some(false))),
            &INSTALLING
        ),
        vec!["who fills what it can fill"]
    );
}
