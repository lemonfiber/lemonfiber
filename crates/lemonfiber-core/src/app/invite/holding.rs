//! What the media server holds of a limit once it was written on an account.
//!
//! Read back rather than believed: a media server can answer that it took a change and hold
//! what it held before. One that does not stand is written once more before anybody is told.

use std::collections::BTreeSet;

use crate::model::{LimitPart, LimitStands};
use crate::ports::service::{Access, Allowed, Certificate, Failure, Household, Member, Unrated};

/// How many times a limit is written before it is said not to stand.
const TRIES: usize = 2;

/// What is written beside a limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Beside {
    /// Nothing.
    Nothing,
    /// That its person can claim the account.
    Claimable,
}

/// What an account may watch after a limit was written on it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Kept {
    /// What the media server holds, or what was asked for where it could not be read.
    pub(super) access: Access,
    /// How that stands to what was asked for.
    pub(super) stands: LimitStands,
    /// Each part of the limit that does not stand: it opens more than was asked for.
    pub(super) not_held: Vec<LimitPart>,
    /// Each part that opens less than was asked for.
    pub(super) narrower: Vec<LimitPart>,
}

impl Kept {
    /// `access` as it is, where no limit was asked for or none is written yet.
    pub(super) const fn as_asked(access: Access) -> Self {
        Self {
            access,
            stands: LimitStands::AsAsked,
            not_held: Vec::new(),
            narrower: Vec::new(),
        }
    }
}

/// Write `allowed` on the account of `member`, with what goes `beside` it, and answer what the
/// media server holds of it then.
///
/// # Errors
///
/// Where the media server does not say that it took it.
pub(super) async fn written(
    server: &dyn Household,
    member: &Member,
    allowed: &Allowed,
    beside: Beside,
) -> Result<Kept, Failure> {
    let mut held = None;
    for _ in 0..TRIES {
        match beside {
            Beside::Nothing => server.allow(&member.id, allowed).await?,
            Beside::Claimable => server.claimable(&member.id, allowed).await?,
        }
        held = read(server, &member.id).await;
        if held.as_ref().is_some_and(|held| exactly(held, allowed)) {
            break;
        }
    }
    let Some(access) = held else {
        return Ok(Kept {
            access: asked(&member.access, allowed),
            stands: LimitStands::NotKnown,
            not_held: Vec::new(),
            narrower: Vec::new(),
        });
    };
    Ok(judged(server, access, allowed).await)
}

/// What an account that may watch what is in `access` may watch once `allowed` stands on it.
pub(super) fn asked(access: &Access, allowed: &Allowed) -> Access {
    Access {
        every_library: access.every_library && allowed.libraries.is_none(),
        libraries: allowed
            .libraries
            .clone()
            .unwrap_or_else(|| access.libraries.clone()),
        age_limit: allowed.age_limit.or(access.age_limit),
        unrated: allowed.unrated.unwrap_or(access.unrated),
        ..access.clone()
    }
}

/// What the account `id` may watch, where the media server says.
async fn read(server: &dyn Household, id: &str) -> Option<Access> {
    let accounts = server.household().await.ok()?;
    let account = accounts.into_iter().find(|one| one.id == id)?;
    Some(account.access)
}

/// Whether `held` is what `allowed` asks for, to the letter.
fn exactly(held: &Access, allowed: &Allowed) -> bool {
    libraries(held, allowed) == Opens::AsMuch
        && allowed
            .age_limit
            .is_none_or(|age| held.age_limit == Some(age))
        && allowed
            .unrated
            .is_none_or(|unrated| held.unrated == unrated)
}

/// How much one part of what is held opens beside what was asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Opens {
    /// The same.
    AsMuch,
    /// Less.
    Less,
    /// More, or something the media server does not name.
    More,
    /// That cannot be told.
    NotKnown,
}

/// How `access`, which the media server holds, stands to what `allowed` asks for: it stands
/// where it opens no more than that.
async fn judged(server: &dyn Household, access: Access, allowed: &Allowed) -> Kept {
    if exactly(&access, allowed) {
        return Kept::as_asked(access);
    }
    let certificates = server.ratings().await.ok();
    let parts = [
        (LimitPart::Libraries, libraries(&access, allowed)),
        (
            LimitPart::AgeLimit,
            age(access.age_limit, allowed.age_limit, certificates.as_deref()),
        ),
        (LimitPart::Unrated, unrated(access.unrated, allowed.unrated)),
    ];
    let of = |wanted: Opens| -> Vec<LimitPart> {
        parts
            .iter()
            .filter(|(_, opens)| *opens == wanted)
            .map(|(part, _)| *part)
            .collect()
    };
    let not_held = of(Opens::More);
    let stands = if !not_held.is_empty() {
        LimitStands::Differs
    } else if of(Opens::NotKnown).is_empty() {
        LimitStands::AsAsked
    } else {
        LimitStands::NotKnown
    };
    Kept {
        narrower: of(Opens::Less),
        access,
        stands,
        not_held,
    }
}

/// How the libraries of `held` stand to those `allowed` names. Every library is more than any
/// that were named, since one that is made later is among them.
fn libraries(held: &Access, allowed: &Allowed) -> Opens {
    let Some(asked) = &allowed.libraries else {
        return Opens::AsMuch;
    };
    let asked: BTreeSet<&String> = asked.iter().collect();
    let opens: BTreeSet<&String> = held.libraries.iter().collect();
    if held.every_library || !opens.is_subset(&asked) {
        Opens::More
    } else if opens == asked {
        Opens::AsMuch
    } else {
        Opens::Less
    }
}

/// How the age limit `held` stands to the one `asked` for, by the `certificates` the media
/// server names between the two. An account without a limit is held to none.
fn age(held: Option<u32>, asked: Option<u32>, certificates: Option<&[Certificate]>) -> Opens {
    let Some(asked) = asked else {
        return Opens::AsMuch;
    };
    let Some(held) = held else {
        return Opens::More;
    };
    let (below, above) = (asked.min(held), asked.max(held));
    let between = certificates
        .filter(|named| !named.is_empty())
        .map(|named| named.iter().any(|one| one.age > below && one.age <= above));
    if asked == held || between == Some(false) {
        Opens::AsMuch
    } else if held < asked {
        Opens::Less
    } else if between.is_some() {
        Opens::More
    } else {
        Opens::NotKnown
    }
}

/// How `held`, what becomes of content with no rating, stands to what was `asked` for.
fn unrated(held: Unrated, asked: Option<Unrated>) -> Opens {
    match (held, asked) {
        (Unrated::LetThrough, Some(Unrated::HeldBack)) => Opens::More,
        (Unrated::HeldBack, Some(Unrated::LetThrough)) => Opens::Less,
        _ => Opens::AsMuch,
    }
}

#[cfg(test)]
mod tests;
