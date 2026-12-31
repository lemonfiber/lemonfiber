//! What the media server is playing now, read for everybody or for one member.
//!
//! **One member's is theirs alone.** A member asking reaches this command with their
//! own id in it, put there by whoever admitted them. The server is asked for that
//! account's sessions alone, and any it answers for another account are left out, so an
//! adapter that answers with the whole house never shows a member anybody else's. An
//! operator may name a member to see what that person is watching, or name nobody to see
//! the whole house.

use super::targets::media;
use super::{Ctx, Outcome};
use crate::app::targets::connected::shut;
use crate::error::codes::play::{
    NOBODY_WATCHES_NOW, NOTHING_TO_PLAY_FROM, NOT_IN_THE_HOUSEHOLD, SERVER_SILENT,
};
use crate::error::household::Obstacle;
use crate::error::{Diagnose, Problem};
use crate::model::{Playback, PlayingReport};
use crate::ports::service::{Failure, Member, Playback as Session};

/// Read what is playing now, for one member where `member` names them, or for
/// everybody.
///
/// A member is matched against the id the server files them under first and against
/// their name second, as the shelf matches them: a member's own session carries the id
/// and an operator types a name, and one resolution serves both.
pub(crate) async fn playing(
    ctx: &Ctx,
    member: Option<&str>,
) -> Result<PlayingReport, Box<Problem>> {
    let manifest = ctx
        .stack
        .checked_manifest(ctx.today())
        .map_err(|err| Box::new(err.problem()))?;

    if shut(ctx) {
        return Ok(unread(member, NOBODY_WATCHES_NOW, super::held::CHANGING));
    }
    let Some(server) = media(ctx, &manifest).await else {
        return Ok(unread(
            member,
            NOTHING_TO_PLAY_FROM,
            "there is no media server to ask what is playing, or it cannot be asked over \
             its contracts",
        ));
    };

    let Some(member) = member else {
        return Ok(answered(server.serve.playing(None).await, String::new()));
    };

    let Ok(accounts) = server.identity.household().await else {
        return Ok(unread(
            Some(member),
            SERVER_SILENT,
            "the media server would not say who holds an account, so whose sessions these \
             are could not be established",
        ));
    };

    let Some(account) = account(&accounts, member) else {
        return Ok(unread(
            Some(member),
            NOT_IN_THE_HOUSEHOLD,
            "nobody in this household is known by that, so there is nobody to say is \
             watching — which is not the same as somebody watching nothing",
        ));
    };

    let theirs = server
        .serve
        .playing(Some(&account.id))
        .await
        .map(|sessions| {
            sessions
                .into_iter()
                .filter(|session| session.member_id == account.id)
                .collect()
        });
    Ok(answered(theirs, account.name.clone()))
}

/// The reading, as the outcome the command answers with.
pub(crate) async fn asked(ctx: &Ctx, member: Option<&str>) -> Result<Outcome, Box<Problem>> {
    playing(ctx, member).await.map(Outcome::Playing)
}

/// What the server answered, said as a report about whoever it was asked for.
fn answered(answered: Result<Vec<Session>, Failure>, member: String) -> PlayingReport {
    let Ok(sessions) = answered else {
        return PlayingReport {
            member,
            findings: vec![Obstacle::new(
                SERVER_SILENT,
                "the media server would not say what it is playing, so this is reported as \
                 unread rather than as nobody watching",
            )],
            ..PlayingReport::default()
        };
    };
    PlayingReport {
        member,
        sessions: sessions.into_iter().map(Playback::from).collect(),
        available: true,
        findings: Vec::new(),
    }
}

/// The account a name or an id means, or nobody.
fn account<'a>(accounts: &'a [Member], named: &str) -> Option<&'a Member> {
    accounts.iter().find(|held| held.id == named).or_else(|| {
        accounts
            .iter()
            .find(|held| held.name.eq_ignore_ascii_case(named))
    })
}

/// A reading that could not be made, said as that rather than as nobody watching.
fn unread(member: Option<&str>, code: crate::error::Code, why: &str) -> PlayingReport {
    PlayingReport {
        member: member.unwrap_or_default().to_owned(),
        findings: vec![Obstacle::new(code, why)],
        ..PlayingReport::default()
    }
}

#[cfg(test)]
mod tests;
