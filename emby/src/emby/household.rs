mod opening;
pub(super) mod policy;
mod resetting;
mod shelf;

use std::collections::BTreeMap;

use async_trait::async_trait;

use super::{configured, rating, Emby, Family, Speaking, SIGNING_IN_HEADER, SIGN_IN};
use adapter_kit_jellyfin::client::Dialect;
use adapter_kit_jellyfin::inviting::Making;
use adapter_kit_jellyfin::log::{self, Since};
use adapter_kit_jellyfin::playing::{self, SESSIONS};
use adapter_kit_jellyfin::recounting::Activity;
use lemonfiber_ports::http::Method;
use lemonfiber_ports::service::{
    Access, Allowed, Certificate, Failure, HoldAside, Household, Invited, Item, Member,
    NamedLibrary, Opening, PasswordChanged, PasswordsChanged, Playback, Session, SignInCode,
    Signed, Unrated,
};
use lemonfiber_ports::Instant;

use crate::shape::{a_device, a_key, an_account};

/// Why no member signs in by a code another service issues: Emby holds its accounts
/// itself.
const OWN_ACCOUNTS: &str =
    "Emby holds its accounts itself, so no outside service issues a code to sign in by";

const METADATA_COUNTRY: &str = "MetadataCountryCode";

const RATINGS: &str = "/Localization/ParentalRatings";

const ACCOUNT_MADE: &str = "user.created";

const PASSWORD_MOVED: &str = "user.passwordchanged";

const REFUSED: [u16; 2] = [401, 403];

/// What Emby answers for an account that is locked or switched off, whatever the password.
const SHUT: u16 = 403;

const GONE: u16 = 404;

/// Why no account is given a password that is none.
const NO_PASSWORD: &str = "no password was given for the account";

const UNSTOOD: &str = "whether the account still stands could not be read";

/// The id of the provider Emby itself signs its accounts in by.
const OWN_PROVIDER: &str = "Emby.Server.Implementations.Library.DefaultAuthenticationProvider";

#[derive(serde::Deserialize)]
struct UserResource {
    #[serde(rename = "Id", default)]
    id: String,
    #[serde(rename = "Name", default)]
    name: String,
    #[serde(rename = "HasPassword", default)]
    has_password: bool,
    #[serde(rename = "Policy", default)]
    policy: Option<PolicyResource>,
    #[serde(
        rename = "LastActivityDate",
        default,
        deserialize_with = "crate::emby::moment"
    )]
    last_activity: Option<Instant>,
    #[serde(
        rename = "LastLoginDate",
        default,
        deserialize_with = "crate::emby::moment"
    )]
    last_login: Option<Instant>,
    #[serde(
        rename = "DateCreated",
        default,
        deserialize_with = "crate::emby::moment"
    )]
    created: Option<Instant>,
}

#[derive(serde::Deserialize, Default)]
struct PolicyResource {
    #[serde(rename = "EnableAllFolders", default)]
    every_library: bool,
    #[serde(rename = "EnabledFolders", default)]
    libraries: Vec<String>,
    #[serde(rename = "MaxParentalRating", default)]
    level: Option<u32>,
    #[serde(rename = "BlockUnratedItems", default)]
    unrated_blocked: Vec<String>,
    #[serde(rename = "IsAdministrator", default)]
    administrator: bool,
    #[serde(rename = "IsDisabled", default)]
    disabled: bool,
    #[serde(rename = "AuthenticationProviderId", default)]
    provider: Option<String>,
    #[serde(rename = "LockedOutDate", default)]
    locked_out: Option<i64>,
}

impl PolicyResource {
    /// Whether Emby holds a moment the account was locked at, after wrong passwords.
    fn locked(&self) -> bool {
        self.locked_out.is_some_and(|at| at != 0)
    }

    /// Whether another provider than the server's own signs the account in.
    fn signed_in_elsewhere(&self) -> bool {
        self.provider
            .as_deref()
            .is_some_and(|named| !named.is_empty() && !named.eq_ignore_ascii_case(OWN_PROVIDER))
    }
}

impl UserResource {
    /// Whether the account is somebody's: it has a password, or another provider than the
    /// server's own signs it in, whose password the server does not hold.
    fn claimed(&self) -> bool {
        self.has_password
            || self
                .policy
                .as_ref()
                .is_some_and(PolicyResource::signed_in_elsewhere)
    }

    fn member(self) -> Member {
        let claimed = self.claimed();
        let policy = self.policy.unwrap_or_default();
        Member {
            id: self.id,
            name: self.name,
            claimed,
            access: Access {
                every_library: policy.every_library,
                libraries: policy.libraries,
                age_limit: policy.level.and_then(rating::age),
                unrated: if policy.unrated_blocked.is_empty() {
                    Unrated::LetThrough
                } else {
                    Unrated::HeldBack
                },
                administrator: policy.administrator,
                disabled: policy.disabled,
            },
            last_seen: self.last_activity.max(self.last_login),
            last_signed_in: self.last_login,
        }
    }

    fn stands(&self) -> bool {
        self.claimed() && self.policy.as_ref().is_none_or(|policy| !policy.disabled)
    }
}

#[derive(serde::Deserialize)]
struct SessionResource {
    #[serde(rename = "UserId", default)]
    user: String,
    #[serde(rename = "DeviceId", default)]
    device_id: String,
    #[serde(rename = "DeviceName", default)]
    device: String,
    #[serde(rename = "Client", default)]
    client: String,
    #[serde(
        rename = "LastActivityDate",
        default,
        deserialize_with = "crate::emby::moment"
    )]
    last_activity: Option<Instant>,
}

#[derive(serde::Deserialize)]
struct RatingResource {
    #[serde(rename = "Name", default)]
    name: String,
    #[serde(rename = "Value", default)]
    level: Option<u32>,
}

#[derive(serde::Deserialize)]
struct FolderResource {
    #[serde(rename = "Guid", default)]
    guid: String,
    #[serde(rename = "Name", default)]
    name: String,
}

#[derive(serde::Deserialize)]
struct FoldersResource {
    #[serde(rename = "Items", default)]
    items: Vec<FolderResource>,
}

#[derive(serde::Deserialize)]
struct SignedIn {
    #[serde(rename = "User", default)]
    user: SignedInUser,
    #[serde(rename = "AccessToken", default)]
    token: String,
}

#[derive(serde::Deserialize, Default)]
struct SignedInUser {
    #[serde(rename = "Id", default)]
    id: String,
}

#[async_trait]
impl Household for Emby {
    async fn household(&self) -> Result<Vec<Member>, Failure> {
        let response = self.as_admin(Method::Get, "/Users", None).await?;
        let held: Vec<UserResource> = self
            .endpoint()
            .decode(&response, "the household's accounts could not be read")?;
        Ok(held.into_iter().map(UserResource::member).collect())
    }

    async fn whoever(
        &self,
        name: &str,
        password: &str,
        device: &str,
    ) -> Result<Option<Signed>, Failure> {
        whoever(self, name, password, device).await
    }

    async fn standing(&self, signed: &Signed) -> Result<bool, Failure> {
        standing(self, signed).await
    }

    async fn sign_in_by_code(&self, _device: &str) -> Result<SignInCode, Failure> {
        Err(Family::unsupported(OWN_ACCOUNTS))
    }

    async fn signed_by_code(&self, _id: &str) -> Result<Option<Signed>, Failure> {
        Err(Family::unsupported(OWN_ACCOUNTS))
    }

    async fn invite(&self, name: &str, password: Option<&str>) -> Result<Member, Failure> {
        let Some(password) = password else {
            let made = made(self, name).await?;
            policy::rewritten(self, &made.id, &policy::Edit::Hide).await?;
            return Ok(made);
        };
        if password.is_empty() {
            return Err(self.endpoint().refused(NO_PASSWORD));
        }
        let Some(inviting) = &self.inviting else {
            return Err(self
                .endpoint()
                .refused("this adapter has nowhere to note an account being made"));
        };
        inviting.invited(self, name, password).await
    }

    async fn reset(&self, id: &str, password: &str, owed: bool) -> Result<(), Failure> {
        resetting::reset(self, id, password, owed).await
    }

    async fn unhold(&self, id: &str, aside: &HoldAside) -> Result<(), Failure> {
        resetting::unhold(self, id, aside).await
    }

    async fn claim(&self, name: &str, password: &str, device: &str) -> Result<bool, Failure> {
        claim(self, name, password, device).await
    }

    async fn unclaim(&self, id: &str) -> Result<(), Failure> {
        if !an_account(id) {
            return Err(self.misshapen("an account"));
        }
        let body = serde_json::json!({ "ResetPassword": true }).to_string();
        let response = self
            .as_admin(Method::Post, &format!("/Users/{id}/Password"), Some(body))
            .await?;
        self.endpoint().expect_success(&response)
    }

    async fn withdraw(&self, id: &str) -> Result<(), Failure> {
        if !an_account(id) {
            return Err(self.misshapen("an account"));
        }
        let response = self
            .as_admin(Method::Delete, &format!("/Users/{id}"), None)
            .await?;
        self.endpoint().expect_success(&response)
    }

    async fn when_invited(&self, since: Instant) -> Result<Vec<Invited>, Failure> {
        when_invited(self, since).await
    }

    async fn passwords_changed(&self, since: Instant) -> Result<PasswordsChanged, Failure> {
        let Since {
            reaches_back,
            entries,
        } = log::since(&self.server, since).await?;
        let changed = about(self, entries, &[PASSWORD_MOVED]).await?;
        Ok(PasswordsChanged {
            reaches_back,
            changed: changed
                .into_iter()
                .map(|(member, at)| PasswordChanged { member, at })
                .collect(),
        })
    }

    async fn ratings(&self) -> Result<Vec<Certificate>, Failure> {
        let response = self.as_admin(Method::Get, RATINGS, None).await?;
        let held: Vec<RatingResource> = self
            .endpoint()
            .decode(&response, "the server's own ratings could not be read")?;
        Ok(held
            .into_iter()
            .filter_map(|rating| {
                rating.level.and_then(rating::age).map(|age| Certificate {
                    name: rating.name,
                    age,
                })
            })
            .collect())
    }

    async fn country(&self) -> Result<Option<String>, Failure> {
        let configuration =
            configured::document(self, configured::CONFIGURATION, "the country").await?;
        Ok(configuration
            .get(METADATA_COUNTRY)
            .and_then(serde_json::Value::as_str)
            .filter(|code| code.len() == 2 && code.bytes().all(|byte| byte.is_ascii_alphabetic()))
            .map(str::to_ascii_uppercase))
    }

    async fn allow(&self, id: &str, allowed: &Allowed) -> Result<(), Failure> {
        policy::rewritten(self, id, &policy::Edit::Allow(allowed)).await
    }

    async fn claimable(&self, id: &str, allowed: &Allowed) -> Result<(), Failure> {
        policy::rewritten(self, id, &policy::Edit::Claimable(allowed)).await
    }

    async fn opens_without_password(&self, id: &str) -> Result<Opening, Failure> {
        opening::told(self, id).await
    }

    async fn suspend(&self, id: &str) -> Result<(), Failure> {
        self.untried(id)?;
        policy::rewritten(self, id, &policy::Edit::Suspend).await
    }

    async fn sessions(&self, member: &str) -> Result<Vec<Session>, Failure> {
        let response = self.as_admin(Method::Get, SESSIONS, None).await?;
        let listed: Vec<SessionResource> = self
            .endpoint()
            .decode(&response, "the media server's sessions could not be read")?;
        Ok(listed
            .into_iter()
            .filter(|session| session.user == member)
            .map(|session| Session {
                device_id: session.device_id,
                device: session.device,
                client: session.client,
                last_seen: session.last_activity,
            })
            .collect())
    }

    async fn signs_devices_in(&self) -> Result<bool, Failure> {
        Ok(false)
    }

    async fn libraries(&self) -> Result<Vec<NamedLibrary>, Failure> {
        let response = self
            .as_admin(Method::Get, "/Library/MediaFolders?Fields=Guid", None)
            .await?;
        let held: FoldersResource = self
            .endpoint()
            .decode(&response, "the server's libraries could not be read")?;
        Ok(held
            .items
            .into_iter()
            .map(|folder| NamedLibrary {
                id: folder.guid,
                name: folder.name,
            })
            .collect())
    }
}

#[async_trait]
impl Making for Emby {
    fn service(&self) -> &'static str {
        super::SERVICE
    }

    async fn accounts(&self) -> Result<Vec<Member>, Failure> {
        self.household().await
    }

    async fn made(&self, name: &str, _password: &str) -> Result<Member, Failure> {
        made(self, name).await
    }

    async fn finished(&self, id: &str, password: &str) -> Result<(), Failure> {
        resetting::worded(self, id, password).await?;
        policy::rewritten(self, id, &policy::Edit::Hide).await
    }

    async fn taken_away(&self, id: &str) -> Result<(), Failure> {
        self.withdraw(id).await
    }

    async fn switched_off(&self, id: &str) -> Result<(), Failure> {
        self.suspend(id).await
    }
}

/// The account Emby makes under `name`, which takes no password with it.
async fn made(emby: &Emby, name: &str) -> Result<Member, Failure> {
    let body = serde_json::json!({ "Name": name }).to_string();
    let response = emby
        .as_admin(Method::Post, "/Users/New", Some(body))
        .await?;
    let made: UserResource = emby
        .endpoint()
        .decode(&response, "the account could not be read back")?;
    Ok(made.member())
}

async fn standing(emby: &Emby, signed: &Signed) -> Result<bool, Failure> {
    if !a_key(&signed.token) || !an_account(&signed.id) {
        return Ok(false);
    }
    let asking = Family::carried(&emby.request(Method::Get, SESSIONS, None), &signed.token);
    let response = emby.endpoint().send(&asking).await?;
    if REFUSED.contains(&response.status) {
        return Ok(false);
    }
    let sessions: Vec<SessionResource> = emby.endpoint().decode(&response, UNSTOOD)?;
    if !sessions.iter().any(|session| session.user == signed.id) {
        return Ok(false);
    }
    let asking = Family::carried(
        &emby.request(Method::Get, &format!("/Users/{}", signed.id), None),
        &signed.token,
    );
    let response = emby.endpoint().send(&asking).await?;
    if REFUSED.contains(&response.status) || response.status == GONE {
        return Ok(false);
    }
    let held: UserResource = emby.endpoint().decode(&response, UNSTOOD)?;
    Ok(held.id == signed.id && held.stands())
}

async fn whoever(
    emby: &Emby,
    name: &str,
    password: &str,
    device: &str,
) -> Result<Option<Signed>, Failure> {
    if !a_device(device) {
        return Err(emby.misshapen("a device"));
    }
    let body = serde_json::json!({ "Username": name, "Pw": password }).to_string();
    let mut request = emby.request(Method::Post, SIGN_IN, Some(body));
    request
        .headers
        .push((SIGNING_IN_HEADER.to_owned(), Speaking::signing_in(device)));
    let response = emby.endpoint().send(&request).await?;
    if response.status == SHUT && locked(emby, name).await? {
        return Err(Failure::Unavailable {
            service: super::SERVICE.to_owned(),
        });
    }
    if REFUSED.contains(&response.status) {
        return Ok(None);
    }
    let signed: SignedIn = emby
        .endpoint()
        .decode(&response, "the sign-in was not accepted")?;
    Ok(Some(Signed {
        id: signed.user.id,
        token: signed.token,
    })
    .filter(|signed| an_account(&signed.id) && a_key(&signed.token)))
}

/// Whether Emby keeps the account `name` locked after wrong passwords, which it answers as
/// it does an account that is switched off. An administrator Emby lets nobody sign in as is
/// not told apart from one it locked.
async fn locked(emby: &Emby, name: &str) -> Result<bool, Failure> {
    let response = match emby.as_admin(Method::Get, "/Users", None).await {
        Err(Failure::Unauthorised { .. }) => return Ok(true),
        answered => answered?,
    };
    let held: Vec<UserResource> = emby
        .endpoint()
        .decode(&response, "the household's accounts could not be read")?;
    Ok(held
        .into_iter()
        .filter(|user| user.name.to_lowercase() == name.to_lowercase())
        .filter_map(|user| user.policy)
        .any(|policy| policy.locked() && !policy.disabled))
}

async fn claim(emby: &Emby, name: &str, password: &str, device: &str) -> Result<bool, Failure> {
    let unclaimed = String::new();
    let Some(signed) = whoever(emby, name, &unclaimed, device).await? else {
        return Ok(false);
    };
    let body = serde_json::json!({ "NewPw": password }).to_string();
    let changing = Family::carried(
        &emby.request(
            Method::Post,
            &format!("/Users/{}/Password", signed.id),
            Some(body),
        ),
        &signed.token,
    );
    let response = emby.endpoint().send(&changing).await?;
    emby.endpoint().expect_success(&response)?;
    let leaving = Family::carried(
        &emby.request(Method::Post, "/Sessions/Logout", None),
        &signed.token,
    );
    let _ = emby.endpoint().send(&leaving).await;
    Ok(true)
}

async fn when_invited(emby: &Emby, since: Instant) -> Result<Vec<Invited>, Failure> {
    let response = emby.as_admin(Method::Get, "/Users", None).await?;
    let held: Vec<UserResource> = emby
        .endpoint()
        .decode(&response, "the household's accounts could not be read")?;
    let mut latest: Vec<(String, Option<Instant>)> = held
        .into_iter()
        .filter_map(|user| Some((user.id, user.created?)))
        .filter(|(id, created)| an_account(id) && *created >= since)
        .map(|(id, created)| (id, Some(created)))
        .collect();
    let recorded = log::since(&emby.server, since).await?;
    for (member, at) in about(emby, recorded.entries, &[ACCOUNT_MADE, PASSWORD_MOVED]).await? {
        match latest.iter_mut().find(|(id, _)| *id == member) {
            Some((_, latest)) if *latest < at => *latest = at,
            Some(_) => {}
            None => latest.push((member, at)),
        }
    }
    Ok(latest
        .into_iter()
        .map(|(member, at)| Invited { member, at })
        .collect())
}

/// Each account an entry of one of `kinds` names, with when: Emby names an account in its
/// log by a number of its own, so each is asked for once, and one it no longer holds is
/// left out.
async fn about(
    emby: &Emby,
    entries: Vec<Activity>,
    kinds: &[&str],
) -> Result<Vec<(String, Option<Instant>)>, Failure> {
    let mut accounts: BTreeMap<String, Option<String>> = BTreeMap::new();
    let mut named = Vec::new();
    for entry in entries {
        let at = entry.at();
        let Some(user) = entry
            .user
            .filter(|_| kinds.contains(&entry.kind.as_str()))
            .filter(|user| crate::shape::an_item(user))
        else {
            continue;
        };
        let account = if let Some(account) = accounts.get(&user) {
            account.clone()
        } else {
            let account = held_as(emby, &user).await?;
            accounts.insert(user, account.clone());
            account
        };
        named.extend(account.map(|member| (member, at)));
    }
    Ok(named)
}

async fn held_as(emby: &Emby, internal: &str) -> Result<Option<String>, Failure> {
    let response = emby
        .as_admin(Method::Get, &format!("/Users/{internal}"), None)
        .await?;
    if response.status == GONE {
        return Ok(None);
    }
    let held: UserResource = emby.endpoint().decode(
        &response,
        "an account the media server recorded could not be read",
    )?;
    Ok(Some(held.id).filter(|id| an_account(id)))
}

pub(super) async fn holdings(
    emby: &Emby,
    member: Option<&str>,
    most: u32,
) -> Result<Vec<Item>, Failure> {
    shelf::holdings(emby, member, most).await
}

pub(super) async fn now_playing(
    emby: &Emby,
    member: Option<&str>,
) -> Result<Vec<Playback>, Failure> {
    playing::playing(&emby.server, member).await
}
