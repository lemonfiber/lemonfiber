use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;

use super::{a_machine, config, journaled, kept, password, phone, told};
use crate::app::Ctx;
use crate::device_keys::attestation::webauthn::Unmade;
use crate::device_keys::authenticator::{SETTING, trusted};
use crate::device_keys::browser::{MODEL, Registration, console};
use crate::device_keys::metadata::Unread;
use crate::device_keys::run::browsing::{unmade, unread};
use crate::device_keys::run::importing::{held, import_under, kept as metadata_kept, metadata_at};
use crate::device_keys::run::{
    Registering, list, makers_changed, register, registering, restored, revoke, swept,
};
use crate::device_keys::service::{Service, Serving as _, entry, payload};
use crate::device_keys::{Attestation, Backing, encoded};
use crate::error::Diagnose as _;
use crate::error::codes::device::{
    BROWSER_ATTESTATION_UNVERIFIED, CHALLENGE_NOT_STANDING, COUNT_DID_NOT_RISE, METADATA_DATED,
    METADATA_OLDER, METADATA_UNVERIFIED, MODEL_COMPROMISED, MODEL_UNLISTED, NO_ATTACHMENT,
    NO_BROWSER_ATTESTATION, NO_METADATA, NOT_ES256, NOT_METADATA, NOT_P256, NOT_THE_CONSOLE,
    SYNCED_PASSKEY, UNTRUSTED_MODEL, USER_NOT_VERIFIED,
};
use crate::journal::Kind;
use crate::test_support::a_context;

/// Trust `models` as the authenticator models a browser's key may come from.
fn trusting(ctx: &Ctx, models: &[&str]) {
    let path =
        crate::app::targets::beside_env(ctx, crate::config::paths::SETTINGS).unwrap_or_default();
    let written = serde_json::json!({
        "schema": 1,
        "written_by": "0.0.0",
        "values": { SETTING: models.join(",") },
    });
    assert!(std::fs::write(path, written.to_string()).is_ok());
}

/// The file the service signs, numbered `no`, listing `registration`'s model as
/// `status` says, with its root.
fn file(service: &Service, registration: &Registration, no: u64, status: &str) -> String {
    let mut listed = entry(MODEL, &["external"], status);
    if let Some(slot) = listed.pointer_mut("/metadataStatement/attestationRootCertificates") {
        *slot = serde_json::json!([STANDARD.encode(&registration.root.der)]);
    }
    service.signed(&payload(no, &[listed]), "ES256")
}

/// `registration` as a browser sends it, answering `challenge`.
fn sent(registration: &Registration) -> Attestation {
    Attestation::Webauthn {
        attestation_object: encoded(&registration.object()),
        client_data: encoded(&registration.client()),
    }
}

/// What a browser's registration at the console under the session `a-session` is asked
/// with.
fn browser<'a>(
    attestation: &'a Attestation,
    console: &'a crate::device_keys::Console,
) -> Registering<'a> {
    Registering {
        public_key: None,
        attestation: Some(attestation),
        session: "a-session",
        console: Some(console),
    }
}

/// A machine that trusts the model, keeps metadata listing it, and has issued the
/// session a registration challenge, with the registration answering it.
async fn ready(named: &str) -> (Ctx, Service, Registration) {
    let (ctx, _) = a_machine(named);
    trusting(&ctx, &[MODEL]);
    let Some(service) = Service::the_service() else {
        unreachable!("the service's chain is made")
    };
    let mut registration = Registration::new();
    let imported = import_under(
        &ctx,
        &file(&service, &registration, 3, "FIDO_CERTIFIED"),
        &service.root,
    )
    .await;
    assert!(imported.is_ok(), "{imported:?}");
    let Ok(issued) = registering(&ctx, "a-session").await else {
        unreachable!("a challenge is issued")
    };
    registration.challenge = issued.challenge;
    (ctx, service, registration)
}

fn code<T>(answered: Result<T, Box<crate::error::Problem>>) -> Option<crate::error::Code> {
    answered.err().map(|problem| problem.code)
}

#[tokio::test]
async fn a_browsers_key_registers_from_a_trusted_listed_model_with_how_it_is_found() {
    let (ctx, _, registration) = ready("browser").await;
    let console = console();
    let attestation = sent(&registration);
    let registered = register(&ctx, "yubikey", browser(&attestation, &console)).await;
    let Ok(registered) = registered else {
        unreachable!("the key registers: {registered:?}")
    };
    assert_eq!(registered.backing, Backing::SecurityKey);
    assert_eq!(registered.app, format!("authenticator:{MODEL}"));
    let record = kept(&ctx).active("yubikey").cloned();
    let browser_held = record.and_then(|record| record.browser);
    assert_eq!(browser_held.as_ref().map(|held| held.count), Some(7));
    let listing = list(&ctx).await;
    let Ok(listing) = listing else {
        unreachable!("the listing reads")
    };
    assert_eq!(
        listing.keys.first().and_then(|key| key.credential.clone()),
        Some(encoded(b"a-credential-id"))
    );
    assert_eq!(listing.metadata.map(|held| held.serial), Some(3));
    let again = register(&ctx, "another", browser(&attestation, &console)).await;
    assert_eq!(code(again), Some(CHALLENGE_NOT_STANDING));
}

#[tokio::test]
async fn a_browsers_registration_is_refused_for_each_reason_with_a_code_of_its_own() {
    let (ctx, _, registration) = ready("browser-refused").await;
    let console = console();
    let attestation = sent(&registration);
    let elsewhere = Registering {
        console: None,
        ..browser(&attestation, &console)
    };
    assert_eq!(
        code(register(&ctx, "yubikey", elsewhere).await),
        Some(NOT_THE_CONSOLE)
    );
    let unreadable = Attestation::Webauthn {
        attestation_object: "!".to_owned(),
        client_data: "!".to_owned(),
    };
    let refused = register(&ctx, "yubikey", browser(&unreadable, &console)).await;
    assert_eq!(code(refused), Some(BROWSER_ATTESTATION_UNVERIFIED));
    let unanswering = Attestation::Webauthn {
        attestation_object: encoded(&registration.object()),
        client_data: encoded(b"{}"),
    };
    let refused = register(&ctx, "yubikey", browser(&unanswering, &console)).await;
    assert_eq!(code(refused), Some(BROWSER_ATTESTATION_UNVERIFIED));
    trusting(&ctx, &[]);
    let refused = register(&ctx, "yubikey", browser(&attestation, &console)).await;
    assert_eq!(code(refused), Some(UNTRUSTED_MODEL));
    assert!(told(&ctx).iter().any(|said| said.contains("was refused")));
    assert!(kept(&ctx).keys.is_empty());
    let unkeyed = Registering {
        public_key: None,
        ..phone("", None)
    };
    assert_eq!(code(register(&ctx, "pixel", unkeyed).await), Some(NOT_P256));
}

#[tokio::test]
async fn a_browsers_key_with_no_metadata_imported_is_refused() {
    let (ctx, _) = a_machine("no-metadata");
    trusting(&ctx, &[MODEL]);
    let mut registration = Registration::new();
    let Ok(issued) = registering(&ctx, "a-session").await else {
        unreachable!("a challenge is issued")
    };
    registration.challenge = issued.challenge;
    let console = console();
    let attestation = sent(&registration);
    let refused = register(&ctx, "yubikey", browser(&attestation, &console)).await;
    assert_eq!(code(refused), Some(NO_METADATA));
}

#[tokio::test]
async fn a_registration_meeting_settings_or_metadata_that_do_not_read_is_refused_with_why() {
    let (ctx, _, mut registration) = ready("browser-unread").await;
    let console = console();
    let settings =
        crate::app::targets::beside_env(&ctx, crate::config::paths::SETTINGS).unwrap_or_default();
    assert!(std::fs::write(&settings, "not settings").is_ok());
    let unread_settings = trusted(Some(&settings))
        .err()
        .map(|failure| failure.problem().code);
    assert!(unread_settings.is_some());
    let attestation = sent(&registration);
    let refused = register(&ctx, "yubikey", browser(&attestation, &console)).await;
    assert_eq!(code(refused), unread_settings);
    trusting(&ctx, &[MODEL]);
    let Some(metadata) = metadata_at(&ctx) else {
        unreachable!("the machine keeps its configuration somewhere")
    };
    assert!(std::fs::write(&metadata, "not metadata").is_ok());
    let unread_metadata = code(metadata_kept(&ctx));
    assert!(unread_metadata.is_some());
    let Ok(issued) = registering(&ctx, "a-session").await else {
        unreachable!("a challenge is issued")
    };
    registration.challenge = issued.challenge;
    let attestation = sent(&registration);
    let refused = register(&ctx, "yubikey", browser(&attestation, &console)).await;
    assert_eq!(code(refused), unread_metadata);
    assert!(kept(&ctx).keys.is_empty());
}

#[tokio::test]
async fn an_import_is_kept_journaled_and_told_and_an_older_file_is_refused() {
    let (ctx, service, registration) = ready("import").await;
    assert!(journaled(&ctx).contains(&Kind::DeviceKeyMetadataImported { serial: 3 }));
    assert!(
        told(&ctx)
            .iter()
            .any(|said| said == "Authenticator metadata numbered 3 was imported")
    );
    let older = import_under(
        &ctx,
        &file(&service, &registration, 2, "FIDO_CERTIFIED"),
        &service.root,
    )
    .await;
    assert_eq!(code(older), Some(METADATA_OLDER));
    let same = import_under(
        &ctx,
        &file(&service, &registration, 3, "FIDO_CERTIFIED"),
        &service.root,
    )
    .await;
    assert!(same.is_ok());
    let garbage = crate::device_keys::run::import(&ctx, "not a file").await;
    assert_eq!(code(garbage), Some(NOT_METADATA));
}

#[tokio::test]
async fn an_import_saying_a_model_is_compromised_revokes_what_it_made_and_a_rehearsal_only_says_so()
{
    let (ctx, service, registration) = ready("compromised").await;
    let console = console();
    let attestation = sent(&registration);
    assert!(
        register(&ctx, "yubikey", browser(&attestation, &console))
            .await
            .is_ok()
    );
    let compromised = file(&service, &registration, 4, "REVOKED");
    let mut rehearsing = ctx.clone();
    rehearsing.dry_run = true;
    let rehearsed = import_under(&rehearsing, &compromised, &service.root).await;
    assert_eq!(
        rehearsed
            .as_ref()
            .map(|imported| (imported.revoked.clone(), imported.rehearsed)),
        Ok((vec!["yubikey".to_owned()], true))
    );
    assert!(kept(&ctx).active("yubikey").is_some());
    let imported = import_under(&ctx, &compromised, &service.root).await;
    assert_eq!(
        imported.map(|imported| imported.revoked),
        Ok(vec!["yubikey".to_owned()])
    );
    assert!(kept(&ctx).active("yubikey").is_none());
    assert!(
        told(&ctx)
            .iter()
            .any(|said| said == "The device key named yubikey was revoked")
    );
}

#[tokio::test]
async fn a_model_added_to_the_trusted_list_is_told_and_one_taken_off_has_its_keys_revoked() {
    let (ctx, _, registration) = ready("model-removed").await;
    let console = console();
    let attestation = sent(&registration);
    assert!(
        register(&ctx, "yubikey", browser(&attestation, &console))
            .await
            .is_ok()
    );
    let other = "0bb43545-fd2c-4185-87dd-feb0b2916ace";
    let both = format!("{MODEL},{other}");
    trusting(&ctx, &[MODEL, other]);
    assert!(
        makers_changed(&ctx, SETTING, Some(MODEL), Some(&both))
            .await
            .is_ok()
    );
    assert!(told(&ctx).iter().any(
        |said| said == &format!("The authenticator model {other} may now register device keys")
    ));
    assert!(kept(&ctx).active("yubikey").is_some());
    trusting(&ctx, &[other]);
    assert!(
        makers_changed(&ctx, SETTING, Some(&both), Some(other))
            .await
            .is_ok()
    );
    assert!(told(&ctx).iter().any(|said| said
        == &format!("The authenticator model {MODEL} may no longer register device keys")));
    assert!(kept(&ctx).active("yubikey").is_none());
    assert!(
        crate::app::outbox::load(&ctx)
            .history()
            .iter()
            .any(|alert| alert
                .meaning
                .contains("The authenticator model that made it"))
    );
}

#[tokio::test]
async fn a_count_that_did_not_rise_is_refused_told_as_a_copy_and_kept_as_it_was() {
    let (ctx, _, registration) = ready("copied").await;
    let console = console();
    let attestation = sent(&registration);
    assert!(
        register(&ctx, "yubikey", browser(&attestation, &console))
            .await
            .is_ok()
    );
    let count = |ctx: &Ctx| {
        kept(ctx)
            .active("yubikey")
            .and_then(|record| record.browser.as_ref().map(|held| held.count))
    };
    let stale = crate::device_keys::run::used(&ctx, "yubikey", Some(7)).await;
    assert_eq!(code(stale), Some(COUNT_DID_NOT_RISE));
    assert!(
        told(&ctx)
            .iter()
            .any(|said| said == "A mint carried a count the device key named yubikey had passed")
    );
    assert_eq!(count(&ctx), Some(7));
    assert!(
        crate::device_keys::run::used(&ctx, "yubikey", Some(8))
            .await
            .is_ok()
    );
    assert_eq!(count(&ctx), Some(8));
}

#[test]
fn every_refusal_a_browsers_key_or_its_metadata_meets_says_its_own_code_and_model() {
    let model = || "a-model".to_owned();
    let refused = [
        (Unmade::NoAttestation, NO_BROWSER_ATTESTATION),
        (Unmade::Unverified, BROWSER_ATTESTATION_UNVERIFIED),
        (Unmade::Synced, SYNCED_PASSKEY),
        (Unmade::UserNotVerified, USER_NOT_VERIFIED),
        (Unmade::NotTheConsole, NOT_THE_CONSOLE),
        (Unmade::NotEs256, NOT_ES256),
        (Unmade::NoMetadata, NO_METADATA),
        (Unmade::Unlisted(model()), MODEL_UNLISTED),
        (Unmade::NoAttachment(model()), NO_ATTACHMENT),
        (Unmade::Compromised(model()), MODEL_COMPROMISED),
        (Unmade::Untrusted(model()), UNTRUSTED_MODEL),
    ];
    for (why, wanted) in refused {
        let problem = unmade(&why);
        assert_eq!(problem.code, wanted, "{why:?}");
        let named = matches!(
            why,
            Unmade::Unlisted(_)
                | Unmade::NoAttachment(_)
                | Unmade::Compromised(_)
                | Unmade::Untrusted(_)
        );
        assert_eq!(problem.summary.contains(&model()), named, "{why:?}");
    }
    for (why, wanted) in [
        (Unread::NotMetadata, NOT_METADATA),
        (Unread::Unverified, METADATA_UNVERIFIED),
        (Unread::NotTheService, METADATA_UNVERIFIED),
        (Unread::Dated, METADATA_DATED),
    ] {
        assert_eq!(unread(why).code, wanted);
    }
}

#[tokio::test]
async fn a_machine_keeping_no_configuration_holds_no_metadata_and_imports_none() {
    let ctx = a_context().build();
    let Some(service) = Service::the_service() else {
        unreachable!("the service's chain is made")
    };
    assert!(matches!(held(&ctx), Ok(None)));
    assert!(matches!(metadata_kept(&ctx), Ok(None)));
    let offered = file(&service, &Registration::new(), 3, "FIDO_CERTIFIED");
    let imported = import_under(&ctx, &offered, &service.root).await;
    assert_eq!(
        code(imported),
        Some(crate::device_keys::run::refused::nowhere().code)
    );
}

#[tokio::test]
async fn an_import_whose_journal_cannot_be_written_keeps_nothing() {
    let (ctx, _) = a_machine("import-unjournaled");
    let Some(service) = Service::the_service() else {
        unreachable!("the service's chain is made")
    };
    let journal = crate::app::targets::layout(&ctx)
        .map(|paths| paths.journal())
        .unwrap_or_default();
    let _ = std::fs::remove_file(&journal);
    assert!(std::fs::create_dir_all(&journal).is_ok());
    let offered = file(&service, &Registration::new(), 3, "FIDO_CERTIFIED");
    assert!(import_under(&ctx, &offered, &service.root).await.is_err());
    assert!(matches!(held(&ctx), Ok(None)));
}

#[tokio::test]
async fn metadata_kept_that_does_not_read_is_refused_rather_than_read_as_none() {
    let (ctx, _) = a_machine("metadata-unreadable");
    let Some(service) = Service::the_service() else {
        unreachable!("the service's chain is made")
    };
    let Some(path) = metadata_at(&ctx) else {
        unreachable!("the machine keeps its configuration somewhere")
    };
    assert!(std::fs::write(&path, "not metadata").is_ok());
    assert!(held(&ctx).is_err());
    assert!(metadata_kept(&ctx).is_err());
    let offered = file(&service, &Registration::new(), 3, "FIDO_CERTIFIED");
    assert!(import_under(&ctx, &offered, &service.root).await.is_err());
    assert_eq!(
        std::fs::read_to_string(&path).ok().as_deref(),
        Some("not metadata")
    );
}

#[tokio::test]
async fn an_import_that_cannot_write_the_metadata_file_keeps_nothing() {
    let (ctx, _) = a_machine("metadata-unwritten");
    let Some(service) = Service::the_service() else {
        unreachable!("the service's chain is made")
    };
    let Some(path) = metadata_at(&ctx) else {
        unreachable!("the machine keeps its configuration somewhere")
    };
    let mut held_at = path.clone().into_os_string();
    held_at.push(".lock");
    assert!(std::fs::create_dir_all(&held_at).is_ok());
    let offered = file(&service, &Registration::new(), 3, "FIDO_CERTIFIED");
    let unwritten = crate::config::store::Failure::NotWritten {
        path,
        reason: String::new(),
    };
    assert_eq!(
        code(import_under(&ctx, &offered, &service.root).await),
        Some(crate::error::Diagnose::problem(&unwritten).code)
    );
    assert!(matches!(held(&ctx), Ok(None)));
}

/// What ends a phone's device key ends a browser's: a revoke by its name, a changed password and
/// a restore, each journaled and told with the keys it proved, which stay.
#[tokio::test]
async fn a_browsers_key_ends_by_name_with_the_password_and_by_a_restore_as_a_phones_does() {
    for way in ["name", "password", "restore"] {
        let (ctx, _, registration) = ready(&format!("browser-ends-by-{way}")).await;
        let (console, attestation) = (console(), sent(&registration));
        let registered = register(&ctx, "yubikey", browser(&attestation, &console)).await;
        assert!(registered.is_ok(), "{way}: {registered:?}");
        let operator = crate::keys::Minter::Operator;
        let proved = Some("yubikey");
        let minted =
            crate::keys::run::mint(&ctx, "ha", "read", "home-assistant", &operator, proved).await;
        assert!(minted.is_ok(), "{way}");

        let ended = match way {
            "name" => revoke(&ctx, "yubikey").await.map(drop),
            "password" => {
                password(&ctx, &lemonfiber_fixtures::passwords::another_password());
                swept(&ctx).await
            }
            _ => restored(&ctx, &config(&ctx)).await,
        };

        assert!(ended.is_ok(), "{way}: {ended:?}");
        assert!(kept(&ctx).active("yubikey").is_none(), "{way}");
        assert!(
            journaled(&ctx).contains(&Kind::DeviceKeyRevoked {
                name: "yubikey".to_owned()
            }),
            "{way}"
        );
        let outbox = crate::app::outbox::load(&ctx);
        assert!(
            outbox.history().iter().any(|alert| {
                alert.summary.contains("yubikey") && alert.meaning.contains("the keys ha")
            }),
            "{way}"
        );
        let keys = crate::keys::run::at(&ctx)
            .and_then(|path| crate::keys::Kept::at(&path).ok())
            .unwrap_or_default();
        assert_eq!(keys.proved_with("yubikey").len(), 1, "{way}");
    }
}
