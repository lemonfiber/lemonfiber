//! A password put on an account in place of its own, and what a hold set aside put back.
//!
//! The provider that refuses every password answers a change of one and makes none, so an
//! account under it is moved to the server's own passwords first, switched off in the same
//! write. It stays off until its new password stands, so an account cut off at any step is
//! off or opens with that password alone, and the same reset again finishes it.

use lemonfiber_ports::http::Method;
use lemonfiber_ports::service::{Failure, HoldAside};

use super::opening::CLOSED_PROVIDER;
use super::policy::{self, Edit};
use super::{whoever, PolicyResource, UserResource};
use crate::jellyfin::{Family, Jellyfin};
use crate::shape::an_id;

/// The device a new password is proved from.
const PROVING_DEVICE: &str = "lemonfiber-reset";

const ELSEWHERE: &str = "the account is signed in by another service, so its password is not \
     kept at Jellyfin";

const OUR_OWN: &str = "that is the account lemonfiber itself signs in to Jellyfin with";

const NOT_OWED: &str = "the account administers Jellyfin, and nothing was changed";

const KEEPS_THE_RIGHT: &str = "Jellyfin did not let the administrator's right be taken from the \
     account, which it switches off only without that right, so nothing was changed";

const NOT_PROVEN: &str = "Jellyfin refused the new password at a sign-in, as it also does \
     outside the hours an account may be used, so the account is switched off";

const STILL_ON: &str = "Jellyfin refused the new password at a sign-in, and the account could \
     not be switched off again";

/// The account `id`, as Jellyfin holds it.
async fn held(jellyfin: &Jellyfin, id: &str) -> Result<UserResource, Failure> {
    if !an_id(id) {
        return Err(jellyfin.misshapen("an account"));
    }
    let response = jellyfin
        .as_admin(Method::Get, &format!("/Users/{id}"), None)
        .await?;
    jellyfin
        .endpoint()
        .decode(&response, "the account could not be read")
}

/// Give the account `id` `password`, and the administrator's right where it is `owed`.
pub(super) async fn reset(
    jellyfin: &Jellyfin,
    id: &str,
    password: &str,
    owed: bool,
) -> Result<(), Failure> {
    if password.is_empty() {
        return Err(jellyfin.endpoint().refused(super::NO_PASSWORD));
    }
    let account = held(jellyfin, id).await?;
    let policy = account.policy.as_ref();
    if policy.is_some_and(PolicyResource::signed_in_elsewhere) {
        return Err(Family::unsupported(ELSEWHERE));
    }
    if account.name.to_lowercase() == jellyfin.credential()?.username.to_lowercase() {
        return Err(jellyfin.endpoint().refused(OUR_OWN));
    }
    if policy.is_some_and(|policy| policy.administrator) {
        if !owed {
            return Err(jellyfin.endpoint().refused(NOT_OWED));
        }
        demoted(jellyfin, id).await?;
    }
    jellyfin.untried(id)?;
    policy::rewritten(jellyfin, id, &Edit::Shut).await?;
    worded(jellyfin, id, password).await?;
    policy::rewritten(jellyfin, id, &Edit::Open).await?;
    proved(jellyfin, &account, password).await?;
    if owed {
        policy::rewritten(jellyfin, id, &Edit::Promote).await?;
    }
    Ok(())
}

/// Take the administrator's right from the account `id`.
async fn demoted(jellyfin: &Jellyfin, id: &str) -> Result<(), Failure> {
    match policy::rewritten(jellyfin, id, &Edit::Demote).await {
        Err(unasked @ Failure::Unavailable { .. }) => Err(unasked),
        Err(_) => Err(jellyfin.endpoint().refused(KEEPS_THE_RIGHT)),
        Ok(()) => Ok(()),
    }
}

/// Set the password of the account `id`, which ends every session it has.
async fn worded(jellyfin: &Jellyfin, id: &str, password: &str) -> Result<(), Failure> {
    let body = serde_json::json!({ "NewPw": password }).to_string();
    let response = jellyfin
        .as_admin(Method::Post, &format!("/Users/{id}/Password"), Some(body))
        .await?;
    jellyfin.endpoint().expect_success(&response)
}

/// Prove that `password` opens `account`, by a sign-in that is ended again, and switch the
/// account off where it does not.
async fn proved(
    jellyfin: &Jellyfin,
    account: &UserResource,
    password: &str,
) -> Result<(), Failure> {
    let signed = whoever(jellyfin, &account.name, password, PROVING_DEVICE).await?;
    let Some(signed) = signed.filter(|signed| signed.id == account.id) else {
        let off = policy::rewritten(jellyfin, &account.id, &Edit::Suspend).await;
        let said = if off.is_ok() { NOT_PROVEN } else { STILL_ON };
        return Err(jellyfin.endpoint().refused(said));
    };
    let leaving = Family::carried(
        &jellyfin.request(Method::Post, "/Sessions/Logout", None),
        &signed.token,
    );
    let response = jellyfin.endpoint().send(&leaving).await?;
    jellyfin.endpoint().expect_success(&response)
}

#[derive(serde::Deserialize)]
struct ProviderResource {
    #[serde(rename = "Id", default)]
    id: String,
}

/// Put back what a hold set `aside` of the account `id`, where no password opens it.
pub(super) async fn unhold(
    jellyfin: &Jellyfin,
    id: &str,
    aside: &HoldAside,
) -> Result<(), Failure> {
    let account = held(jellyfin, id).await?;
    let response = jellyfin
        .as_admin(Method::Get, "/Auth/Providers", None)
        .await?;
    let named: Vec<ProviderResource> = jellyfin
        .endpoint()
        .decode(&response, "what signs accounts in could not be read")?;
    let takes_passwords = !aside.provider.eq_ignore_ascii_case(CLOSED_PROVIDER)
        && named.iter().any(|one| one.id == aside.provider);
    if !takes_passwords {
        return Err(jellyfin.endpoint().refused(&format!(
            "{} is nothing Jellyfin names that signs accounts in by a password",
            aside.provider
        )));
    }
    if !account.policy.is_some_and(|policy| policy.closed()) {
        return Ok(());
    }
    jellyfin.untried(id)?;
    policy::rewritten(jellyfin, id, &Edit::Unhold(aside)).await
}
