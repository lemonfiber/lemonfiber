//! What the operator chooses for the accounts a restore brought back: let somebody back in whom
//! it could not keep out, keep somebody out, or say yes to everybody who comes back. None of it
//! starts anything: the next start goes on.

use super::{coming, forgotten, loaded, may_go, Back, Owed, Phase, AGAIN};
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
/// Returns the refusal where the last restore names nobody so or waits for no yes, where that
/// account cannot be chosen for, where the offer answered is not the one that stands, where what
/// the restore left cannot be read or written, or where another operation holds the stack.
pub(crate) async fn chosen(ctx: &Ctx, asked: &Choosing) -> Result<HouseholdChoice, Box<Problem>> {
    let choice = (asked.choice, asked.name.as_deref().unwrap_or_default());
    let Some(answered) = asked.agreement.as_deref() else {
        let owed = loaded(ctx)?;
        return found(owed.as_ref(), choice).map(|one| one.report(false));
    };
    let claim = engine::claimed(ctx, CHOOSING).await?;
    let done = carried(ctx, choice, answered);
    engine::released(claim).await;
    done
}

/// [`chosen`] with its offer `answered` and the stack held.
fn carried(
    ctx: &Ctx,
    choice: (Choice, &str),
    answered: &str,
) -> Result<HouseholdChoice, Box<Problem>> {
    let mut owed = loaded(ctx)?;
    let one = found(owed.as_ref(), choice)?;
    let report = one.report(true);
    if answered != report.offer {
        return Err(Box::new(moved(&report.offer)));
    }
    let id = one.id().map(str::to_owned);
    if let Some(owed) = &mut owed {
        owed.chosen(choice.0, id.as_deref());
    }
    let owed = owed.filter(|owed| owed.phase != Phase::Agreed || !owed.staying.barred.is_empty());
    let at = ctx.archives.as_ref();
    let at = at.map(|kept| kept.paths.household_owed());
    record::keep(at.as_deref(), &owed)?;
    if owed.is_none() {
        forgotten(ctx);
    }
    if let Some(id) = id.filter(|_| choice.0 == Choice::LetIn) {
        removals::stays(ctx, &id);
    }
    Ok(report)
}

impl Owed {
    /// Take `choice` in, for the account `id` where it is about one.
    fn chosen(&mut self, choice: Choice, id: Option<&str>) {
        let ids = || id.map(str::to_owned);
        match choice {
            Choice::LetIn => {
                self.stuck.retain(|one| Some(one.id.as_str()) != id);
                self.staying.let_in.extend(ids());
            }
            Choice::KeepOut => {
                self.back.retain(|one| Some(one.id.as_str()) != id);
                self.staying.barred.extend(ids());
            }
            Choice::Agree => {
                self.back.clear();
                self.phase = Phase::Agreed;
            }
        }
    }
}

/// What is chosen for.
enum One<'a> {
    /// One that could not be kept out, to let in.
    Stuck(&'a Stuck),
    /// One that comes back, to keep out.
    Back(&'a Back),
    /// Everybody who comes back, to say yes to.
    All(&'a [Back]),
}

impl One<'_> {
    /// The media server's id for it, where it is one.
    fn id(&self) -> Option<&str> {
        match self {
            Self::Stuck(one) => Some(&one.id),
            Self::Back(one) => Some(&one.id),
            Self::All(_) => None,
        }
    }

    /// What choosing so comes to, `done` or only said.
    fn report(&self, done: bool) -> HouseholdChoice {
        let (choice, name, said) = match self {
            Self::Stuck(one) => (Choice::LetIn, Some(&one.name), let_in(one)),
            Self::Back(one) => (Choice::KeepOut, Some(&one.name), kept_out(&one.name)),
            Self::All(_) => (Choice::Agree, None, EVERYBODY.to_owned()),
        };
        let all = match self {
            Self::All(all) => *all,
            Self::Stuck(_) | Self::Back(_) => &[],
        };
        let mut words: Vec<&str> = self.id().into_iter().collect();
        words.extend(all.iter().flat_map(|one| [one.id.as_str(), &one.name]));
        words.push(&said);
        HouseholdChoice {
            rehearsed: false,
            name: name.cloned(),
            names: coming(all),
            choice,
            done,
            offer: crate::agreement::over(&words),
            said,
            next: AGAIN.to_owned(),
        }
    }
}

/// What follows from saying yes to everybody who comes back.
const EVERYBODY: &str =
    "Everybody named comes back with the password they had when the backup was \
                         made, and can sign in once the stack is started";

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
        "{name} comes back with the backup. Kept out, their account is switched off before anybody \
         can sign in, with everything in it, and lemonfiber reissue {name} gives them a new way in"
    )
}

/// What `choice` can be made for, of what the last restore left `owed`: the account it names, or
/// everybody who comes back.
///
/// # Errors
///
/// Returns the refusal where it names nobody so or waits for no yes, or the choice cannot be made
/// for them.
fn found<'a>(
    owed: Option<&'a Owed>,
    (choice, name): (Choice, &str),
) -> Result<One<'a>, Box<Problem>> {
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
        Choice::Agree if owed.is_some_and(|owed| owed.phase == Phase::Asking) => Ok(One::All(back)),
        Choice::Agree => Err(Box::new(unasked())),
    }
}

/// No restore waits for a yes to who comes back.
fn unasked() -> Problem {
    Problem::declared(
        NOT_NAMED,
        "No restore waits for a yes to who comes back, so nothing was changed",
    )
    .in_state(State::Guided)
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

/// The offer answered is not `standing`, the one made now.
fn moved(standing: &str) -> Problem {
    Problem::declared(
        CHOICE_MOVED,
        "That was agreed to against a different reading of who comes back, so nothing was changed",
    )
    .with_detail(format!("the offer standing now is {standing}"))
    .in_state(State::Guided)
}

#[cfg(test)]
mod tests;
