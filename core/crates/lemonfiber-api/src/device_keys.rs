//! Registering, listing and revoking the keys a phone proves the operator with, and
//! the challenges it signs.
//!
//! **The operator's alone.** A member session and a key of any scope are refused at
//! every route: a device key proves the operator, and nobody else has anything to prove
//! with one.
//!
//! **Registering asks for the password in the same request**, over the connection a key
//! may cross, as minting a key does: the registration is what lets a phone stand in for
//! the password from then on.
//!
//! **A challenge belongs to the token that asked for it.** It is good for one mint from
//! the session or run that holds that token, with that device key, for one minute; a
//! registration challenge is good for one browser's registration the same way.
//!
//! **A browser's key is made at the console.** Its registration is read against the
//! `Origin` the request names, where that is this server's own address by a name over
//! `https`, or on loopback, and against no other.

use axum::extract::rejection::JsonRejection;
use axum::extract::{Path, State};

use axum::body::Bytes;
use axum::http::{header, HeaderMap};
use axum::response::Response;
use axum::{Extension, Json};
use lemonfiber_core::app::Command;
use lemonfiber_core::device_keys::run::Asked;
use lemonfiber_core::device_keys::{Attestation, Console};
use serde::Deserialize;

use crate::admission::Caller;
use crate::guard::{Arrived, Presented};
use crate::read::carried_out;
use crate::refusal::Refusal;
use crate::router::Serving;
use crate::routing::{Serves, Taking};

/// Where device keys are listed and registered.
pub const DEVICE_KEYS: &str = "/api/device-keys";

/// Where one device key is revoked, by its name.
pub const A_DEVICE_KEY: &str = "/api/device-keys/{name}";

/// Where a challenge for one device key is asked for.
pub const CHALLENGE: &str = "/api/device-keys/{name}/challenge";

/// Where a challenge for a browser to register a device key with is asked for.
pub const REGISTERING: &str = "/api/device-keys/challenge";

/// Where authenticator metadata is imported.
pub const METADATA: &str = "/api/device-keys/metadata";

/// What a registration is asked with.
#[derive(Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "DeviceKeyRegistering")]
struct Registering {
    /// What to call it: lower-case letters, digits, dots, dashes and underscores.
    name: String,
    /// The public half of a P-256 key pair, as its `SubjectPublicKeyInfo` in base64url,
    /// its point uncompressed; left out of a browser's registration, whose attestation
    /// carries it.
    #[serde(default)]
    public_key: Option<String>,
    /// The platform's attestation of where the key lives: a browser's is its `WebAuthn`
    /// registration, made with the challenge `POST /api/device-keys/challenge` issued.
    #[serde(default)]
    attestation: Option<Attestation>,
    /// The operator's password, given again.
    #[schemars(transform = lemonfiber_error::withheld::secret)]
    password: String,
}

/// What a registration asked for, the password and the key withheld.
impl std::fmt::Debug for Registering {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.debug_struct("Registering")
            .field("name", &self.name)
            .field("attestation", &self.attestation)
            .finish_non_exhaustive()
    }
}

/// What an import of authenticator metadata is asked with.
#[derive(Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "DeviceKeyMetadataImporting")]
struct Importing {
    /// The file the FIDO Alliance's Metadata Service publishes, as it was downloaded.
    metadata: String,
    /// The operator's password, given again.
    #[schemars(transform = lemonfiber_error::withheld::secret)]
    password: String,
}

/// What an import asked for: neither the file nor the password.
impl std::fmt::Debug for Importing {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.debug_struct("Importing").finish_non_exhaustive()
    }
}

/// The bodies a registration and an import take, each with the route it is sent to.
pub(crate) fn bodies() -> [(&'static str, schemars::Schema); 2] {
    [
        (DEVICE_KEYS, schemars::schema_for!(Registering)),
        (METADATA, schemars::schema_for!(Importing)),
    ]
}

/// The four routes device keys are kept through, each answering as the command it
/// reaches does.
#[must_use]
pub fn routes() -> Serves<Serving> {
    let registering = Asked::Register {
        name: String::new(),
        public_key: None,
        attestation: None,
        from: None,
        session: String::new(),
        console: None,
    };
    let importing = Asked::Import {
        metadata: String::new(),
        password: true,
        from: None,
    };
    let challenging = Asked::Challenge {
        name: String::new(),
        session: String::new(),
    };
    let answered = |asked| Command::DeviceKeys(asked).answered_under();
    Serves::new()
        .get(DEVICE_KEYS, listed, answered(Asked::List))
        .post(DEVICE_KEYS, registered, Taking::Body, answered(registering))
        .delete(
            A_DEVICE_KEY,
            revoked,
            Taking::Body,
            answered(Asked::Revoke {
                name: String::new(),
            }),
        )
        .post(
            CHALLENGE,
            challenged,
            Taking::Nothing,
            answered(challenging),
        )
        .post(
            REGISTERING,
            registration_challenged,
            Taking::Nothing,
            answered(Asked::Registering {
                session: String::new(),
            }),
        )
        .post_up_to(
            METADATA,
            imported,
            lemonfiber_core::device_keys::metadata::LARGEST,
            answered(importing),
        )
}

/// Every device key.
async fn listed(State(serving): State<Serving>, caller: Caller) -> Response {
    match operator(&caller) {
        Ok(()) => carried_out(&serving.ctx, Command::DeviceKeys(Asked::List)).await,
        Err(refused) => *refused,
    }
}

/// A device key registered, once the password proves the operator.
async fn registered(
    State(serving): State<Serving>,
    caller: Caller,
    arrived: Option<Extension<Arrived>>,
    Extension(Presented(token)): Extension<Presented>,
    headers: HeaderMap,
    given: Result<Json<Registering>, JsonRejection>,
) -> Response {
    if let Err(refused) = operator(&caller) {
        return *refused;
    }
    let Some(Extension(arrived)) = arrived.filter(|Extension(arrived)| arrived.may_carry_a_key())
    else {
        return Refusal::KeyInTheClear.answered();
    };
    let Ok(Json(given)) = given else {
        return Refusal::NotAKeyRequest.answered();
    };
    let asked = Asked::Register {
        name: given.name,
        public_key: given.public_key,
        attestation: given.attestation,
        from: Some(arrived.from),
        session: token,
        console: console(&headers, &serving.bound),
    };
    let ctx = crate::admission::typed(&serving.ctx, given.password);
    carried_out(&ctx, Command::DeviceKeys(asked)).await
}

/// Authenticator metadata imported, once the password proves the operator.
async fn imported(
    State(serving): State<Serving>,
    caller: Caller,
    arrived: Option<Extension<Arrived>>,
    given: Result<Json<Importing>, JsonRejection>,
) -> Response {
    if let Err(refused) = operator(&caller) {
        return *refused;
    }
    let Some(Extension(arrived)) = arrived.filter(|Extension(arrived)| arrived.may_carry_a_key())
    else {
        return Refusal::KeyInTheClear.answered();
    };
    let Ok(Json(given)) = given else {
        return Refusal::NotAKeyRequest.answered();
    };
    let asked = Asked::Import {
        metadata: given.metadata,
        password: true,
        from: Some(arrived.from),
    };
    let ctx = crate::admission::typed(&serving.ctx, given.password);
    carried_out(&ctx, Command::DeviceKeys(asked)).await
}

/// A challenge for a browser to register a device key with, bound to the token that
/// asked.
async fn registration_challenged(
    State(serving): State<Serving>,
    caller: Caller,
    Extension(Presented(token)): Extension<Presented>,
) -> Response {
    if let Err(refused) = operator(&caller) {
        return *refused;
    }
    let asked = Asked::Registering { session: token };
    carried_out(&serving.ctx, Command::DeviceKeys(asked)).await
}

/// The console the request named in its `Origin`, where this server serves it.
pub(crate) fn console(headers: &HeaderMap, at: &crate::guard::Binding) -> Option<Console> {
    let origin = headers
        .get(header::ORIGIN)
        .and_then(|value| value.to_str().ok());
    crate::guard::console(origin, at)
}

/// A device key revoked, by its name, and every challenge standing for it spent, or that
/// revocation rehearsed where the body asks for it.
async fn revoked(
    State(serving): State<Serving>,
    caller: Caller,
    Path(name): Path<String>,
    body: Bytes,
) -> Response {
    let asked = operator(&caller).and_then(|()| crate::revoking::carried_in(&serving.ctx, &body));
    match asked {
        Ok(ctx) => carried_out(&ctx, Command::DeviceKeys(Asked::Revoke { name })).await,
        Err(refused) => *refused,
    }
}

/// A challenge for one registered device key, bound to the token that asked.
async fn challenged(
    State(serving): State<Serving>,
    caller: Caller,
    Extension(Presented(token)): Extension<Presented>,
    Path(name): Path<String>,
) -> Response {
    if let Err(refused) = operator(&caller) {
        return *refused;
    }
    let asked = Asked::Challenge {
        name,
        session: token,
    };
    carried_out(&serving.ctx, Command::DeviceKeys(asked)).await
}

/// Nothing where this caller is the operator, by a session or by this run's own token,
/// and the refusal it is answered with otherwise.
pub(crate) fn operator(caller: &Caller) -> Result<(), Box<Response>> {
    match caller {
        Caller::Operator | Caller::Machine => Ok(()),
        Caller::Member(_) => Err(Box::new(crate::refusal::not_yours(Some(
            "Device keys are the operator's, and only theirs.",
        )))),
        Caller::Key(_) => Err(Box::new(Refusal::NotForAKey.saying(
            "A key may not register, list or revoke device keys, or import what they are read \
             against, whatever its scope.",
        ))),
    }
}

#[cfg(test)]
mod tests;
