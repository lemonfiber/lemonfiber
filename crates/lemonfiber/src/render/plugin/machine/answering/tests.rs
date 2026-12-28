use lemonfiber_core::plugin::{Pair, Recipe, Step, Taking};

use super::{granting, recipes, taking, unanswered};

/// A recipe with one call to a service declaring its API, one to a host outside, and a
/// value carried there.
fn recipe() -> Recipe {
    Recipe {
        id: "adopt".to_owned(),
        title: "Hand the library over".to_owned(),
        why: "So the comics are read where the household looks".to_owned(),
        on: lemonfiber_core::plugin::On::Install,
        inputs: Vec::new(),
        steps: vec![
            Step {
                id: "ask".to_owned(),
                method: "GET".to_owned(),
                to: "sonarr".to_owned(),
                path: "/api/v3/series".to_owned(),
                native: Some("servarr".to_owned()),
            },
            Step {
                id: "tell".to_owned(),
                method: "POST".to_owned(),
                to: "metadata.example.org".to_owned(),
                path: "/v1/series".to_owned(),
                native: None,
            },
        ],
        pairs: vec![Pair {
            value: "token".to_owned(),
            origin: "komga".to_owned(),
            to: "metadata.example.org".to_owned(),
            approval: Some("token@metadata.example.org".to_owned()),
            release: None,
            from: None,
        }],
    }
}

#[test]
fn a_declared_api_is_drawn_plain_whatever_its_plugin_wrote() {
    let mut drawn = recipe();
    if let Some(step) = drawn.steps.first_mut() {
        step.native = Some("servarr\u{1b}[2J\nforged".to_owned());
    }
    let said = recipes(&[drawn]).text();
    assert!(!said.contains('\u{1b}'), "{said}");
    assert!(!said.contains("\nforged"), "{said}");
}

#[test]
fn every_call_is_said_in_order_with_the_api_it_reaches_its_service_in() {
    let said = recipes(&[recipe()]).text();
    assert!(
        said.contains("Recipe adopt: Hand the library over"),
        "{said}"
    );
    assert!(
        said.contains("1. GET sonarr /api/v3/series, in its servarr API"),
        "{said}"
    );
    assert!(
        said.contains("2. POST metadata.example.org /v1/series\n"),
        "{said}"
    );
    assert!(
        said.contains(
            "sends token (komga) to metadata.example.org — approve with --approve \
             token@metadata.example.org"
        ),
        "{said}"
    );
}

#[test]
fn what_a_recipe_asks_for_is_said_and_a_secret_is_marked_as_one() {
    let asking = Recipe {
        on: lemonfiber_core::plugin::On::Demand,
        inputs: vec![
            lemonfiber_core::plugin::RecipeInput {
                name: "code".to_owned(),
                ask: "The claim code".to_owned(),
                secret: true,
            },
            lemonfiber_core::plugin::RecipeInput {
                name: "user".to_owned(),
                ask: "Who claims it".to_owned(),
                secret: false,
            },
        ],
        ..recipe()
    };
    let said = recipes(&[asking]).text();
    assert!(said.contains("runs only when asked for by name"), "{said}");
    assert!(
        said.contains("asks code: The claim code (a secret, taken without showing it)"),
        "{said}"
    );
    assert!(said.contains("asks user: Who claims it\n"), "{said}");
    assert!(
        !recipes(&[recipe()]).text().contains("asked for by name"),
        "an install recipe is not said to run on demand"
    );
}

#[test]
fn a_value_no_step_captures_is_said_with_no_origin() {
    let mut bare = recipe();
    if let Some(pair) = bare.pairs.first_mut() {
        pair.origin.clear();
    }
    let said = recipes(&[bare]).text();
    assert!(
        said.contains("sends token to metadata.example.org"),
        "{said}"
    );
}

#[test]
fn a_pair_inside_the_stack_says_there_is_nothing_to_approve() {
    let mut inside = recipe();
    if let Some(pair) = inside.pairs.first_mut() {
        pair.to = "sonarr".to_owned();
        pair.approval = None;
    }
    let said = recipes(&[inside]).text();
    assert!(
        said.contains("sends token (komga) to sonarr — inside the stack, nothing to approve"),
        "{said}"
    );
    assert!(!said.contains("--approve"), "{said}");
}

#[test]
fn a_released_pair_says_where_the_value_was_read_from_and_why() {
    let mut released = recipe();
    released.pairs.push(Pair {
        value: "library".to_owned(),
        origin: "stack-service".to_owned(),
        to: "sonarr".to_owned(),
        approval: Some("library@sonarr".to_owned()),
        release: Some("Sonarr files into the library Komga made.".to_owned()),
        from: Some("komga".to_owned()),
    });
    let said = recipes(&[released]).text();
    assert!(
        said.contains(
            "sends library (stack-service) to sonarr — approve with --approve library@sonarr\n\
             \x20       released from komga: Sonarr files into the library Komga made."
        ),
        "{said}"
    );
}

#[test]
fn a_plugin_that_declares_no_recipe_draws_nothing() {
    assert!(recipes(&[]).text().is_empty());
}

/// Whatever reaches the renderer, nothing a terminal would obey is drawn: an escape, a
/// carriage return and a bidirectional override are each taken out.
#[test]
fn nothing_a_plugin_wrote_can_redraw_the_line_an_operator_approves_on() {
    let mut hostile = recipe();
    hostile.title = "Hand \u{1b}[2Kover".to_owned();
    hostile.why = "So it\rApproved".to_owned();
    if let Some(pair) = hostile.pairs.first_mut() {
        pair.value = "tok\u{202e}en".to_owned();
        pair.approval = Some("tok\u{202e}en@metadata.example.org".to_owned());
    }
    let said = recipes(&[hostile]).text();
    for obeyed in ['\u{1b}', '\r', '\u{202e}'] {
        assert!(
            !said.contains(obeyed),
            "{obeyed:?} reached the terminal: {said:?}"
        );
    }
    let answered = unanswered("install", Some("1a2b3c4d"), &["tok\u{202e}en@x"], false).text();
    assert!(!answered.contains('\u{202e}'), "{answered:?}");
}

#[test]
fn a_reading_is_answered_with_its_offer_and_every_approval() {
    let said = unanswered(
        "install",
        Some("1a2b3c4d-5e6f7a8b"),
        &["token@metadata.example.org"],
        false,
    )
    .text();
    assert!(
        said.contains("Nothing has been changed. To install it"),
        "{said}"
    );
    assert!(
        said.contains("--offer 1a2b3c4d-5e6f7a8b --approve token@metadata.example.org"),
        "{said}"
    );
    let rehearsed = unanswered("remove", Some("1a2b3c4d"), &[], true).text();
    assert!(
        rehearsed.contains("because this was a rehearsal. To remove it"),
        "{rehearsed}"
    );
    assert!(rehearsed.ends_with("  --offer 1a2b3c4d"), "{rehearsed:?}");
}

/// A report with no offer has nothing to answer, so it says only that nothing changed.
#[test]
fn a_report_with_no_offer_says_only_that_nothing_changed() {
    let said = unanswered("update", None, &[], false).text();
    assert_eq!(said.trim(), "Nothing has been changed.");
}

fn gluetun() -> Taking {
    Taking {
        service: "gluetun".to_owned(),
        shape: lemonfiber_core::plugin::Shape::EgressGuard,
        grants: vec!["NET_ADMIN".to_owned()],
        devices: vec!["/dev/net/tun".to_owned()],
        grouped: false,
        approval: "egress-guard@gluetun".to_owned(),
    }
}

#[test]
fn a_render_shape_is_said_as_the_device_and_the_group_owning_it_with_no_capability() {
    let jellyfin = Taking {
        service: "jellyfin".to_owned(),
        shape: lemonfiber_core::plugin::Shape::Render,
        grants: Vec::new(),
        devices: vec!["/dev/dri".to_owned()],
        grouped: true,
        approval: "render@jellyfin".to_owned(),
    };
    let said = taking(&[jellyfin], true).text();
    assert!(
        said.ends_with(
            "jellyfin takes render: the /dev/dri device and the group owning it on the \
             engine's host"
        ),
        "{said}"
    );
}

#[test]
fn a_shape_not_yet_given_is_said_with_what_it_gives_and_how_to_approve_it() {
    let said = taking(&[gluetun()], false).text();
    assert!(
        said.contains("The privileged shape it would be given, approved apart from the offer:"),
        "{said}"
    );
    assert!(
        said.contains(
            "gluetun takes egress-guard: the NET_ADMIN capability and the /dev/net/tun device \
             — approve with --approve egress-guard@gluetun"
        ),
        "{said}"
    );
}

#[test]
fn a_shape_given_is_said_without_asking_for_it_again() {
    let said = taking(&[gluetun()], true).text();
    assert!(said.contains("The privileged shape it was given"), "{said}");
    assert!(
        said.ends_with(
            "gluetun takes egress-guard: the NET_ADMIN capability and the /dev/net/tun device"
        ),
        "{said}"
    );
    assert!(!said.contains("--approve"), "{said}");
}

#[test]
fn a_plugin_taking_no_shape_draws_nothing() {
    assert!(taking(&[], false).text().is_empty());
}

#[test]
fn each_grant_names_its_credential_whose_it_is_and_what_it_is_for_and_how_to_approve_it() {
    let mut would = super::super::tests::recorded("comics", None);
    would.granted = vec![lemonfiber_core::plugin::Grant {
        credential: "SONARR_API_KEY".to_owned(),
        owner: lemonfiber_core::plugin::Owner::Service("sonarr".to_owned()),
        serves: "media.serve".to_owned(),
        asks: None,
        at: None,
    }];

    let asked = granting(&would, false).text();
    let given = granting(&would, true).text();
    would.granted.clear();

    assert!(asked.contains("would be granted"), "{asked}");
    assert!(
        asked.contains(
            "SONARR_API_KEY, sonarr's, for media.serve — approve with --approve \
             SONARR_API_KEY@comics, or decline with --decline SONARR_API_KEY@comics"
        ),
        "{asked}"
    );
    assert!(
        given.contains("was granted") && !given.contains("--approve"),
        "{given}"
    );
    assert!(granting(&would, false).text().is_empty());
}

/// **A credential an ask carries names the service asking, and a declined one its cure.**
/// The grant names the plugin's service that asks and what it asks for; once acted on,
/// each declined credential is listed apart with the command that grants it later.
#[test]
fn a_grant_an_ask_carries_names_the_asker_and_one_declined_names_its_grant() {
    let carried = lemonfiber_core::plugin::Grant {
        credential: "LIBRARY_CURATE_TV_API_KEY".to_owned(),
        owner: lemonfiber_core::plugin::Owner::Service("sonarr".to_owned()),
        serves: "library.curate".to_owned(),
        asks: Some("finder".to_owned()),
        at: None,
    };
    let mut would = super::super::tests::recorded("comics", None);
    would.granted = vec![carried.clone()];

    let asked = granting(&would, false).text();
    would.declined = std::mem::take(&mut would.granted);
    let acted = granting(&would, true).text();

    assert!(
        asked.contains(
            "LIBRARY_CURATE_TV_API_KEY, sonarr's, carried to finder for its ask of library.curate \
             — approve with --approve LIBRARY_CURATE_TV_API_KEY@comics"
        ),
        "{asked}"
    );
    assert!(
        acted.contains("The credentials it was not granted, which wait for a grant:")
            && acted.contains("lemonfiber credentials grant comics LIBRARY_CURATE_TV_API_KEY")
            && !acted.contains("--approve"),
        "{acted}"
    );
}

/// **The operator's own credential is named as theirs, with the service it is handed to.**
#[test]
fn the_operators_own_credential_is_named_as_theirs_with_the_service_it_is_handed_to() {
    let mut would = super::super::tests::recorded("sabnzbd", None);
    would.granted = vec![lemonfiber_core::plugin::Grant {
        credential: "USENET_PASS".to_owned(),
        owner: lemonfiber_core::plugin::Owner::Operator,
        serves: "download.usenet".to_owned(),
        asks: Some("sabnzbd".to_owned()),
        at: None,
    }];

    let asked = granting(&would, false).text();

    assert!(
        asked.contains(
            "USENET_PASS, yours, handed to sabnzbd, which fills download.usenet — approve with \
             --approve USENET_PASS@sabnzbd, or decline with --decline USENET_PASS@sabnzbd"
        ),
        "{asked}"
    );
}

/// **The media server's administrator a request service would be granted is named as
/// what crosses: its username and password.** A grant the request service's ask of the
/// identity source carries, held as an administrator's password, says so; the same setting
/// granted for any other ask is named as a credential is.
#[test]
fn the_administrator_a_request_service_signs_in_as_is_named_as_its_username_and_password() {
    let administrator = lemonfiber_core::plugin::Grant {
        credential: "JELLYFIN_ADMIN_PASSWORD".to_owned(),
        owner: lemonfiber_core::plugin::Owner::Service("jellyfin".to_owned()),
        serves: "identity.source".to_owned(),
        asks: Some("ombi".to_owned()),
        at: None,
    };
    let mut would = super::super::tests::recorded("ombi", None);
    would.granted = vec![
        administrator.clone(),
        lemonfiber_core::plugin::Grant {
            serves: "library.curate".to_owned(),
            ..administrator
        },
    ];

    let asked = granting(&would, false).text();

    assert!(
        asked.contains(
            "JELLYFIN_ADMIN_PASSWORD, the username and password of jellyfin's administrator, \
             carried to ombi to sign it in through jellyfin — approve with --approve \
             JELLYFIN_ADMIN_PASSWORD@ombi"
        ) && asked.contains(
            "JELLYFIN_ADMIN_PASSWORD, jellyfin's, carried to ombi for its ask of library.curate"
        ),
        "{asked}"
    );
}

#[test]
fn a_claim_recipe_is_said_to_run_once_the_part_is_claimed() {
    let claiming = Recipe {
        on: lemonfiber_core::plugin::On::Claim,
        ..recipe()
    };
    let said = recipes(&[claiming]).text();
    assert!(
        said.contains("runs once the part it claims is lemonfiber's, asking for nothing"),
        "{said}"
    );
    assert!(!said.contains("asked for by name"), "{said}");
}

/// **An install that has to reach lemonfiber says what it opens, what stays closed and how it is
/// approved, before it is approved; and once it was, what stops it.** It is never listed among
/// the credentials that may be declined.
#[test]
fn what_has_to_reach_lemonfiber_is_said_apart_from_the_credentials() {
    let mut would = super::super::tests::recorded("charts", None);
    would.granted = vec![lemonfiber_core::plugin::Grant::of_the_core(
        "charts-adapter",
        "metrics.render",
    )];

    let asked = granting(&would, false).text();
    let given = granting(&would, true).text();

    for said in [
        "It has to reach lemonfiber, which only you can let it",
        "charts-adapter, to ",
        "Everything else stays closed",
        "Approve it with --approve core@charts; without it nothing is installed",
    ] {
        assert!(asked.contains(said), "{said}: {asked}");
    }
    assert!(!asked.contains("--decline"), "{asked}");
    assert!(
        given.contains("You let it reach lemonfiber")
            && given.contains("lemonfiber credentials revoke charts core stops it"),
        "{given}"
    );
    assert!(!given.contains("--approve"), "{given}");
}
