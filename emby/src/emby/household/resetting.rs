//! A password put on an account in place of its own, and a lock taken off one.
//!
//! Emby sets a password in one step, whatever the account is, so nothing is taken from it
//! first: cut off after that step, it opens with the new password alone or is as shut as it
//! was, and the same reset again finishes it.

use lemonfiber_ports::http::Method;
use lemonfiber_ports::service::{Failure, HoldAside};

use super::policy::{self, Edit};
use super::{whoever, PolicyResource, UserResource};
use crate::emby::{Emby, Family};
use crate::shape::an_account;

/// The device a new password is proved from.
const PROVING_DEVICE: &str = "lemonfiber-reset";

const ELSEWHERE: &str = "the account is signed in by another service, so its password is not \
     kept at Emby";

const OUR_OWN: &str = "that is the account lemonfiber itself signs in to Emby with";

const NOT_OWED: &str = "the account administers Emby, and nothing was changed";

const NOT_PROVEN: &str = "Emby refused the new password at a sign-in, as it also does outside \
     the hours an account may be used, so the account is switched off";

const STILL_ON: &str = "Emby refused the new password at a sign-in, and the account was not \
     switched off again";

/// The account `id`, as Emby holds it.
async fn held(emby: &Emby, id: &str) -> Result<UserResource, Failure> {
    if !an_account(id) {
        return Err(emby.misshapen("an account"));
    }
    let response = emby
        .as_admin(Method::Get, &format!("/Users/{id}"), None)
        .await?;
    emby.endpoint()
        .decode(&response, "the account could not be read")
}

/// Give the account `id` `password`, and the administrator's right where it is `owed`.
pub(super) async fn reset(
    emby: &Emby,
    id: &str,
    password: &str,
    owed: bool,
) -> Result<(), Failure> {
    if password.is_empty() {
        return Err(emby.endpoint().refused(super::NO_PASSWORD));
    }
    let account = held(emby, id).await?;
    let policy = account.policy.as_ref();
    if policy.is_some_and(PolicyResource::signed_in_elsewhere) {
        return Err(Family::unsupported(ELSEWHERE));
    }
    if account.name.to_lowercase() == emby.credential()?.username.to_lowercase() {
        return Err(emby.endpoint().refused(OUR_OWN));
    }
    let administers = policy.is_some_and(|policy| policy.administrator);
    if administers && !owed {
        return Err(emby.endpoint().refused(NOT_OWED));
    }
    emby.untried(id)?;
    worded(emby, id, password).await?;
    policy::rewritten(emby, id, &Edit::Open).await?;
    proved(emby, &account, password).await?;
    if owed && !administers {
        policy::rewritten(emby, id, &Edit::Promote).await?;
    }
    Ok(())
}

/// Set the password of the account `id`, which ends every session it has.
pub(super) async fn worded(emby: &Emby, id: &str, password: &str) -> Result<(), Failure> {
    let body = serde_json::json!({ "NewPw": password }).to_string();
    let response = emby
        .as_admin(Method::Post, &format!("/Users/{id}/Password"), Some(body))
        .await?;
    emby.endpoint().expect_success(&response)
}

/// Prove that `password` opens `account`, by a sign-in that is ended again, and switch the
/// account off where it does not, save an administrator, who would lose that right by it.
async fn proved(emby: &Emby, account: &UserResource, password: &str) -> Result<(), Failure> {
    let signed = whoever(emby, &account.name, password, PROVING_DEVICE).await?;
    let Some(signed) = signed.filter(|signed| signed.id == account.id) else {
        let administers = account
            .policy
            .as_ref()
            .is_some_and(|policy| policy.administrator);
        let off = !administers
            && policy::rewritten(emby, &account.id, &Edit::Suspend)
                .await
                .is_ok();
        let said = if off { NOT_PROVEN } else { STILL_ON };
        return Err(emby.endpoint().refused(said));
    };
    let leaving = Family::carried(
        &emby.request(Method::Post, "/Sessions/Logout", None),
        &signed.token,
    );
    let response = emby.endpoint().send(&leaving).await?;
    emby.endpoint().expect_success(&response)?;
    let forgetting = format!("/Devices?Id={PROVING_DEVICE}");
    let _ = emby.as_admin(Method::Delete, &forgetting, None).await;
    Ok(())
}

#[derive(serde::Deserialize)]
struct ProviderResource {
    #[serde(rename = "Id", default)]
    id: String,
}

/// Take a lock off the account `id`, where one is on it, once what was set `aside` is seen
/// to be a provider Emby names.
pub(super) async fn unhold(emby: &Emby, id: &str, aside: &HoldAside) -> Result<(), Failure> {
    let account = held(emby, id).await?;
    let response = emby.as_admin(Method::Get, "/Auth/Providers", None).await?;
    let named: Vec<ProviderResource> = emby
        .endpoint()
        .decode(&response, "what signs accounts in could not be read")?;
    if !named.iter().any(|one| one.id == aside.provider) {
        return Err(emby.endpoint().refused(&format!(
            "{} is nothing Emby names that signs accounts in by a password",
            aside.provider
        )));
    }
    if !account.policy.is_some_and(|policy| policy.locked()) {
        return Ok(());
    }
    emby.untried(id)?;
    policy::rewritten(emby, id, &Edit::Unlock).await
}
