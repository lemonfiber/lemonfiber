//! What a rehearsal refuses, and how each refusal is told apart from the other.

use super::super::refusing::refused;
use super::super::{not_taught_yet, verdict, Asked, Rehearsal, THE_WALK_IS_THE_OBSERVATION};
use super::reasoning;
use crate::app::Command;

/// A command that has not been taught to rehearse is refused rather than run.
///
/// Nothing carries this verdict today — every command that changes something has
/// since been taught to say what it would change — so the answer is handed over
/// directly rather than asked of a command. That is the point of it: this is the
/// escape hatch whoever adds the next command gets, and an escape hatch nothing
/// has ever been through is one nobody knows the shape of. What it must do is
/// refuse, and refuse under its own code: an operator who typed `--dry-run` and
/// was quietly run for real is the failure the whole flag exists to prevent, and
/// "this one has not been taught yet" is a different thing to be told from "this
/// one cannot be rehearsed at all".
#[test]
fn a_command_nobody_has_taught_to_rehearse_is_refused_under_its_own_code() {
    let untaught = Asked {
        named: "invent",
        rehearsal: Rehearsal::Untaught,
        disturbs: None,
        answers: &[],
    };

    // Carried as a `Result` rather than opened with a `let ... else`. The else
    // arm is a region no passing run enters, and the coverage gate counts it
    // against this file — the same reason the test below reaches for
    // `reasoning` instead of `matches!`.
    let answer = verdict(&untaught).map_err(|refusal| refusal.code);

    assert_eq!(answer, Err(not_taught_yet(untaught.named).code));
    assert_ne!(
        answer,
        Err(refused(&untaught, THE_WALK_IS_THE_OBSERVATION).code),
        "not taught yet and cannot be rehearsed are different things to be told"
    );
}

/// The two refusals are told apart by their code, which is what an operator
/// searches for and what a surface keys off.
#[test]
fn the_two_refusals_carry_codes_of_their_own() {
    // `not_taught_yet` builds its refusal from the command's name rather than from
    // its verdict, so any command names one — which matters, because nothing
    // carries `Untaught` today. What is asked here is about the two sentences, not
    // about which command happens to be on the board when somebody reads them.
    let untaught = Command::Seed.asked();
    let never = (Command::Walkthrough { item: None }).asked();
    // Read with `reasoning` rather than with `matches!`, which expands to a match
    // whose second arm is only taken when the assertion is about to fail — a region
    // no passing run enters and one the coverage gate counts.
    assert!(
        reasoning(never.rehearsal).is_some(),
        "a walkthrough should refuse the flag outright"
    );
    // Put through the decision as well as read off the verdict. This crate is
    // compiled twice and each copy is counted on its own, so an arm entered only
    // by the other copy is an arm this one is charged for.
    assert!(
        verdict(&never).is_err(),
        "the decision refuses what cannot be rehearsed"
    );
    assert_ne!(
        not_taught_yet(untaught.named).code,
        refused(&never, "the reason it gives").code,
        "a gap being closed and a limitation that will not change read alike"
    );
}

/// A refusal says which command refused, because an operator running a script
/// sees the message without the command beside it.
#[test]
fn a_refusal_names_the_command_it_refused() {
    let one = Command::Seed.asked();
    assert!(
        not_taught_yet(one.named).summary.contains("seed"),
        "a refusal that does not name the command leaves the operator guessing"
    );
}
