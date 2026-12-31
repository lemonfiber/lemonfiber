use std::sync::Arc;

use lemonfiber_fixtures::owning;

use super::{OwnedCheck, Part};
use crate::doctor::{Check as _, Verdict};
use crate::error::{Problem, Remedy};
use crate::plugin::Accounts;
use crate::ports::service::{Owner, Ownership, Unheld};

/// How a part the check asks answers.
#[derive(Clone, Copy)]
enum Asked {
    /// With who holds it.
    Holding(Owner),
    /// Not at all.
    Silent,
    /// It cannot be asked over its contract.
    Unaskable,
    /// Refusing the credential lemonfiber holds for it.
    Refusing,
}

/// The verdicts the check comes to over `parts`, each a part answering as given.
async fn verdicts(parts: Vec<Asked>) -> Vec<Verdict> {
    OwnedCheck::new(
        parts
            .into_iter()
            .enumerate()
            .map(|(at, answer)| {
                (
                    Part {
                        id: format!("part-{at}"),
                        name: format!("Part {at}"),
                        secrets: vec!["CLAIMER_PASSWORD".to_owned()],
                        accounts: None,
                        opts: false,
                        outside: false,
                    },
                    match answer {
                        Asked::Holding(owner) => Some(owning::Part::answering(Some(owner))),
                        Asked::Silent => Some(owning::Part::answering(None)),
                        Asked::Unaskable => None,
                        Asked::Refusing => Some(owning::Part::refusing()),
                    }
                    .map(|part| Arc::new(part) as Arc<dyn Ownership>),
                )
            })
            .collect(),
    )
    .run()
    .await
    .into_iter()
    .map(|finding| finding.verdict)
    .collect()
}

fn warned_with(verdict: &Verdict, said: &str) -> bool {
    matches!(verdict, Verdict::Warn(problem)
        if problem.code.as_str() == "CONFIG-11"
            && format!("{problem:?}").contains(said))
}

#[tokio::test]
async fn a_part_held_by_lemonfiber_passes_and_one_taking_up_its_claim_too() {
    let verdicts = verdicts(vec![
        Asked::Holding(Owner::Ours),
        Asked::Holding(Owner::Settling),
    ])
    .await;
    assert!(
        verdicts
            .iter()
            .all(|verdict| matches!(verdict, Verdict::Pass { .. })),
        "{verdicts:?}"
    );
}

#[tokio::test]
async fn a_part_nobody_holds_or_somebody_else_holds_is_a_warning_naming_what_to_do() {
    let verdicts = verdicts(vec![
        Asked::Holding(Owner::Open),
        Asked::Holding(Owner::Theirs),
    ])
    .await;
    assert!(
        verdicts
            .first()
            .is_some_and(|one| warned_with(one, "lemonfiber seed")),
        "{verdicts:?}"
    );
    assert!(
        verdicts
            .get(1)
            .is_some_and(|one| warned_with(one, "CLAIMER_PASSWORD")),
        "{verdicts:?}"
    );
}

/// The problem reported of a part somebody else holds whose accounts are kept as `accounts`
/// says.
async fn theirs(accounts: Option<Accounts>) -> Option<Problem> {
    let part = Part {
        id: "part".to_owned(),
        name: "Part".to_owned(),
        secrets: Vec::new(),
        accounts,
        opts: false,
        outside: false,
    };
    let owner = Arc::new(owning::Part::answering(Some(Owner::Theirs))) as Arc<dyn Ownership>;
    OwnedCheck::new(vec![(part, Some(owner))])
        .run()
        .await
        .into_iter()
        .find_map(|finding| match finding.verdict {
            Verdict::Warn(problem) => Some(problem),
            _ => None,
        })
}

#[tokio::test]
async fn a_part_somebody_else_holds_is_freed_by_deleting_where_its_accounts_are_kept() {
    let found = theirs(Some(Accounts {
        plugin: "claimer".to_owned(),
        trees: vec!["/srv/stack/mounts/claimer-db".into()],
    }))
    .await;

    assert!(
        found.as_ref().is_some_and(|problem| problem
            .meaning
            .contains("Only a Part holding no account can be claimed")
            && problem.meaning.contains("/srv/stack/mounts/claimer-db")),
        "{found:?}"
    );
    assert_eq!(
        found.map(|problem| problem.remedies),
        Some(vec![Remedy::new(
            "Remove claimer, delete what is named below, and install it again: only a Part \
             holding no account can be claimed"
        )
        .with_detail("/srv/stack/mounts/claimer-db")])
    );
}

#[tokio::test]
async fn a_part_somebody_else_holds_naming_nowhere_for_its_accounts_is_freed_by_its_configuration()
{
    assert_eq!(
        theirs(None).await.map(|problem| problem.remedies),
        Some(vec![Remedy::new(
            "If that was not you, reset Part's configuration and run lemonfiber seed"
        )])
    );
}

#[tokio::test]
async fn a_part_that_cannot_be_asked_over_its_contract_is_a_warning_never_a_pass() {
    let verdicts = verdicts(vec![Asked::Unaskable]).await;
    assert!(
        verdicts
            .iter()
            .all(|verdict| warned_with(verdict, "could not be asked")),
        "{verdicts:?}"
    );
}

#[tokio::test]
async fn a_part_not_answering_yet_could_not_be_asked_and_is_never_a_pass_or_anybodys() {
    let verdicts = verdicts(vec![Asked::Silent]).await;
    assert!(
        matches!(verdicts.as_slice(), [Verdict::Unverified { reason, .. }]
            if reason == "Part 0 could not be asked who holds it: part is not answering"),
        "{verdicts:?}"
    );
}

#[tokio::test]
async fn a_machine_with_no_part_claimed_first_skips_the_check() {
    let verdicts = verdicts(Vec::new()).await;
    assert!(
        matches!(verdicts.as_slice(), [Verdict::Skipped { .. }]),
        "{verdicts:?}"
    );
}

#[tokio::test]
async fn a_part_refusing_the_credential_while_it_starts_is_unverified_never_anybodys() {
    let verdicts = verdicts(vec![Asked::Refusing]).await;

    assert!(
        matches!(verdicts.as_slice(), [Verdict::Unverified { reason, .. }]
            if reason == "Part 0 could not be asked who holds it: part rejected the credential"),
        "{verdicts:?}"
    );
}

#[tokio::test]
async fn a_part_answering_with_no_answer_while_it_starts_is_unverified_never_anybodys() {
    let found = OwnedCheck::new(vec![(
        Part {
            id: "part-0".to_owned(),
            name: "Part 0".to_owned(),
            secrets: Vec::new(),
            accounts: None,
            opts: false,
            outside: false,
        },
        Some(Arc::new(owning::Part::garbled("502 Bad Gateway")) as Arc<dyn Ownership>),
    )])
    .run()
    .await;
    assert!(
        matches!(found.as_slice(), [one] if matches!(&one.verdict, Verdict::Unverified { reason, .. }
            if reason.ends_with("answered unexpectedly: 502 Bad Gateway"))),
        "{found:?}"
    );
    assert!(
        !format!("{found:?}").contains("Anybody may hold"),
        "{found:?}"
    );
}

/// The findings the check comes to over one part speaking a minor that declares `opt_out`,
/// answering as `part` does, each as its id and verdict.
async fn opting(part: owning::Part) -> Vec<(String, Verdict)> {
    OwnedCheck::new(vec![(
        Part {
            id: "plex".to_owned(),
            name: "Plex".to_owned(),
            secrets: Vec::new(),
            accounts: None,
            opts: true,
            outside: false,
        },
        Some(Arc::new(part) as Arc<dyn Ownership>),
    )])
    .run()
    .await
    .into_iter()
    .map(|finding| (finding.check, finding.verdict))
    .collect()
}

/// An opt-out plex.tv did not hold, answered as it answers a request without a token.
fn unheld(opt_out: &str) -> Unheld {
    Unheld {
        opt_out: opt_out.to_owned(),
        status: Some(401),
        answer: "Please sign in.".to_owned(),
    }
}

#[tokio::test]
async fn each_opt_out_a_held_part_does_not_hold_is_one_finding_naming_it_and_the_answer() {
    let found = opting(
        owning::Part::answering(Some(Owner::Ours))
            .unheld(vec![unheld("optOutPlayback"), unheld("optOutLibraryStats")]),
    )
    .await;
    let ids: Vec<&str> = found.iter().map(|(id, _)| id.as_str()).collect();
    assert_eq!(
        ids,
        [
            "config.claimed.plex",
            "config.claimed.sharing.plex.optOutPlayback",
            "config.claimed.sharing.plex.optOutLibraryStats",
        ]
    );
    for (at, opt_out) in [(1, "optOutPlayback"), (2, "optOutLibraryStats")] {
        assert!(
            found.get(at).is_some_and(|(_, verdict)| matches!(verdict, Verdict::Warn(problem)
                if problem.code.as_str() == "CONFIG-12"
                    && format!("{problem:?}").contains(opt_out)
                    && problem.detail.as_deref() == Some("it answered with status 401: Please sign in.")
                    && format!("{problem:?}").contains("Plex"))),
            "{found:?}"
        );
    }
}

#[tokio::test]
async fn a_held_part_holding_every_opt_out_reports_nothing_of_them() {
    let part = owning::Part::answering(Some(Owner::Ours));
    let found = opting(part).await;
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(matches!(found.first(), Some((_, Verdict::Pass { .. }))));
}

#[tokio::test]
async fn only_a_part_lemonfiber_holds_at_a_minor_declaring_it_is_asked_to_opt_out() {
    for holder in [Owner::Open, Owner::Settling, Owner::Theirs] {
        let found = opting(owning::Part::answering(Some(holder)).unheld(vec![unheld("x")])).await;
        assert_eq!(found.len(), 1, "{holder:?}: {found:?}");
    }
    let part = Arc::new(owning::Part::answering(Some(Owner::Ours)).unheld(vec![unheld("x")]));
    let found = OwnedCheck::new(vec![(
        Part {
            id: "plex".to_owned(),
            name: "Plex".to_owned(),
            secrets: Vec::new(),
            accounts: None,
            opts: false,
            outside: false,
        },
        Some(Arc::clone(&part) as Arc<dyn Ownership>),
    )])
    .run()
    .await;
    assert_eq!(found.len(), 1);
    assert_eq!(part.opt_outs(), 0);
}

#[tokio::test]
async fn a_part_keeping_no_opt_out_says_so_and_one_not_answering_is_unverified() {
    let found = opting(owning::Part::answering(Some(Owner::Ours)).opting_unsupported()).await;
    assert!(
        matches!(found.get(1), Some((id, Verdict::Skipped { reason }))
            if id == "config.claimed.sharing.plex" && reason.contains("keeps no opt-out")),
        "{found:?}"
    );
    let found = opting(owning::Part::answering(Some(Owner::Ours)).opting_unanswered()).await;
    assert!(
        matches!(found.get(1), Some((_, Verdict::Unverified { reason, .. }))
            if reason.contains("could not be asked to opt its account out")),
        "{found:?}"
    );
}

/// A part held through an outside account by a plugin that cannot be asked to opt it out is
/// said to share what nobody knows, and asked nothing.
#[tokio::test]
async fn an_outside_account_nobody_can_be_asked_to_opt_out_is_said_to_be_unknown() {
    for (holder, outside, findings) in [
        (Owner::Ours, true, 2),
        (Owner::Ours, false, 1),
        (Owner::Theirs, true, 1),
    ] {
        let part = Arc::new(owning::Part::answering(Some(holder)));
        let found = OwnedCheck::new(vec![(
            Part {
                id: "plex".to_owned(),
                name: "Plex".to_owned(),
                secrets: Vec::new(),
                accounts: None,
                opts: false,
                outside,
            },
            Some(Arc::clone(&part) as Arc<dyn Ownership>),
        )])
        .run()
        .await;

        assert_eq!(found.len(), findings, "{holder:?}: {found:?}");
        assert_eq!(part.opt_outs(), 0);
        let unknown = found.iter().any(|one| {
            one.check == "config.claimed.sharing.plex"
                && matches!(&one.verdict, Verdict::Unverified { reason, .. }
                    if reason.contains("is not known"))
        });
        assert_eq!(unknown, findings == 2, "{found:?}");
    }
}
