//! The words about the people in the household: who is offered an account, whose shelf
//! is read, and what they may ask for.

use lemonfiber_core::app::{
    Allowance, Answer, Arranged, Chosen, Command, Decision, Inviting, Live, PlayFrom, Reissuing,
    Shelf, Viewing, Whom, Wishing,
};
use lemonfiber_core::asking::Policy;
use lemonfiber_core::collected::{Medium, Unit};
use lemonfiber_core::model::{Choice, Choosing};
use lemonfiber_core::ports::media::Kind;
use lemonfiber_core::ports::service::{HowFar, Quota, Unrated, Wish};

use crate::exit::USAGE;
use crate::say::complain;
use lemonfiber::cli::{
    Collected, ComesBackCommand, HouseholdCommand, RawInvite, RawPlay, RawReissue, RawShelf,
    RawTune, RawUnrated, RawWhom, Watching, Wished, Within,
};

/// The command line spells what somebody may watch as three flags and the core carries
/// them as one choice, because they are one decision taken at one moment. Only the
/// third needs turning: libraries are named as the media server names them and an age
/// limit is the age the server already keeps, while what to do about unrated content is
/// a word here and a choice there.
///
/// **Nothing said is nothing carried.** Leaving the flag out is not choosing to let
/// unrated content through — it is saying nothing about it, which leaves the answer to
/// whatever a restriction carries by default. A `false` written for a word nobody typed
/// would be this surface deciding on the household's behalf.
pub(crate) fn invitation(asked: RawInvite) -> Command {
    let RawInvite {
        name,
        allowance,
        code,
    } = asked;
    Command::Invite(Inviting {
        name,
        confirm: true,
        with_code: code.code,
        allowance: Allowance {
            libraries: allowance.libraries,
            age_limit: allowance.age_limit,
            unrated: allowance.unrated.map(|chosen| match chosen {
                RawUnrated::Block => Unrated::HeldBack,
                RawUnrated::Allow => Unrated::LetThrough,
            }),
        },
    })
}

/// Whose way in is given anew, asked here where another administrator's password is shown.
pub(crate) fn reissued(asked: RawReissue) -> Command {
    Command::Reissue(Reissuing {
        with_code: asked.code.code,
        lost: asked.lost,
        confirm: asked.confirm,
        ..Reissuing::at_the_terminal(asked.name)
    })
}

/// Whom a household reading is narrowed to, from the two flags that can narrow it.
///
/// The command line refuses the two together, so a member never arrives beside the
/// defaults; the defaults are read first only because there is nothing to choose.
fn narrowed(whom: RawWhom) -> Option<Whom> {
    if whom.defaults {
        return Some(Whom::Defaults);
    }
    whom.member.map(Whom::Named)
}

/// Whose shelf, and how much of it.
///
/// Naming nobody is refused, because there is no whole-household form of this to fall
/// back to: a member is named, or the household's defaults are asked for. Naming a
/// number of nought or more than one read answers with is refused rather than rounded:
/// somebody who asked for a thousand and was shown five hundred has been told that is
/// the shelf.
pub(crate) fn held(whom: RawWhom, shelf: RawShelf) -> Result<Command, u8> {
    let RawShelf {
        most,
        title,
        part_way,
    } = shelf;
    let Some(member) = narrowed(whom) else {
        complain!(
            "error: name whose shelf with `--member`, or ask for the household's defaults \
             with `--defaults`"
        );
        return Err(USAGE);
    };
    // Taken from the served read rather than restated, so a terminal and a browser
    // looking at one household cannot come to see two different shelves. A number
    // written down twice is a number that drifts the first time one of them moves.
    if let Some(id) = title {
        return Ok(Command::Viewing(Viewing::Title { member, id }));
    }
    if part_way {
        let most = most.unwrap_or(lemonfiber_core::screening::A_FEW);
        return Ok(Command::Viewing(Viewing::PartWay { member, most }));
    }
    let most = most.unwrap_or(lemonfiber_api::read::table::A_SHELF);
    if most == 0 || most > lemonfiber_api::read::table::MOST_AT_ONCE {
        complain!(
            "error: `--most` takes a number from 1 to {}",
            lemonfiber_api::read::table::MOST_AT_ONCE
        );
        return Err(USAGE);
    }
    Ok(Command::Held(Shelf { member, most }))
}

/// What a word about watching asks: what is playing, a member's channels or guide, a
/// channel opened or kept, or a title in their browser.
pub(crate) fn watching(asked: Watching) -> Result<Command, u8> {
    match asked {
        Watching::Playing { member } => Ok(Command::Playing { member }),
        Watching::Channels { member } => Ok(channels(member)),
        Watching::Guide { member } => Ok(Command::Viewing(Viewing::Guide {
            member: member.unwrap_or_default(),
        })),
        Watching::Tune(asked) => tuning(asked),
        Watching::Play(asked) => playing(asked),
    }
}

/// The live TV channels one member may watch. Naming nobody is refused by the core,
/// which knows who is in the household.
fn channels(member: Option<String>) -> Command {
    Command::Viewing(Viewing::Channels {
        member: member.unwrap_or_default(),
    })
}

/// A channel opened, for one member or their browser, or a live stream kept or closed: a
/// channel with or without a browser's device, or a stream with or without a stop, and
/// never a channel beside a stream.
fn tuning(asked: RawTune) -> Result<Command, u8> {
    let RawTune {
        channel,
        member,
        stream,
        stop,
        device,
    } = asked;
    let live = match (channel, stream, stop, device) {
        (Some(channel), None, false, None) => Live::Open(channel),
        (Some(channel), None, false, Some(device)) => Live::OpenInBrowser { channel, device },
        (None, Some(stream), false, None) => Live::Renew(stream),
        (None, Some(stream), true, None) => Live::Stop(stream),
        _ => {
            complain!(
                "error: name a channel to open, with `--device` for a browser, or `--stream` \
                 to keep one open, with `--stop` to close it"
            );
            return Err(USAGE);
        }
    };
    Ok(Command::Viewing(Viewing::Tune {
        member: member.unwrap_or_default(),
        live,
    }))
}

/// Where one title plays in a member's browser, on a new session for `--device` or the
/// one `--pass` holds, and never both.
fn playing(asked: RawPlay) -> Result<Command, u8> {
    let RawPlay {
        item,
        member,
        device,
        pass,
    } = asked;
    let from = match (device, pass) {
        (Some(device), None) => PlayFrom::Device(device),
        (None, Some(pass)) => PlayFrom::Pass(pass),
        _ => {
            complain!(
                "error: name the browser with `--device`, or hand back the pass it holds with \
                 `--pass`"
            );
            return Err(USAGE);
        }
    };
    Ok(Command::Viewing(Viewing::Play {
        member: member.unwrap_or_default(),
        id: item,
        from,
    }))
}

/// What is being asked about the household: who is here, or what they may ask for.
///
/// One word with five things under it, because they are one subject. Naming nothing is
/// the reading; naming one of the three is a decision about what that reading shows.
///
/// **The narrowing and the decisions do not mix.** `--member` on the word itself narrows
/// the *reading* to one person, and a decision about one person carries its own — so the
/// two together are two requests in one line, and the pair is refused rather than one
/// half being dropped.
pub(crate) fn household(whom: RawWhom, action: Option<HouseholdCommand>) -> Result<Command, u8> {
    let member = narrowed(whom);
    let Some(action) = action else {
        return Ok(Command::Household { member });
    };
    if member.is_some() {
        complain!(
            "error: `--member` and `--defaults` narrow who is listed and cannot be given \
             to a decision (name the person on the decision instead)"
        );
        return Err(USAGE);
    }
    match action {
        HouseholdCommand::Allow {
            member,
            policy,
            requests,
            days,
        } => allowing(member, policy.as_deref(), requests, days),
        HouseholdCommand::Approve { request } => Ok(Command::Deciding(Decision {
            request,
            answer: Answer::LetThrough,
        })),
        HouseholdCommand::Decline { request, reason } => Ok(Command::Deciding(Decision {
            request,
            answer: Answer::TurnedDown { reason },
        })),
        HouseholdCommand::Expiring { after, never } => {
            Ok(Command::Expiring(arranging(after, never)))
        }
        HouseholdCommand::Handoff { name } => Ok(Command::Handoff { name }),
        HouseholdCommand::ComesBack(chosen) => Ok(coming_back(chosen)),
        HouseholdCommand::Grant { name, device } => Ok(Command::Viewing(Viewing::Grant {
            member: name,
            device,
        })),
        HouseholdCommand::Watched {
            name,
            id,
            at,
            ended,
        } => Ok(Command::Viewing(Viewing::Watched {
            member: name,
            id,
            how_far: HowFar {
                position: at,
                ended,
            },
        })),
        HouseholdCommand::SubtitleFlag { name, id, language } => {
            Ok(Command::Viewing(Viewing::FlagSubtitle {
                member: name,
                id,
                language,
            }))
        }
        HouseholdCommand::Kinds { name } => Ok(Command::Wish(Wishing::Kinds { member: name })),
        HouseholdCommand::Search {
            name,
            term,
            after,
            kind,
            unit,
        } => Ok(Command::Wish(Wishing::Find {
            member: name,
            term: term.join(" "),
            after,
            unit: chosen(kind.map(medium_of), unit)?,
        })),
        HouseholdCommand::Ask {
            name,
            id,
            kind,
            unit,
            seasons,
            found,
        } => asking(name, id, kind, unit, seasons, found),
    }
}

/// A member's ask for a title, or for music or books, as the core takes it.
///
/// # Errors
///
/// [`USAGE`] where a unit is given for a series or a film, where seasons are given for
/// music or books, and where the unit is of the other medium.
fn asking(
    member: String,
    id: String,
    kind: Wished,
    within: Option<Within>,
    seasons: Vec<u32>,
    found: Option<String>,
) -> Result<Command, u8> {
    let screened = match kind {
        Wished::Tv => Some(Kind::Tv),
        Wished::Movies => Some(Kind::Movies),
        Wished::Music | Wished::Books => None,
    };
    if let Some(kind) = screened {
        if within.is_some() {
            complain!("error: `--unit` is for music and books, not for a series or a film");
            return Err(USAGE);
        }
        return Ok(Command::Wish(Wishing::Ask {
            member,
            wish: Wish { id, kind, seasons },
            found,
        }));
    }
    if !seasons.is_empty() {
        complain!("error: `--season` is for a series, not for music or books");
        return Err(USAGE);
    }
    let medium = if kind == Wished::Music {
        Medium::Music
    } else {
        Medium::Books
    };
    let unit = chosen(Some(medium), within)?.unwrap_or(Unit::first_of(medium));
    Ok(Command::Wish(Wishing::Collect {
        member,
        unit,
        reference: id,
        found,
    }))
}

/// The medium a search names.
const fn medium_of(kind: Collected) -> Medium {
    match kind {
        Collected::Music => Medium::Music,
        Collected::Books => Medium::Books,
    }
}

/// The unit a medium and a unit given choose, as [`Unit::chosen`] reads them.
///
/// # Errors
///
/// [`USAGE`] where the unit is of the other medium.
fn chosen(medium: Option<Medium>, within: Option<Within>) -> Result<Option<Unit>, u8> {
    let word = within.map(|within| match within {
        Within::Album => "album",
        Within::Artist => "artist",
        Within::Book => "book",
        Within::Author => "author",
        Within::Series => "series",
    });
    Unit::chosen(medium.map(Medium::word), word).map_err(|why| {
        complain!("error: {why}");
        USAGE
    })
}

/// What is being arranged about the requests nobody rules on.
///
/// **Naming nothing is a request in its own right rather than an omission**, and it is the
/// one that runs: an operator who has already said how long is too long is not saying it
/// again to act on it. That is why there is no shape here for a default — a period this
/// invented would close somebody's request on lemonfiber's authority, and the run that
/// names none is asking to act on the household's own.
const fn arranging(after: Option<u32>, never: bool) -> Arranged {
    match (after, never) {
        (Some(days), _) => Arranged::After(days),
        (None, true) => Arranged::Never,
        (None, false) => Arranged::AsAgreed,
    }
}

/// What the household is to be allowed to ask for, from the words it was chosen in.
///
/// The policy is a word here and a value there; the limit is two numbers that only mean
/// something together, which is why the command line refuses either without the other
/// before this is reached. A word this build does not know is refused by name rather
/// than falling to whichever policy is safer — somebody who wrote a word and meant it
/// must not be given a different arrangement because of a spelling.
fn allowing(
    member: Option<String>,
    policy: Option<&str>,
    requests: Option<u32>,
    days: Option<u32>,
) -> Result<Command, u8> {
    let mut chosen = None;
    if let Some(written) = policy {
        let Some(named) = Policy::from_label(written) else {
            complain!(
                "error: no policy named `{written}` (try {})",
                Policy::labels()
            );
            return Err(USAGE);
        };
        chosen = Some(named);
    }
    Ok(Command::Allowing(Chosen {
        member,
        policy: chosen,
        quota: requests
            .zip(days)
            .map(|(requests, days)| Quota { requests, days }),
    }))
}

/// What is chosen for the people the last restore brought back, under what the operator agreed
/// to.
fn coming_back(chosen: ComesBackCommand) -> Command {
    let (choice, name, offer) = match chosen {
        ComesBackCommand::KeepOut { name, offer } => (Choice::KeepOut, Some(name), offer),
        ComesBackCommand::Agree { offer } => (Choice::Agree, None, offer),
    };
    Command::ComesBack(Choosing {
        choice,
        name,
        agreement: crate::agreed(offer),
    })
}
