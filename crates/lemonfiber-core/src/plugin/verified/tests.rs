use super::{against, standing, Standing, Verification};
use crate::doctor::{Category, Finding, Verdict};
use crate::error::{Code, Problem, Remedy};

/// A finding under a named check, which is the key the whole rule turns on.
fn finding(check: &str, verdict: Verdict) -> Finding {
    Finding {
        check: check.to_owned(),
        category: Category::Network,
        title: format!("what {check} establishes"),
        service: None,
        service_name: None,
        caused_by: None,
        said: None,
        onset: None,
        verdict,
        origin: crate::origin::Origin::Bundled,
        disruptive: None,
    }
}

/// A verdict that is raising something, at either height.
fn raised(failing: bool) -> Verdict {
    let problem = Problem::new(
        Code::new("TEST-1"),
        "It broke",
        "The thing did not happen",
        Remedy::new("Try again"),
    );
    if failing {
        Verdict::Fail(problem)
    } else {
        Verdict::Warn(problem)
    }
}

/// A verdict that says nothing could be established.
fn untold() -> Verdict {
    Verdict::Unverified {
        reason: "nothing answered".to_owned(),
        remedy: Remedy::new("Try again"),
    }
}

/// The checks a run names, in the order the doctor produced them.
fn named(verification: &[super::Changed]) -> Vec<String> {
    verification
        .iter()
        .map(|one| one.now.check.clone())
        .collect()
}

/// The whole of what the rule buys: a check the install made worse is named, and
/// one that was already failing is not — which is the difference between *this
/// install broke it* and *this machine was already like that*.
#[test]
fn a_check_this_install_made_worse_is_named_and_one_already_failing_is_not() {
    let before = vec![
        finding("network.bindings", Verdict::Pass { note: None }),
        finding("providers.usenet", raised(true)),
    ];
    let after = vec![
        finding("network.bindings", raised(true)),
        finding("providers.usenet", raised(true)),
    ];

    let verification = against(&before, &after, &[]);
    assert_eq!(named(&verification.broke), vec!["network.bindings"]);
    assert!(verification.unsettled.is_empty());
    assert!(!verification.held(), "a broken check stops the install");
}

/// A warning the install turns into a failure is the install making it worse, and
/// a ladder of two rungs is what catches it. One rung for *raising something* would
/// call this no change at all.
#[test]
fn a_warning_this_install_turned_into_a_failure_is_named() {
    let before = vec![finding("storage.space", raised(false))];
    let after = vec![finding("storage.space", raised(true))];

    let verification = against(&before, &after, &[]);
    assert_eq!(named(&verification.broke), vec!["storage.space"]);
}

/// A check that goes quiet is not an install to reverse, and neither is a check
/// that was not raised before and holds now.
#[test]
fn a_check_that_stopped_being_raised_is_no_event_at_all() {
    let before = vec![
        finding("storage.space", raised(true)),
        finding("environment.engine", raised(false)),
    ];
    let after = vec![finding("storage.space", Verdict::Pass { note: None })];

    let verification = against(&before, &after, &[]);
    assert!(
        verification.broke.is_empty(),
        "an improvement is not a break"
    );
    assert!(verification.unsettled.is_empty());
    assert!(verification.held());
}

/// A check nothing raised beforehand and that fails now is this install's doing,
/// because absent reads as holding — which is the same rule the repair's proof
/// takes, read backwards.
#[test]
fn a_check_that_was_not_raised_before_and_fails_now_counts_against_the_install() {
    let after = vec![finding("network.bindings", raised(true))];

    let verification = against(&[], &after, &[]);
    assert_eq!(named(&verification.broke), vec!["network.bindings"]);
}

/// Assurance that was there and is not says so, and does not stop the install: the
/// check is not failing, it is saying it could not tell, and reversing on that
/// would punish a plugin for a provider that was unreachable for a moment.
#[test]
fn a_check_that_could_no_longer_be_told_is_unsettled_rather_than_broken() {
    let before = vec![finding("providers.usenet", Verdict::Pass { note: None })];
    let after = vec![finding("providers.usenet", untold())];

    let verification = against(&before, &after, &[]);
    assert!(verification.broke.is_empty());
    assert_eq!(named(&verification.unsettled), vec!["providers.usenet"]);
    assert!(
        verification.held(),
        "what could not be told does not take an install back"
    );
}

/// And the mirror: failing now, with nothing beforehand to say whether it was.
/// Naming the install as the cause would be a guess with a reversal attached.
#[test]
fn a_check_that_could_not_be_told_before_and_fails_now_is_unsettled_too() {
    let before = vec![finding("guides.reachable", untold())];
    let after = vec![finding("guides.reachable", raised(true))];

    let verification = against(&before, &after, &[]);
    assert!(verification.broke.is_empty());
    assert_eq!(named(&verification.unsettled), vec!["guides.reachable"]);
    assert_eq!(
        verification
            .unsettled
            .first()
            .and_then(|one| one.before.clone()),
        Some(untold()),
        "how it read before is carried, so the reader can see there was nothing to compare"
    );
}

/// One that could not be told before and cannot be told now has not changed, and
/// one that could not be told before and holds now is an improvement. Neither is
/// worth a line.
#[test]
fn what_could_never_be_told_and_what_came_right_are_both_silent() {
    let before = vec![
        finding("guides.reachable", untold()),
        finding("vpn.egress-match", untold()),
    ];
    let after = vec![
        finding("guides.reachable", untold()),
        finding("vpn.egress-match", Verdict::Pass { note: None }),
    ];

    let verification = against(&before, &after, &[]);
    assert!(verification.broke.is_empty());
    assert!(verification.unsettled.is_empty());
}

/// A check that did not apply to this machine found nothing wrong with it, so it
/// holds. Reading skipped as anything else would have an install reversed by a
/// check that declined to run.
#[test]
fn a_skipped_check_holds_and_a_run_that_skips_more_is_not_a_break() {
    let before = vec![finding("services.releases", Verdict::Pass { note: None })];
    let after = vec![finding(
        "services.releases",
        Verdict::Skipped {
            reason: "not asked for".to_owned(),
        },
    )];

    assert_eq!(
        after.first().and_then(|one| standing(&one.verdict)),
        Some(Standing::Held)
    );
    assert!(against(&before, &after, &[]).held());
}

/// Every verdict the doctor can reach has a rung or says it has none, and the one
/// without is the one that must not be comparable to the others.
#[test]
fn every_verdict_says_where_it_stands_or_that_it_cannot() {
    assert_eq!(
        standing(&Verdict::Pass { note: None }),
        Some(Standing::Held)
    );
    assert_eq!(standing(&raised(false)), Some(Standing::Raised));
    assert_eq!(standing(&raised(true)), Some(Standing::Broken));
    assert_eq!(standing(&untold()), None);
    assert!(Standing::Held < Standing::Raised && Standing::Raised < Standing::Broken);
}

/// Nothing changed is what an install needs, and it is the common answer.
#[test]
fn a_run_that_changed_nothing_holds() {
    let verification = Verification {
        broke: Vec::new(),
        unsettled: Vec::new(),
    };
    assert!(verification.held());
}

/// A finding under a named check about `service`.
fn about(check: &str, service: &str, verdict: Verdict) -> Finding {
    Finding {
        service: Some(service.to_owned()),
        ..finding(check, verdict)
    }
}

/// A warning about a service the plugin brings is reported and keeps the install; one
/// about any other service, and a failure about its own, reverse it.
#[test]
fn a_caveat_about_its_own_service_is_reported_and_anything_worse_reverses_it() {
    let before = vec![
        about(
            "network.bindings",
            "audiobookshelf",
            Verdict::Pass { note: None },
        ),
        about("services.health", "jellyfin", Verdict::Pass { note: None }),
        about(
            "services.running",
            "audiobookshelf",
            Verdict::Pass { note: None },
        ),
    ];
    let own = ["audiobookshelf", "audiobookshelf-adapter"];

    let caveat = against(
        &before,
        &[about("network.bindings", "audiobookshelf", raised(false))],
        &own,
    );
    assert!(caveat.held());
    assert_eq!(named(&caveat.unsettled), ["network.bindings"]);
    assert_eq!(
        caveat
            .unsettled
            .first()
            .and_then(|one| one.now.service.as_deref()),
        Some("audiobookshelf")
    );

    let elsewhere = against(
        &before,
        &[about("services.health", "jellyfin", raised(false))],
        &own,
    );
    assert!(!elsewhere.held());
    assert_eq!(named(&elsewhere.broke), ["services.health"]);

    let failing = against(
        &before,
        &[about("services.running", "audiobookshelf", raised(true))],
        &own,
    );
    assert!(!failing.held());
    assert_eq!(named(&failing.broke), ["services.running"]);
}

/// The second reading is taken before the install is recorded, so a move onto the very
/// plugin being installed would read as still on offer; that check is left out.
#[test]
fn whether_a_move_is_on_offer_is_not_held_against_the_install_making_it() {
    let before = vec![finding(
        crate::doctor::moving::CHECK,
        Verdict::Pass { note: None },
    )];
    let after = vec![finding(crate::doctor::moving::CHECK, raised(false))];
    let verification = against(&before, &after, &["audiobookshelf"]);
    assert!(verification.held());
    assert!(verification.unsettled.is_empty());
}

/// Another part still starting when an install is verified is asked who holds it and gets
/// no answer, which the owner check reads as unverified: it never takes the install back.
#[test]
fn another_part_still_starting_when_an_install_is_verified_does_not_reverse_it() {
    let check = "config.claimed.navidrome";
    let before = vec![about(check, "navidrome", Verdict::Pass { note: None })];
    let after = vec![about(check, "navidrome", untold())];

    let verification = against(&before, &after, &["request-gate"]);
    assert!(verification.broke.is_empty(), "{:?}", verification.broke);
    assert!(verification.held());
}

/// A warning about the machine rather than a part of the stack is reported, naming the
/// check, and keeps the install; a failure about the machine, and a warning about another
/// service, reverse it.
#[test]
fn a_warning_about_the_machine_is_reported_and_a_failure_or_another_service_reverses_it() {
    let before = vec![
        finding("storage.quality-headroom", Verdict::Pass { note: None }),
        about("services.health", "jellyfin", Verdict::Pass { note: None }),
    ];
    let own = ["byparr", "byparr-adapter"];

    let machine = against(
        &before,
        &[finding("storage.quality-headroom", raised(false))],
        &own,
    );
    assert!(machine.held());
    assert!(machine.broke.is_empty());
    assert_eq!(named(&machine.unsettled), ["storage.quality-headroom"]);

    let failing = against(
        &before,
        &[finding("storage.quality-headroom", raised(true))],
        &own,
    );
    assert!(!failing.held());
    assert_eq!(named(&failing.broke), ["storage.quality-headroom"]);

    let elsewhere = against(
        &before,
        &[about("services.health", "jellyfin", raised(false))],
        &own,
    );
    assert!(!elsewhere.held());
    assert_eq!(named(&elsewhere.broke), ["services.health"]);
}

/// A check skipped whole before, because nothing was running yet, read none of its
/// parts: a part failing once the install's own services run is unsettled, not this
/// install's doing. A part of another check, and a check sharing only the start of its
/// name, still reverse it.
#[test]
fn a_part_of_a_check_skipped_whole_before_is_unsettled_rather_than_broken() {
    let before = vec![finding(
        "vpn",
        Verdict::Skipped {
            reason: "the stack is not running".to_owned(),
        },
    )];
    let after = vec![
        finding("vpn.tunnel", raised(true)),
        finding("vpnish", raised(true)),
        finding("network.bindings", raised(true)),
    ];

    let verification = against(&before, &after, &[]);
    assert_eq!(named(&verification.unsettled), vec!["vpn.tunnel"]);
    assert_eq!(
        named(&verification.broke),
        vec!["vpnish", "network.bindings"]
    );

    let ran = vec![finding("vpn", Verdict::Pass { note: None })];
    let verification = against(&ran, &[finding("vpn.tunnel", raised(true))], &[]);
    assert_eq!(named(&verification.broke), vec!["vpn.tunnel"]);
}

/// A plugin whose tracker is held inside the stack and published on the network, beside
/// an application that is neither fenced nor held.
fn tracking() -> crate::plugin::Installed {
    let mut tracker = crate::test_support::a_placed("trackarr-tracker", &[], Some(6969));
    tracker.fields.network = Some(lemonfiber_manifest::container::Network {
        internal: lemonfiber_manifest::container::inside::Internal::Declared(true),
        ..lemonfiber_manifest::container::Network::default()
    });
    crate::test_support::an_installed(
        "trackarr",
        vec![
            crate::test_support::a_placed("trackarr-app", &[], Some(3030)),
            tracker,
        ],
    )
}

/// The fence written beside a service the plugin brings publishes that service's ports,
/// so a caveat about where it listens is the plugin's own and keeps the install, as one
/// about the service itself does; a failure about it still reverses it.
#[test]
fn a_caveat_about_the_fence_beside_its_own_service_is_reported_and_keeps_the_install() {
    let own = super::brought(&tracking());
    assert_eq!(
        own,
        ["trackarr-app", "trackarr-tracker", "trackarr-tracker-fence"]
    );
    let mut confined = crate::test_support::a_placed("ntfy", &[], Some(2586));
    confined.fields.posture = lemonfiber_manifest::container::Posture::Confined;
    assert_eq!(
        super::brought(&crate::test_support::an_installed("ntfy", vec![confined])),
        ["ntfy", "ntfy-fence"]
    );
    let own: Vec<&str> = own.iter().map(String::as_str).collect();

    let caveat = against(
        &[],
        &[about(
            "network.bindings",
            "trackarr-tracker-fence",
            raised(false),
        )],
        &own,
    );
    let failing = against(
        &[],
        &[about(
            "network.bindings",
            "trackarr-tracker-fence",
            raised(true),
        )],
        &own,
    );

    assert!(caveat.held());
    assert_eq!(named(&caveat.unsettled), ["network.bindings"]);
    assert_eq!(named(&failing.broke), ["network.bindings"]);
}
