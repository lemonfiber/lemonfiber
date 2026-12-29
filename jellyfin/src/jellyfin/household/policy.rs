use super::super::Jellyfin;
use super::AccountResource;
use lemonfiber_ports::http::{Method, Response};
use lemonfiber_ports::service::{Allowed, Failure, HoldAside, Unrated};

const EVERY_LIBRARY: &str = "EnableAllFolders";

const CHOSEN_LIBRARIES: &str = "EnabledFolders";

const AGE_LIMIT: &str = "MaxParentalRating";

const UNRATED_KINDS: [&str; 9] = [
    "Movie",
    "Trailer",
    "Series",
    "Music",
    "Book",
    "LiveTvChannel",
    "LiveTvProgram",
    "ChannelContent",
    "Other",
];

const UNRATED: &str = "BlockUnratedItems";

pub(super) enum Edit<'a> {
    /// What the operator chose it may watch.
    Allow(&'a Allowed),
    /// Switched on, its wrong passwords forgotten, bounded from here on, and narrowed to
    /// what was chosen.
    Claimable(&'a Allowed),
    /// Switched off, and kept, its wrong passwords forgotten: no administrator any more
    /// first, where it was one.
    Suspend,
    /// An administrator no more, and otherwise as it was.
    Demote,
    /// Signed in by the server's own passwords, and switched off in the same write.
    Shut,
    /// Switched on, its wrong passwords forgotten.
    Open,
    /// An administrator, and otherwise as it was.
    Promote,
    /// What a hold set aside put back, its wrong passwords forgotten.
    Unhold(&'a HoldAside),
}

pub(super) async fn rewritten(
    jellyfin: &Jellyfin,
    id: &str,
    edit: &Edit<'_>,
) -> Result<(), Failure> {
    if !crate::shape::an_id(id) {
        return Err(jellyfin.misshapen("an account"));
    }
    let response = jellyfin
        .as_admin(Method::Get, &format!("/Users/{id}"), None)
        .await?;
    let held: AccountResource = jellyfin
        .endpoint()
        .decode(&response, "what the account is allowed could not be read")?;

    let mut policy = held.policy;
    let administered = matches!(edit, Edit::Suspend)
        && policy.get(ADMINISTRATOR) == Some(&serde_json::Value::Bool(true));
    if administered {
        policy.insert(ADMINISTRATOR.to_owned(), false.into());
        let response = written(jellyfin, id, &policy).await?;
        if response.status == KEPT {
            return Err(jellyfin.endpoint().refused(STILL_ADMINISTERS));
        }
        jellyfin.endpoint().expect_success(&response)?;
    }
    edited(&mut policy, edit);

    let done = written(jellyfin, id, &policy)
        .await
        .and_then(|response| jellyfin.endpoint().expect_success(&response));
    done.map_err(|why| {
        if administered {
            let detail = format!("{STILL_ON}: {why}");
            jellyfin.endpoint().refused(&detail)
        } else {
            why
        }
    })
}

async fn written(
    jellyfin: &Jellyfin,
    id: &str,
    policy: &serde_json::Map<String, serde_json::Value>,
) -> Result<Response, Failure> {
    let body = serde_json::Value::Object(policy.clone()).to_string();
    let path = format!("/Users/{id}/Policy");
    jellyfin.as_admin(Method::Post, &path, Some(body)).await
}

fn edited(policy: &mut serde_json::Map<String, serde_json::Value>, edit: &Edit<'_>) {
    match edit {
        Edit::Allow(allowed) => narrowed(policy, allowed),
        Edit::Claimable(allowed) => {
            narrowed(policy, allowed);
            policy.insert(DISABLED.to_owned(), false.into());
            policy.insert(WRONG_SO_FAR.to_owned(), 0.into());
            policy.insert(WRONG_BEFORE_LOCKOUT.to_owned(), WRONG_ALLOWED.into());
        }
        Edit::Suspend => {
            policy.insert(DISABLED.to_owned(), true.into());
            policy.insert(WRONG_SO_FAR.to_owned(), 0.into());
        }
        Edit::Demote => {
            policy.insert(ADMINISTRATOR.to_owned(), false.into());
        }
        Edit::Shut => {
            policy.insert(PROVIDER.to_owned(), super::OWN_PROVIDER.into());
            policy.insert(DISABLED.to_owned(), true.into());
        }
        Edit::Open => {
            policy.insert(DISABLED.to_owned(), false.into());
            policy.insert(WRONG_SO_FAR.to_owned(), 0.into());
        }
        Edit::Promote => {
            policy.insert(ADMINISTRATOR.to_owned(), true.into());
        }
        Edit::Unhold(aside) => {
            policy.insert(PROVIDER.to_owned(), aside.provider.clone().into());
            policy.insert(WRONG_BEFORE_LOCKOUT.to_owned(), aside.allowed.into());
            policy.insert(WRONG_SO_FAR.to_owned(), 0.into());
        }
    }
}

fn narrowed(policy: &mut serde_json::Map<String, serde_json::Value>, allowed: &Allowed) {
    if let Some(libraries) = &allowed.libraries {
        policy.insert(EVERY_LIBRARY.to_owned(), false.into());
        policy.insert(CHOSEN_LIBRARIES.to_owned(), libraries.clone().into());
    }
    if let Some(limit) = allowed.age_limit {
        policy.insert(AGE_LIMIT.to_owned(), limit.into());
    }
    if let Some(unrated) = allowed.unrated {
        let kinds = match unrated {
            Unrated::HeldBack => UNRATED_KINDS.to_vec(),
            Unrated::LetThrough => Vec::new(),
        };
        policy.insert(UNRATED.to_owned(), kinds.into());
    }
}

const ADMINISTRATOR: &str = "IsAdministrator";

/// What Jellyfin answers where the role is asked of the only account that has it.
const KEPT: u16 = 403;

const STILL_ADMINISTERS: &str = "the account administers Jellyfin and is still switched on: \
     Jellyfin did not let the role be taken from it, as it does not from the only account \
     that has it";

const STILL_ON: &str = "the account administers Jellyfin no more and is still switched on, so \
     ask again";

const DISABLED: &str = "IsDisabled";

const PROVIDER: &str = "AuthenticationProviderId";

const WRONG_SO_FAR: &str = "InvalidLoginAttemptCount";

const WRONG_BEFORE_LOCKOUT: &str = "LoginAttemptsBeforeLockout";

const WRONG_ALLOWED: i64 = 5;
