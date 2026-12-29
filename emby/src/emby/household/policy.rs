use super::super::{rating, Emby, Family, Opened};
use lemonfiber_ports::http::{Method, Response};
use lemonfiber_ports::service::{Allowed, Failure, Unrated};

const EVERY_LIBRARY: &str = "EnableAllFolders";

const CHOSEN_LIBRARIES: &str = "EnabledFolders";

const AGE_LIMIT: &str = "MaxParentalRating";

const UNRATED_KINDS: [&str; 10] = [
    "Movie",
    "Trailer",
    "Series",
    "Music",
    "Game",
    "Book",
    "LiveTvChannel",
    "LiveTvProgram",
    "ChannelContent",
    "Other",
];

const UNRATED: &str = "BlockUnratedItems";

const ADMINISTRATOR: &str = "IsAdministrator";

/// What Emby answers where the role is asked of the only account that has it.
const KEPT: u16 = 400;

const STILL_ADMINISTERS: &str = "the account administers Emby and is still switched on: Emby \
     did not let the role be taken from it, as it does not from the only account that has it";

const STILL_ON: &str = "the account administers Emby no more and is still switched on, so ask \
     again";

const DISABLED: &str = "IsDisabled";

const HIDDEN: &str = "IsHidden";

const WRONG_SO_FAR: &str = "InvalidLoginAttemptCount";

const LOCKED_OUT_AT: &str = "LockedOutDate";

const POLICY: &str = "Policy";

pub(in super::super) enum Edit<'a> {
    Allow(&'a Allowed),
    Claimable(&'a Allowed),
    /// Switched off, and kept, its wrong passwords forgotten: no administrator any more
    /// first, where it was one.
    Suspend,
    /// An administrator no more, and otherwise as it was.
    Demote,
    Hide,
    /// Switched on, its wrong passwords and its lock forgotten.
    Open,
    /// An administrator, and otherwise as it was.
    Promote,
    /// Its lock and its wrong passwords forgotten, and otherwise as it was.
    Unlock,
}

pub(in super::super) async fn rewritten(
    emby: &Emby,
    id: &str,
    edit: &Edit<'_>,
) -> Result<(), Failure> {
    if !crate::shape::an_account(id) {
        return Err(emby.misshapen("an account"));
    }
    let response = emby
        .as_admin(Method::Get, &format!("/Users/{id}"), None)
        .await?;
    let administered = matches!(edit, Edit::Suspend) && administers(&response);
    if administered {
        let demoted = edited(emby, &response, &Edit::Demote)?;
        let response = written(emby, id, demoted).await?;
        if response.status == KEPT {
            return Err(emby.endpoint().refused(STILL_ADMINISTERS));
        }
        emby.endpoint().expect_success(&response)?;
    }
    let policy = edited(emby, &response, edit)?;
    let done = written(emby, id, policy)
        .await
        .and_then(|response| emby.endpoint().expect_success(&response));
    done.map_err(|why| {
        if administered {
            emby.endpoint().refused(&format!("{STILL_ON}: {why}"))
        } else {
            why
        }
    })
}

async fn written(emby: &Emby, id: &str, policy: String) -> Result<Response, Failure> {
    let path = format!("/Users/{id}/Policy");
    emby.as_admin(Method::Post, &path, Some(policy)).await
}

/// Whether the account read as `response` administers Emby.
fn administers(response: &Response) -> bool {
    let held = serde_json::from_str::<serde_json::Value>(&response.body).unwrap_or_default();
    held.pointer("/Policy/IsAdministrator") == Some(&serde_json::Value::Bool(true))
}

pub(in super::super) async fn rewritten_as(
    emby: &Emby,
    session: &Opened,
    edit: &Edit<'_>,
) -> Result<(), Failure> {
    let path = format!("/Users/{}", session.user);
    let response = emby
        .endpoint()
        .send(&Family::carried(
            &emby.request(Method::Get, &path, None),
            &session.token,
        ))
        .await?;
    let policy = edited(emby, &response, edit)?;
    let writing = Family::carried(
        &emby.request(Method::Post, &format!("{path}/Policy"), Some(policy)),
        &session.token,
    );
    let response = emby.endpoint().send(&writing).await?;
    emby.endpoint().expect_success(&response)
}

fn edited(emby: &Emby, response: &Response, edit: &Edit<'_>) -> Result<String, Failure> {
    let held: serde_json::Value = emby
        .endpoint()
        .decode(response, "what the account is allowed could not be read")?;
    let Some(mut policy) = held
        .get(POLICY)
        .and_then(serde_json::Value::as_object)
        .cloned()
    else {
        return Err(emby.endpoint().refused("the account carries no policy"));
    };
    match edit {
        Edit::Allow(allowed) => narrowed(&mut policy, allowed),
        Edit::Claimable(allowed) => {
            narrowed(&mut policy, allowed);
            unlocked(&mut policy);
            policy.insert(DISABLED.to_owned(), false.into());
        }
        Edit::Suspend => {
            policy.insert(ADMINISTRATOR.to_owned(), false.into());
            policy.insert(DISABLED.to_owned(), true.into());
            policy.insert(WRONG_SO_FAR.to_owned(), 0.into());
        }
        Edit::Demote => {
            policy.insert(ADMINISTRATOR.to_owned(), false.into());
        }
        Edit::Hide => {
            policy.insert(HIDDEN.to_owned(), true.into());
        }
        Edit::Open => {
            unlocked(&mut policy);
            policy.insert(DISABLED.to_owned(), false.into());
        }
        Edit::Promote => {
            policy.insert(ADMINISTRATOR.to_owned(), true.into());
        }
        Edit::Unlock => unlocked(&mut policy),
    }
    Ok(serde_json::Value::Object(policy).to_string())
}

fn unlocked(policy: &mut serde_json::Map<String, serde_json::Value>) {
    policy.insert(WRONG_SO_FAR.to_owned(), 0.into());
    policy.insert(LOCKED_OUT_AT.to_owned(), 0.into());
}

fn narrowed(policy: &mut serde_json::Map<String, serde_json::Value>, allowed: &Allowed) {
    if let Some(libraries) = &allowed.libraries {
        policy.insert(EVERY_LIBRARY.to_owned(), false.into());
        policy.insert(CHOSEN_LIBRARIES.to_owned(), libraries.clone().into());
    }
    if let Some(limit) = allowed.age_limit {
        policy.insert(AGE_LIMIT.to_owned(), rating::level(limit).into());
    }
    if let Some(unrated) = allowed.unrated {
        let kinds = match unrated {
            Unrated::HeldBack => UNRATED_KINDS.to_vec(),
            Unrated::LetThrough => Vec::new(),
        };
        policy.insert(UNRATED.to_owned(), kinds.into());
    }
}
