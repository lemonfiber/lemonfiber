use super::{answer, held_back, unheld, InstallOffered, Offline};
use crate::doctor::{Category, Finding, Verdict};
use crate::error::{Problem, Remedy};
use crate::plugin::{Changed, Proving, Verdict as ProofVerdict, Verification};

fn proof(id: &str, came_to: Option<ProofVerdict>) -> Proving {
    Proving {
        proof: id.to_owned(),
        establishes: String::new(),
        of: None,
        asks: "GET /status".to_owned(),
        why: String::new(),
        came_to,
    }
}

fn broke(check: &str, verdict: Verdict) -> Changed {
    Changed {
        now: Finding::in_category(Category::Services, check, "it answers", verdict),
        before: None,
    }
}

#[test]
fn what_held_an_install_back_is_every_proof_that_did_not_hold_and_every_check_it_broke() {
    let proofs = [
        proof("abs.passes", Some(ProofVerdict::Passed)),
        proof(
            "abs.fails",
            Some(ProofVerdict::Failed {
                faults: vec!["status 502".to_owned(), "app is missing".to_owned()],
            }),
        ),
        proof(
            "abs.unrun",
            Some(ProofVerdict::Unproven {
                why: "nothing answered".to_owned(),
            }),
        ),
        proof("abs.unasked", None),
    ];
    let failing = Problem::new(
        crate::error::codes::life::OFFLINE_INSTALL_UNHELD,
        "Jellyfin stopped answering",
        "",
        Remedy::new("Start it"),
    );
    let verified = Verification {
        broke: vec![
            broke("service.jellyfin", Verdict::Fail(failing)),
            broke("service.door", Verdict::Pass { note: None }),
        ],
        unsettled: Vec::new(),
    };

    assert_eq!(
        held_back(&proofs, Some(&verified)),
        [
            "abs.fails: status 502, app is missing",
            "abs.unrun: nothing answered",
            "service.jellyfin: Jellyfin stopped answering",
            "service.door: it answers",
        ]
    );
}

#[test]
fn an_install_that_did_not_hold_says_why_where_it_knows_and_nothing_where_it_does_not() {
    assert_eq!(unheld("audiobookshelf", &[]).detail, None);
    assert_eq!(
        unheld("audiobookshelf", &["abs.fails: status 502".to_owned()]).detail,
        Some("abs.fails: status 502".to_owned())
    );
    assert!(held_back(&[proof("abs.passes", Some(ProofVerdict::Passed))], None).is_empty());
}

/// The part the bundle installs as `plugin`.
fn part(plugin: &str) -> Option<&'static lemonfiber_bundled::Pinned> {
    lemonfiber_bundled::PINNED
        .iter()
        .find(|one| one.first_party.plugin == plugin)
}

/// The plugins `parts` name, in their order.
fn named(parts: &[&lemonfiber_bundled::Pinned]) -> Vec<&'static str> {
    parts.iter().map(|one| one.first_party.plugin).collect()
}

#[test]
fn a_part_is_installed_after_the_parts_providing_what_it_asks_for_and_otherwise_in_turn() {
    let given: Vec<_> = ["audiobookshelf", "door", "flaresolverr", "jellyfin"]
        .into_iter()
        .filter_map(part)
        .collect();
    assert_eq!(given.len(), 4);

    let ordered = super::in_order(given);

    assert_eq!(
        named(&ordered),
        ["audiobookshelf", "flaresolverr", "jellyfin", "door"]
    );
}

/// Installs on offer over gluetun, whose reading lists its egress guard to approve.
fn guarding() -> Offline {
    Offline {
        installs: vec![InstallOffered {
            plugin: "gluetun".to_owned(),
            offer: Some("gluetun-offer".to_owned()),
            why: None,
            taking: Vec::new(),
            approvals: vec!["egress-guard@gluetun".to_owned()],
        }],
        offer: Some("the-offer".to_owned()),
    }
}

#[tokio::test]
async fn a_start_answering_the_offer_without_a_shape_its_install_takes_is_refused_before_it_installs(
) {
    let ctx = crate::test_support::a_context().build();

    let said = answer(&ctx, guarding(), Some("the-offer"), &[]).await;

    let Err(problem) = said else {
        unreachable!("an install whose shape was not approved is refused")
    };
    assert_eq!(problem.code, lemonfiber_error::codes::plugin::UNAPPROVED);
    assert!(
        problem
            .remedies
            .iter()
            .any(|remedy| remedy.detail.as_deref() == Some("egress-guard@gluetun")),
        "{problem:?}"
    );
}

#[tokio::test]
async fn a_start_approving_a_shape_no_install_on_offer_takes_is_refused_before_it_installs() {
    let ctx = crate::test_support::a_context().build();
    let given = [
        "egress-guard@gluetun".to_owned(),
        "render@jellyfin".to_owned(),
    ];

    let said = answer(&ctx, guarding(), Some("the-offer"), &given).await;

    let Err(problem) = said else {
        unreachable!("an approval naming nothing on offer is refused")
    };
    assert_eq!(problem.code, lemonfiber_error::codes::plugin::UNAPPROVED);
    assert!(
        problem
            .summary
            .starts_with("render@jellyfin is not something gluetun"),
        "{problem:?}"
    );
}

#[tokio::test]
async fn a_start_answering_no_offer_leaves_the_installs_on_offer_whatever_it_approves() {
    let ctx = crate::test_support::a_context().build();

    let said = answer(&ctx, guarding(), None, &[]).await;

    let Ok(super::Answered::Unanswered(offline)) = said else {
        unreachable!("a start answering no offer leaves the installs on offer")
    };
    assert_eq!(offline, guarding());
}
