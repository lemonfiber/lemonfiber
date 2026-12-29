mod opening;
mod policy;
mod resetting;
mod shelf;

use async_trait::async_trait;

use super::{item_type, Family, Jellyfin, Speaking};
use crate::shape::{a_device, a_key, an_id};
use adapter_kit_jellyfin::client::{Dialect, SIGN_IN};
use adapter_kit_jellyfin::inviting::Making;
use adapter_kit_jellyfin::log::{self, Since};
use adapter_kit_jellyfin::playing::{self, SESSIONS};
use lemonfiber_ports::http::Method;
use lemonfiber_ports::media::Kind;
use lemonfiber_ports::service::{
    Access, Allowed, Certificate, Failure, HoldAside, Household, Invited, Item, Member,
    NamedLibrary, Opening, PasswordChanged, PasswordsChanged, Playback, Session, SignInCode,
    Signed, Unrated,
};
use lemonfiber_ports::Instant;

/// Why no member signs in by a code another service issues: Jellyfin holds its accounts
/// itself.
const OWN_ACCOUNTS: &str =
    "Jellyfin holds its accounts itself, so no outside service issues a code to sign in by";

const METADATA_COUNTRY: &str = "MetadataCountryCode";

/// The id of the provider Jellyfin itself signs its accounts in by.
const OWN_PROVIDER: &str = "Jellyfin.Server.Implementations.Users.DefaultAuthenticationProvider";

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
        deserialize_with = "crate::jellyfin::moment"
    )]
    last_activity: Option<Instant>,
    #[serde(
        rename = "LastLoginDate",
        default,
        deserialize_with = "crate::jellyfin::moment"
    )]
    last_login: Option<Instant>,
}

#[derive(serde::Deserialize, Default)]
struct PolicyResource {
    #[serde(rename = "EnableAllFolders", default)]
    every_library: bool,
    #[serde(rename = "EnabledFolders", default)]
    libraries: Vec<String>,
    #[serde(rename = "MaxParentalRating", default)]
    age_limit: Option<u32>,
    #[serde(rename = "BlockUnratedItems", default)]
    unrated_blocked: Vec<String>,
    #[serde(rename = "IsAdministrator", default)]
    administrator: bool,
    #[serde(rename = "IsDisabled", default)]
    disabled: bool,
    #[serde(rename = "AuthenticationProviderId", default)]
    provider: Option<String>,
}

impl PolicyResource {
    /// Whether no password opens the account, whatever it is.
    fn closed(&self) -> bool {
        self.provider
            .as_deref()
            .is_some_and(|named| named.eq_ignore_ascii_case(opening::CLOSED_PROVIDER))
    }

    /// Whether another provider than one of the server's own signs the account in.
    fn signed_in_elsewhere(&self) -> bool {
        !self.closed()
            && self
                .provider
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
                age_limit: policy.age_limit,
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
        deserialize_with = "crate::jellyfin::moment"
    )]
    last_activity: Option<Instant>,
}

#[derive(serde::Deserialize)]
struct AccountResource {
    #[serde(rename = "Policy", default)]
    policy: serde_json::Map<String, serde_json::Value>,
}

#[derive(serde::Deserialize)]
struct RatingResource {
    #[serde(rename = "Name", default)]
    name: String,
    #[serde(rename = "Value", default)]
    age: Option<u32>,
}

#[derive(serde::Deserialize)]
struct FolderResource {
    #[serde(rename = "Id", default)]
    id: String,
    #[serde(rename = "Name", default)]
    name: String,
}

#[derive(serde::Deserialize)]
struct FoldersResource {
    #[serde(rename = "Items", default)]
    items: Vec<FolderResource>,
}

const RATINGS: &str = "/Localization/ParentalRatings";

/// Why no account is given a password that is none.
const NO_PASSWORD: &str = "no password was given for the account";

const ACCOUNT_MADE: &str = "UserCreated";

const PASSWORD_MOVED: &str = "UserPasswordChanged";

#[async_trait]
impl Household for Jellyfin {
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
            return made(self, serde_json::json!({ "Name": name })).await;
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
        if !an_id(id) {
            return Err(self.misshapen("an account"));
        }
        let body = serde_json::json!({ "ResetPassword": true }).to_string();
        let response = self
            .as_admin(Method::Post, &format!("/Users/{id}/Password"), Some(body))
            .await?;
        self.endpoint().expect_success(&response)
    }

    async fn withdraw(&self, id: &str) -> Result<(), Failure> {
        if !an_id(id) {
            return Err(self.misshapen("an account"));
        }
        let response = self
            .as_admin(Method::Delete, &format!("/Users/{id}"), None)
            .await?;
        self.endpoint().expect_success(&response)
    }

    async fn when_invited(&self, since: Instant) -> Result<Vec<Invited>, Failure> {
        let recorded = log::since(&self.server, since).await?;
        Ok(recorded
            .entries
            .into_iter()
            .filter(|entry| entry.kind == ACCOUNT_MADE || entry.kind == PASSWORD_MOVED)
            .filter_map(|entry| {
                let at = entry.at();
                about(entry.user).map(|member| Invited { member, at })
            })
            .collect())
    }

    async fn passwords_changed(&self, since: Instant) -> Result<PasswordsChanged, Failure> {
        let Since {
            reaches_back,
            entries,
        } = log::since(&self.server, since).await?;
        Ok(PasswordsChanged {
            reaches_back,
            changed: entries
                .into_iter()
                .filter(|entry| entry.kind == PASSWORD_MOVED)
                .filter_map(|entry| {
                    let at = entry.at();
                    about(entry.user).map(|member| PasswordChanged { member, at })
                })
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
                rating.age.map(|age| Certificate {
                    name: rating.name,
                    age,
                })
            })
            .collect())
    }

    async fn country(&self) -> Result<Option<String>, Failure> {
        let configuration =
            super::configured::document(self, super::configured::CONFIGURATION, "the country")
                .await?;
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
        let response = self
            .as_admin(Method::Get, "/QuickConnect/Enabled", None)
            .await?;
        self.endpoint().decode(
            &response,
            "the media server would not say whether it signs devices in by code",
        )
    }

    async fn libraries(&self) -> Result<Vec<NamedLibrary>, Failure> {
        let response = self
            .as_admin(Method::Get, "/Library/MediaFolders", None)
            .await?;
        let held: FoldersResource = self
            .endpoint()
            .decode(&response, "the server's libraries could not be read")?;
        Ok(held
            .items
            .into_iter()
            .map(|folder| NamedLibrary {
                id: folder.id,
                name: folder.name,
            })
            .collect())
    }
}

#[async_trait]
impl Making for Jellyfin {
    fn service(&self) -> &'static str {
        super::SERVICE
    }

    async fn accounts(&self) -> Result<Vec<Member>, Failure> {
        self.household().await
    }

    async fn made(&self, name: &str, password: &str) -> Result<Member, Failure> {
        made(
            self,
            serde_json::json!({ "Name": name, "Password": password }),
        )
        .await
    }

    async fn finished(&self, _id: &str, _password: &str) -> Result<(), Failure> {
        Ok(())
    }

    async fn taken_away(&self, id: &str) -> Result<(), Failure> {
        self.withdraw(id).await
    }

    async fn switched_off(&self, id: &str) -> Result<(), Failure> {
        self.suspend(id).await
    }
}

/// The account Jellyfin makes where it is asked for `asked`.
async fn made(jellyfin: &Jellyfin, asked: serde_json::Value) -> Result<Member, Failure> {
    let response = jellyfin
        .as_admin(Method::Post, "/Users/New", Some(asked.to_string()))
        .await?;
    let made: UserResource = jellyfin
        .endpoint()
        .decode(&response, "the account could not be read back")?;
    Ok(made.member())
}

/// The account an entry of the log names, where it names one.
fn about(user: Option<String>) -> Option<String> {
    user.filter(|user| an_id(user))
}

async fn standing(jellyfin: &Jellyfin, signed: &Signed) -> Result<bool, Failure> {
    if !a_key(&signed.token) {
        return Ok(false);
    }
    let mut request = jellyfin.request(Method::Get, "/Users/Me", None);
    request.headers.push((
        super::AUTHORIZATION_HEADER.to_owned(),
        Speaking::carrying(&signed.token),
    ));
    let response = jellyfin.endpoint().send(&request).await?;

    if response.status == WITHDRAWN {
        return Ok(false);
    }

    let held: UserResource = jellyfin.endpoint().decode(
        &response,
        "whether the account still stands could not be read",
    )?;

    Ok(held.id == signed.id && held.claimed() && held.policy.is_none_or(|policy| !policy.disabled))
}

const WITHDRAWN: u16 = 401;

async fn whoever(
    jellyfin: &Jellyfin,
    name: &str,
    password: &str,
    device: &str,
) -> Result<Option<Signed>, Failure> {
    if !a_device(device) {
        return Err(jellyfin.misshapen("a device"));
    }
    let body = serde_json::json!({ "Username": name, "Pw": password }).to_string();
    let mut request = jellyfin.request(Method::Post, SIGN_IN, Some(body));
    request.headers.push((
        Speaking::SIGNING_IN_HEADER.to_owned(),
        Speaking::signing_in(device),
    ));
    let response = jellyfin.endpoint().send(&request).await?;

    if REFUSED.contains(&response.status) {
        return Ok(None);
    }

    let signed: SignedIn = jellyfin
        .endpoint()
        .decode(&response, "the sign-in was not accepted")?;

    Ok(Some(Signed {
        id: signed.user.id,
        token: signed.token,
    })
    .filter(|signed| !signed.id.is_empty() && a_key(&signed.token)))
}

async fn claim(
    jellyfin: &Jellyfin,
    name: &str,
    password: &str,
    device: &str,
) -> Result<bool, Failure> {
    let unclaimed = String::new();
    let Some(signed) = whoever(jellyfin, name, &unclaimed, device)
        .await?
        .filter(|signed| an_id(&signed.id))
    else {
        return Ok(false);
    };
    let body = serde_json::json!({ "CurrentPw": unclaimed, "NewPw": password }).to_string();
    let changing = Family::carried(
        &jellyfin.request(
            Method::Post,
            &format!("/Users/{}/Password", signed.id),
            Some(body),
        ),
        &signed.token,
    );
    let response = jellyfin.endpoint().send(&changing).await?;
    jellyfin.endpoint().expect_success(&response)?;
    let leaving = Family::carried(
        &jellyfin.request(Method::Post, "/Sessions/Logout", None),
        &signed.token,
    );
    let _ = jellyfin.endpoint().send(&leaving).await;
    Ok(true)
}

const REFUSED: [u16; 2] = [401, 403];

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

pub(super) async fn holdings(
    jellyfin: &Jellyfin,
    member: Option<&str>,
    most: u32,
) -> Result<Vec<Item>, Failure> {
    shelf::holdings(jellyfin, member, most).await
}

pub(super) async fn now_playing(
    jellyfin: &Jellyfin,
    member: Option<&str>,
) -> Result<Vec<Playback>, Failure> {
    playing::playing(&jellyfin.server, member).await
}
