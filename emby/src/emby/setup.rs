use async_trait::async_trait;

use super::household::policy::{rewritten_as, Edit};
use super::{Emby, Family, Opened, SERVICE, SETUP_DEVICE};
use crate::credential::Credential;
use lemonfiber_ports::http::Method;
use lemonfiber_ports::service::{Failure, MediaServer};

const WIZARD: &str = "/Startup/Configuration";

const FIRST_USER: &str = "/Startup/User";

const REMOTE_ACCESS: &str = "/Startup/RemoteAccess";

const COMPLETE: &str = "/Startup/Complete";

const WIZARD_DONE: u16 = 401;

/// The language the wizard asks about, which its own answer holds while it waits.
const LANGUAGE: &str = "UICulture";

#[async_trait]
impl MediaServer for Emby {
    async fn startup_completed(&self) -> Result<bool, Failure> {
        let response = self
            .endpoint()
            .send(&self.request(Method::Get, WIZARD, None))
            .await?;
        if response.status == WIZARD_DONE {
            return Ok(true);
        }
        self.endpoint().expect_success(&response)?;
        serde_json::from_str::<serde_json::Value>(&response.body)
            .ok()
            .filter(|answer| answer.get(LANGUAGE).is_some())
            .map(|_| false)
            .ok_or_else(|| Failure::Unavailable {
                service: SERVICE.to_owned(),
            })
    }

    async fn replace_admin_password(&self, replacement: &str) -> Result<(), Failure> {
        replaced(self, replacement).await
    }

    async fn create_admin(&self, name: &str, password: &str) -> Result<(), Failure> {
        created(self, name, password).await
    }
}

async fn created(emby: &Emby, name: &str, password: &str) -> Result<(), Failure> {
    let waiting = emby
        .endpoint()
        .send(&emby.request(Method::Get, FIRST_USER, None))
        .await?;
    emby.endpoint().expect_success(&waiting)?;
    for (path, body) in [
        (
            FIRST_USER,
            Some(serde_json::json!({ "Name": name, "Password": password }).to_string()),
        ),
        (
            REMOTE_ACCESS,
            Some(serde_json::json!({ "EnableAutomaticPortMapping": false }).to_string()),
        ),
        (COMPLETE, None),
    ] {
        let response = emby
            .endpoint()
            .send(&emby.request(Method::Post, path, body))
            .await?;
        emby.endpoint().expect_success(&response)?;
    }
    let made = Credential {
        username: name.to_owned(),
        password: password.to_owned(),
    };
    let session = emby.server.signed_in(&made, SETUP_DEVICE).await?;
    let hidden = rewritten_as(emby, &session, &Edit::Hide).await;
    left(emby, &session).await;
    hidden
}

async fn replaced(emby: &Emby, replacement: &str) -> Result<(), Failure> {
    if replacement.is_empty() {
        return Err(emby.endpoint().refused("no replacement password was given"));
    }
    let in_force = emby.credential()?;
    let session = emby.server.signed_in(&in_force, SETUP_DEVICE).await?;
    let proved = changed(emby, &in_force, &session, replacement).await;
    left(emby, proved.as_ref().unwrap_or(&session)).await;
    proved.map(drop)
}

/// The administrator's password changed to `replacement` as `session`, and the session
/// signing in with it opened.
async fn changed(
    emby: &Emby,
    in_force: &Credential,
    session: &Opened,
    replacement: &str,
) -> Result<Opened, Failure> {
    let body = serde_json::json!({ "NewPw": replacement }).to_string();
    let changing = Family::carried(
        &emby.request(
            Method::Post,
            &format!("/Users/{}/Password", session.user),
            Some(body),
        ),
        &session.token,
    );
    let response = emby.endpoint().send(&changing).await?;
    emby.endpoint().expect_success(&response)?;
    let proving = Credential {
        username: in_force.username.clone(),
        password: replacement.to_owned(),
    };
    match emby.server.signed_in(&proving, SETUP_DEVICE).await {
        Err(Failure::Unauthorised { .. }) => Err(emby
            .endpoint()
            .refused("Emby did not take the new password at a sign-in")),
        proved => proved,
    }
}

/// The device `session` was opened as removed, which ends the session and takes the device
/// out of those Emby shows its administrator; signing out would leave it there. Not being
/// removed undoes nothing that was done.
async fn left(emby: &Emby, session: &Opened) {
    let leaving = Family::carried(
        &emby.request(Method::Delete, &format!("/Devices?Id={SETUP_DEVICE}"), None),
        &session.token,
    );
    let _ = emby.endpoint().send(&leaving).await;
}
