//! What the operator chooses, by name, for one account a restore brought back: let somebody back
//! in whom it could not keep out, or keep somebody out before the next start. Neither starts
//! anything: the next start carries it out.

use super::{loaded, may_go, Back, Owed, AGAIN};
use crate::app::staying::alone::Stuck;
use crate::app::staying::removals;
use crate::app::{engine, record, Ctx};
use crate::error::codes::restore::{CHOICE_MOVED, CHOICE_REFUSED, NOT_NAMED};
use crate::error::{Problem, Remedy, State};
use crate::model::{Choice, Choosing, HouseholdChoice};

/// What choosing is called where it holds the stack.
const CHOOSING: &str = "choice of who comes back";

/// Choose as `asked`, or, until its offer is answered, say what follows from it.
///
/// # Errors
///
/// Returns the refusal where the last restore names nobody so, where that account cannot be
/// chosen for, where the offer answered is not the one that stands, where what the restore left
/// cannot be read or written, or where another operation holds the stack.
pub(crate) async fn chosen(ctx: &Ctx, asked: &Choosing) -> Result<HouseholdChoice, Box<Problem>> {
    let (choice, name) = (asked.choice, asked.name.as_str());
    let Some(answered) = asked.agreement.as_deref() else {
        let owed = loaded(ctx)?;
        return found(owed.as_ref(), choice, name).map(|one| one.report(choice, false));
    };
    let claim = engine::claimed(ctx, CHOOSING).await?;
    let done = carried(ctx, (choice, name), answered);
    engine::released(claim).await;
    done
}

/// [`chosen`] with its offer `answered` and the stack held.
fn carried(
    ctx: &Ctx,
    (choice, name): (Choice, &str),
    answered: &str,
) -> Result<HouseholdChoice, Box<Problem>> {
    let owed = loaded(ctx)?;
    let one = found(owed.as_ref(), choice, name)?;
    let report = one.report(choice, true);
    if answered != report.offer {
        return Err(Box::new(moved(&report)));
    }
    let id = one.id().to_owned();
    let mut owed = owed;
    if let Some(owed) = &mut owed {
        match choice {
            Choice::LetIn => {
                owed.stuck.retain(|one| one.id != id);
                owed.staying.let_in.push(id.clone());
            }
            Choice::KeepOut => {
                owed.back.retain(|one| one.id != id);
                owed.staying.barred.push(id.clone());
            }
        }
    }
    let at = ctx.archives.as_ref();
    let at = at.map(|kept| kept.paths.household_owed());
    record::keep(at.as_deref(), &owed)?;
    if choice == Choice::LetIn {
        removals::stays(ctx, &id);
    }
    Ok(report)
}

/// The account chosen for.
enum One<'a> {
    /// One that could not be kept out.
    Stuck(&'a Stuck),
    /// One that comes back.
    Back(&'a Back),
}

impl One<'_> {
    /// The media server's id for it.
    fn id(&self) -> &str {
        match self {
            Self::Stuck(one) => &one.id,
            Self::Back(one) => &one.id,
        }
    }

    /// What `choice` for it comes to, `done` or only said.
    fn report(&self, choice: Choice, done: bool) -> HouseholdChoice {
        let (name, said) = match self {
            Self::Stuck(one) => (&one.name, let_in(one)),
            Self::Back(one) => (&one.name, kept_out(&one.name)),
        };
        HouseholdChoice {
            rehearsed: false,
            name: name.clone(),
            choice,
            done,
            offer: crate::agreement::over(&[self.id(), &said]),
            said,
            next: AGAIN.to_owned(),
        }
    }
}

/// What follows from letting `one` in.
fn let_in(one: &Stuck) -> String {
    format!(
        "{} could not be kept out ({}). Let in, their account stays as the backup holds it, and \
         the password they had when it was made opens it again",
        one.name, one.why
    )
}

/// What follows from keeping `name` out.
fn kept_out(name: &str) -> String {
    format!(
        "{name} comes back with the backup. Kept out, their account is switched off by the next \
         start before anybody can sign in, with everything in it, and lemonfiber reissue {name} \
         gives them a new way in"
    )
}

/// The account `name` that `choice` can be made for, of what the last restore left `owed`.
///
/// # Errors
///
/// Returns the refusal where it names nobody so, or the choice cannot be made for them.
fn found<'a>(owed: Option<&'a Owed>, choice: Choice, name: &str) -> Result<One<'a>, Box<Problem>> {
    let name = name.trim();
    let is_it = |other: &str| other.eq_ignore_ascii_case(name);
    let (stuck, back) = owed.map_or((&[][..], &[][..]), |owed| (&owed.stuck[..], &owed.back[..]));
    match choice {
        Choice::LetIn => {
            let one = stuck.iter().find(|one| is_it(&one.name));
            let names = stuck.iter().map(|one| one.name.as_str());
            let one = one.ok_or_else(|| Box::new(unnamed(name, names.collect())))?;
            if one.asks {
                Ok(One::Stuck(one))
            } else {
                Err(Box::new(open(&one.name)))
            }
        }
        Choice::KeepOut => {
            let one = back.iter().find(|one| is_it(&one.name));
            let names = back.iter().map(|one| one.name.as_str());
            let one = one.ok_or_else(|| Box::new(unnamed(name, names.collect())))?;
            if may_go(back, one) {
                Ok(One::Back(one))
            } else {
                Err(Box::new(last(&one.name, one.is_own)))
            }
        }
    }
}

/// Nobody called `name` is one of `names`, whom that can be chosen for.
fn unnamed(name: &str, names: Vec<&str>) -> Problem {
    let said = if names.is_empty() {
        "It names nobody that can be chosen for now.".to_owned()
    } else {
        format!("It names {}.", names.join(", "))
    };
    Problem::declared(
        NOT_NAMED,
        format!("The last restore names nobody called {name} for this, so nothing was changed"),
    )
    .with_detail(said)
    .in_state(State::Guided)
}

/// The account `name` opens without a password, or may.
fn open(name: &str) -> Problem {
    Problem::new(
        CHOICE_REFUSED,
        format!("{name} is not let in, because their account may open without a password"),
        "Anybody who knows the name could sign in with it. Nothing was changed.",
        Remedy::new(format!(
            "Run {AGAIN} to try again to keep them out, or restore another backup"
        ))
        .with_detail(AGAIN),
    )
    .in_state(State::Guided)
}

/// The account `name` stays: it is lemonfiber's own, or the last that administers the media
/// server.
fn last(name: &str, is_own: bool) -> Problem {
    let why = if is_own {
        "lemonfiber signs in to the media server with it"
    } else {
        "it is the only one left that administers the media server"
    };
    Problem::new(
        CHOICE_REFUSED,
        format!("{name} cannot be kept out, because {why}"),
        "Without it nobody could look after the media server. Nothing was changed.",
        Remedy::new(format!(
            "Run {AGAIN}, let somebody else administer the media server, then switch it off there"
        ))
        .with_detail(AGAIN),
    )
    .in_state(State::Guided)
}

/// The offer answered is not the one `standing` makes now.
fn moved(standing: &HouseholdChoice) -> Problem {
    Problem::declared(
        CHOICE_MOVED,
        format!(
            "That was agreed to against a different reading of what {} comes back with, so \
             nothing was changed",
            standing.name
        ),
    )
    .with_detail(format!("the offer standing now is {}", standing.offer))
    .in_state(State::Guided)
}

#[cfg(test)]
mod tests;
