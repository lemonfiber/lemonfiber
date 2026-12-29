use async_trait::async_trait;
use serde::Deserialize;

use super::{Family, Jellyfin, SERVICE};
use crate::credential::Credential;
use crate::shape::an_id;
use adapter_kit_jellyfin::client::{Opened, SETUP_DEVICE};
use lemonfiber_ports::http::Method;
use lemonfiber_ports::service::{Failure, MediaServer};

/// What Jellyfin tells anybody of itself. What answers in its place while it starts says
/// nothing under this name of whether its first run is done.
#[derive(Deserialize)]
struct PublicInfo {
    #[serde(rename = "StartupWizardCompleted")]
    startup_wizard_completed: Option<bool>,
}

#[async_trait]
impl MediaServer for Jellyfin {
    async fn startup_completed(&self) -> Result<bool, Failure> {
        let response = self
            .endpoint()
            .send(&self.request(Method::Get, "/System/Info/Public", None))
            .await?;
        let info: PublicInfo = self
            .endpoint()
            .decode(&response, "the public system info could not be read")?;
        info.startup_wizard_completed
            .ok_or_else(|| Failure::Unavailable {
                service: SERVICE.to_owned(),
            })
    }

    async fn replace_admin_password(&self, replacement: &str) -> Result<(), Failure> {
        replaced(self, replacement).await
    }

    async fn create_admin(&self, name: &str, password: &str) -> Result<(), Failure> {
        let waiting = self
            .endpoint()
            .send(&self.request(Method::Get, "/Startup/User", None))
            .await?;
        self.endpoint().expect_success(&waiting)?;

        let body = serde_json::json!({ "Name": name, "Password": password }).to_string();
        let created = self
            .endpoint()
            .send(&self.request(Method::Post, "/Startup/User", Some(body)))
            .await?;
        self.endpoint().expect_success(&created)?;

        let completed = self
            .endpoint()
            .send(&self.request(Method::Post, "/Startup/Complete", None))
            .await?;
        self.endpoint().expect_success(&completed)
    }
}

async fn replaced(jellyfin: &Jellyfin, replacement: &str) -> Result<(), Failure> {
    if replacement.is_empty() {
        return Err(jellyfin
            .endpoint()
            .refused("no replacement password was given"));
    }
    let in_force = jellyfin.credential()?;
    let session = jellyfin.server.signed_in(&in_force, SETUP_DEVICE).await?;
    let proved = changed(jellyfin, &in_force, &session, replacement).await;
    left(jellyfin, proved.as_ref().unwrap_or(&session)).await;
    proved.map(drop)
}

/// The administrator's password changed to `replacement` as `session`, and the session
/// signing in with it opened.
async fn changed(
    jellyfin: &Jellyfin,
    in_force: &Credential,
    session: &Opened,
    replacement: &str,
) -> Result<Opened, Failure> {
    if !an_id(&session.user) {
        return Err(jellyfin
            .endpoint()
            .refused("the sign-in named no account Jellyfin could hold"));
    }
    let body =
        serde_json::json!({ "CurrentPw": in_force.password, "NewPw": replacement }).to_string();
    let changing = Family::carried(
        &jellyfin.request(
            Method::Post,
            &format!("/Users/{}/Password", session.user),
            Some(body),
        ),
        &session.token,
    );
    let response = jellyfin.endpoint().send(&changing).await?;
    jellyfin.endpoint().expect_success(&response)?;
    let proving = Credential {
        username: in_force.username.clone(),
        password: replacement.to_owned(),
    };
    match jellyfin.server.signed_in(&proving, SETUP_DEVICE).await {
        Err(Failure::Unauthorised { .. }) => Err(jellyfin
            .endpoint()
            .refused("Jellyfin did not take the new password at a sign-in")),
        proved => proved,
    }
}

/// `session` signed out, which takes the device it was opened as out of the devices
/// Jellyfin shows its administrator. Not being signed out undoes nothing that was done.
async fn left(jellyfin: &Jellyfin, session: &Opened) {
    let leaving = Family::carried(
        &jellyfin.request(Method::Post, "/Sessions/Logout", None),
        &session.token,
    );
    let _ = jellyfin.endpoint().send(&leaving).await;
}
