use super::{elsewhere, reached};
use crate::config;
use crate::credential::{Reach, Rotation, Settled, CATALOGUE};

/// Where a rehearsed rotation says the value lives and what would still be owed
/// after it — or nothing where the rotation was not a rehearsal at all.
///
/// Read into a pair rather than matched with a diverging arm: this crate denies
/// `panic!` everywhere, tests included, and a `let … else` needs one. One reader
/// rather than one per test, so the arm that answers for every other outcome is
/// written once and is driven by the test below that asks it about one.
fn rehearsed(rotation: &Rotation) -> Option<(String, Vec<String>)> {
    match &rotation.settled {
        Settled::Rehearsed {
            location,
            afterwards,
            ..
        } => Some((location.clone(), afterwards.clone())),
        _ => None,
    }
}

#[test]
fn the_usenet_client_is_never_said_to_hold_a_password_nothing_handed_it() {
    let consumers = reached(config::PROVIDER_PASS_KEY);

    assert!(
        matches!(consumers.as_slice(), [client, check]
            if matches!(&client.reach, Reach::Pending { detail } if detail.contains("config set USENET_PASS"))
                && check.reach == Reach::Updated),
        "{consumers:?}"
    );
}

#[test]
fn the_tunnel_key_waits_on_the_restart_that_makes_its_container_again() {
    let waiting: Vec<Reach> = reached(crate::credential::VPN_PRIVATE_KEY)
        .into_iter()
        .map(|one| one.reach)
        .collect();

    assert_eq!(
        waiting,
        [Reach::Pending {
            detail: "lemonfiber restart torrent".to_owned()
        }]
    );
}

/// A key the catalogue does not declare has no consumers to report, rather than
/// a made-up list.
#[test]
fn a_setting_the_catalogue_does_not_declare_reports_no_consumers() {
    assert!(reached("SONARR_API_KEY").is_empty());
}

/// Every credential this cannot replace itself says where a replacement comes
/// from, by name. The media server's administrator password is left out because it is
/// the one this *does* replace, so it never reaches this sentence.
#[test]
fn every_credential_this_cannot_replace_says_where_a_replacement_would_come_from() {
    let asked: Vec<&str> = CATALOGUE
        .iter()
        .map(|entry| entry.setting)
        .filter(|setting| *setting != config::IDENTITY_SOURCE_ADMIN_PASSWORD_KEY)
        .collect();

    assert_eq!(asked.len(), 3, "{asked:?}");
    for setting in asked {
        let said = elsewhere(setting);
        assert!(said.contains("still in force"), "{setting}: {said}");
        assert!(!said.contains("wherever"), "{setting}: {said}");
    }
}

/// A rehearsal names where the value lives and what is still owed after, and puts
/// no value of any kind on the report.
#[test]
fn what_a_rehearsed_rotation_reports_is_a_place_and_a_list_of_steps() {
    let held = crate::credential::Held {
        name: "VPN private key".to_owned(),
        setting: crate::credential::VPN_PRIVATE_KEY.to_owned(),
        consumers: Vec::new(),
        location: "the environment file".to_owned(),
        origin: crate::credential::Origin::Lemonfiber,
        from: crate::origin::Origin::Bundled,
        state: crate::credential::State::Active,
        fingerprint: None,
        advisory: None,
    };
    let said = super::would_rotate(&held, super::ADMINISTERING);

    assert!(said.kept_the_existing(), "nothing was replaced");
    assert!(said.rehearsed(), "and it is not a rotation that failed");
    assert!(
        said.consumers.is_empty(),
        "nothing was reached, so no consumer moved"
    );
    let settled = rehearsed(&said);
    assert_eq!(
        settled.as_ref().map(|(location, _)| location.as_str()),
        Some("the environment file")
    );
    assert!(
        settled.is_some_and(|(_, afterwards)| afterwards
            .iter()
            .any(|step| step.contains("lemonfiber restart torrent"))),
        "the consumers that need a further command are named"
    );
}

/// A rehearsal owes nothing for a consumer a rotation reaches by itself: of the indexer
/// key's, lemonfiber's own check reads the new key as it is, and only the aggregator, handed
/// the key by a `config set`, is left as a step after.
#[test]
fn a_rehearsal_leaves_out_every_consumer_a_rotation_reaches_by_itself() {
    let held = crate::credential::Held {
        name: "Indexer API key".to_owned(),
        setting: config::INDEXER_APIKEY_KEY.to_owned(),
        consumers: Vec::new(),
        location: "the environment file".to_owned(),
        origin: crate::credential::Origin::Operator,
        from: crate::origin::Origin::Bundled,
        state: crate::credential::State::Active,
        fingerprint: None,
        advisory: None,
    };
    let said = super::would_rotate(&held, super::ADMINISTERING);

    assert_eq!(
        rehearsed(&said).map(|(_, afterwards)| afterwards),
        Some(vec![
            "the indexer aggregator, which searches the indexer on the stack's behalf — \
             lemonfiber config set INDEXER_APIKEY"
                .to_owned()
        ])
    );
}

#[test]
fn a_setting_nothing_knows_still_gets_an_answer_rather_than_nothing() {
    let said = elsewhere("SOMETHING_ELSE");

    assert!(
        said.contains("wherever this credential was issued"),
        "{said}"
    );
}

/// A rotation that was not a rehearsal is not read as one.
///
/// The distinction is the whole of what a surface prints from: a rehearsal says
/// where the value lives and what would be owed afterwards, and a rotation that was
/// stopped says what stopped it. Reading a stopped one as a rehearsal would print a
/// place and a list of steps for a replacement that was refused — which is the
/// sentence an operator acts on, telling them to go and finish something nothing
/// started.
#[test]
fn a_rotation_that_was_stopped_is_not_read_as_one_that_was_rehearsed() {
    let stopped = Rotation::stopped(
        "Media server administrator password",
        Settled::Refused {
            detail: "the server refused the password lemonfiber holds".into(),
        },
    );

    assert_eq!(rehearsed(&stopped), None);
    assert!(
        !stopped.rehearsed(),
        "a refusal answered to the question a rehearsal answers"
    );
}

/// The stack's administrator password is not rotated against a plugin's server: where a
/// plugin's media server fills the identity source, its password is kept under a setting
/// of its own, so the stack's names no server, and nothing is asked of any.
#[tokio::test]
async fn the_stacks_administrator_password_is_not_rotated_against_a_plugins_server() {
    let mut placed = crate::test_support::a_placed("emby", &["identity.source"], Some(8920));
    placed.tag = "4.9.1".to_owned();
    let installed = [crate::test_support::an_installed(
        "emby-server",
        vec![placed],
    )];
    let chosen = crate::wiring::Chosen::read(Some("identity.source=emby"));
    let fillers = crate::test_support::stack()
        .manifest()
        .map(|manifest| crate::wiring::Fillers::of(&manifest, &installed, &chosen, None))
        .unwrap_or_default();
    let held = crate::credential::Held {
        name: "Media server administrator password".to_owned(),
        setting: config::IDENTITY_SOURCE_ADMIN_PASSWORD_KEY.to_owned(),
        consumers: Vec::new(),
        location: "the settings file".to_owned(),
        origin: crate::credential::Origin::Lemonfiber,
        from: crate::origin::Origin::Bundled,
        state: crate::credential::State::Active,
        fingerprint: None,
        advisory: None,
    };
    let http = lemonfiber_fixtures::http::Fake::always(lemonfiber_fixtures::http::Answer::reply(
        200, "{}",
    ));
    // The plugin's server holds a password lemonfiber recorded for it, so a rotation that
    // took it for the stack's would have something to sign in with.
    let env = crate::test_support::env_without_password("rotate-plugin-server");
    assert!(crate::config::store::set(
        &env,
        "PLUGIN_EMBY__SERVER_EMBY_ADMIN_PASSWORD",
        &format!("{}{}", "7777ffff", "8888aaaa9999"),
    )
    .is_ok());
    let ctx = crate::test_support::a_context()
        .settings(config::Settings {
            env_file: Some(env.to_path_buf()),
            ..config::Settings::default()
        })
        .build()
        .with_http(http.clone());

    let rotation = super::administrator(&ctx, &held, &fillers).await;

    assert!(
        matches!(&rotation.settled, Settled::Unproven { detail } if detail == super::NO_ADMINISTRATOR_HELD),
        "{:?}",
        rotation.settled
    );
    assert!(http.requests().is_empty(), "{:?}", http.requests());
}

/// A contracted media server that cannot be asked over its contracts is asked nothing,
/// and the password in force stays as it was.
#[tokio::test]
async fn a_contracted_server_unanswered_over_its_contracts_is_not_rotated() {
    let installed = [crate::test_support::a_contracted_media_server(Some(
        "upstream",
    ))];
    let chosen = crate::wiring::Chosen::read(Some("identity.source=media-adapter"));
    let fillers = crate::test_support::stack()
        .manifest()
        .map(|manifest| crate::wiring::Fillers::of(&manifest, &installed, &chosen, None))
        .unwrap_or_default();
    let http = lemonfiber_fixtures::http::Fake::always(lemonfiber_fixtures::http::Answer::reply(
        200, "{}",
    ));
    let env = crate::test_support::env_without_password("rotate-contracted-server");
    let ctx = crate::test_support::a_context()
        .settings(config::Settings {
            env_file: Some(env.to_path_buf()),
            ..config::Settings::default()
        })
        .build()
        .with_http(http.clone());
    let server = crate::app::targets::MediaServer::of(&fillers);

    let refused = match server.as_ref() {
        Some(server) => super::replace_admin_password(&ctx, server, false)
            .await
            .err(),
        None => None,
    };

    assert!(matches!(
        &refused,
        Some(super::Replacing::Unproven(detail)) if detail == super::replacing::UNASKED_OVER_ITS_CONTRACTS
    ));
    assert!(http.requests().is_empty(), "{:?}", http.requests());
}

/// What a rotation over the contract came to: its outcome, the password recorded under
/// the server's setting, the credential handed to the adapter, and what it was asked.
struct OverItsContract {
    rotated: Result<super::Replaced, super::Replacing>,
    recorded: String,
    pending: String,
    handed: std::collections::BTreeMap<String, String>,
    sent: Vec<Option<String>>,
}

/// Rotate a contracted media server's administrator password over its contract, with
/// the file its adapter reads its upstream's credential from writable or not.
async fn rotated_over_its_contract(
    name: &str,
    rehearsing: bool,
    writable: bool,
) -> OverItsContract {
    rotated_answering(
        name,
        rehearsing,
        writable,
        lemonfiber_fixtures::http::Answer::reply(200, "null"),
    )
    .await
}

/// The same, with the adapter answering the replacement with `answer`.
async fn rotated_answering(
    name: &str,
    rehearsing: bool,
    writable: bool,
    answer: lemonfiber_fixtures::http::Answer,
) -> OverItsContract {
    use crate::test_support::{a_contracted_media_server, contracted_context, MEDIA_ADAPTER};
    use lemonfiber_fixtures::http::Fake;

    let env = crate::test_support::env_without_password(name);
    let project = env
        .parent()
        .unwrap_or(std::path::Path::new("."))
        .join("stack");
    let asking = Fake::by_path(vec![("identity.source/v1/replace_admin_password", answer)]);
    let ctx = contracted_context(&project, MEDIA_ADAPTER, true)
        .settings(config::Settings {
            env_file: Some(env.to_path_buf()),
            stack_dir: Some(project.clone()),
            ..config::Settings::default()
        })
        .holding(env)
        .build()
        .with_http(asking.clone());
    let fillers = crate::test_support::stack()
        .manifest()
        .map(|manifest| {
            crate::wiring::Fillers::of(
                &manifest,
                &[a_contracted_media_server(Some("upstream"))],
                &crate::wiring::Chosen::read(Some("identity.source=media-adapter")),
                Some(&project),
            )
        })
        .unwrap_or_default();
    let server = crate::app::targets::MediaServer::of(&fillers);
    let upstream = crate::app::targets::service_config_dir(&project, MEDIA_ADAPTER)
        .join(lemonfiber_contract::adapter::UPSTREAM_FILE);
    if !writable {
        let _ = std::fs::create_dir_all(&upstream);
    }

    let rotated = match server.as_ref() {
        Some(server) => super::replace_admin_password(&ctx, server, rehearsing).await,
        None => Err(super::Replacing::Refused),
    };
    let recorded = server
        .as_ref()
        .and_then(|server| crate::app::targets::recorded_secret(&ctx, &server.setting))
        .unwrap_or_default();
    let pending = server
        .as_ref()
        .and_then(|server| {
            crate::app::targets::recorded_secret(
                &ctx,
                &crate::app::credentials::pending::pending(&server.setting),
            )
        })
        .unwrap_or_default();
    let handed = std::fs::read(&upstream)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default();
    let sent = asking
        .requests()
        .into_iter()
        .filter(|asked| asked.url.ends_with("/replace_admin_password"))
        .map(|asked| asked.body)
        .collect();
    OverItsContract {
        rotated,
        recorded,
        pending,
        handed,
        sent,
    }
}

/// A contracted media server's administrator's password rotates over its contract: the
/// adapter is handed the replacement alone, and once it answers that the server took it
/// the replacement is recorded under the server's setting and written where the adapter
/// reads its upstream's credential.
#[tokio::test]
async fn a_contracted_servers_administrator_password_rotates_over_its_contract() {
    let over = rotated_over_its_contract("rotate-over-contract", false, true).await;

    assert!(matches!(over.rotated, Ok(super::Replaced::Done)));
    assert!(!over.recorded.is_empty());
    assert_eq!(
        over.handed
            .get(lemonfiber_contract::adapter::UPSTREAM_PASSWORD)
            .map(String::as_str),
        Some(over.recorded.as_str())
    );
    assert_eq!(
        over.sent,
        vec![Some(crate::test_support::json(
            &serde_json::json!({ "replacement": over.recorded })
        ))]
    );
}

/// A rehearsed rotation over the contract mints nothing, asks the adapter nothing and
/// hands it nothing.
#[tokio::test]
async fn a_rehearsed_rotation_over_the_contract_asks_nothing() {
    let over = rotated_over_its_contract("rehearse-over-contract", true, true).await;

    assert!(matches!(over.rotated, Ok(super::Replaced::Rehearsed)));
    assert!(over.recorded.is_empty());
    assert!(over.handed.is_empty());
    assert!(over.sent.is_empty(), "{:?}", over.sent);
}

/// Where the server took the replacement but its adapter's credential file cannot be
/// written, the replacement stays recorded and the rotation says it was not handed on.
#[tokio::test]
async fn a_replacement_the_adapter_cannot_be_handed_is_kept_and_said() {
    let over = rotated_over_its_contract("unhanded-over-contract", false, false).await;

    assert!(matches!(&over.rotated, Err(super::Replacing::Unkept(detail)) if !detail.is_empty()));
    assert!(!over.recorded.is_empty());
    assert!(over.handed.is_empty());
    assert_eq!(over.sent.len(), 1);
}

/// A server that will not take the replacement for want of authority leaves the password
/// in force as it was, forgets the replacement and hands its adapter nothing.
#[tokio::test]
async fn a_replacement_the_adapter_refuses_leaves_the_password_in_force() {
    let over = rotated_answering(
        "refused-over-contract",
        false,
        true,
        crate::test_support::media::refused(lemonfiber_contract::wire::Kind::Unauthorised),
    )
    .await;

    assert!(matches!(over.rotated, Err(super::Replacing::Refused)));
    assert!(over.recorded.is_empty(), "the password in force moved");
    assert!(over.pending.is_empty(), "a refused replacement was kept");
    assert!(over.handed.is_empty());
    assert_eq!(over.sent.len(), 1);
}

/// An account that is locked or switched off says nothing of the password. A server may have taken
/// the replacement before it said so, and nobody else knows that one, so both stay on record.
#[tokio::test]
async fn a_replacement_a_closed_account_said_nothing_of_is_kept_beside_the_one_before() {
    let over = rotated_answering(
        "closed-over-contract",
        false,
        true,
        crate::test_support::media::closed("Switch it on under Users"),
    )
    .await;

    assert!(matches!(
        &over.rotated,
        Err(super::Replacing::Closed(said))
            if said.contains("switched off") && said.contains("Switch it on under Users")
    ));
    assert!(over.recorded.is_empty(), "the password in force moved");
    assert!(
        !over.pending.is_empty(),
        "the only copy of a password that may be in force was thrown away"
    );
    assert!(over.handed.is_empty());
    assert_eq!(over.sent.len(), 1);
}

/// A server that could not say whether it took the replacement leaves the password in
/// force as it was and keeps the replacement it was sent under the pending setting,
/// which is written before the adapter is asked.
#[tokio::test]
async fn a_replacement_the_adapter_cannot_settle_is_kept_pending_as_it_was_sent() {
    let over = rotated_answering(
        "unsettled-over-contract",
        false,
        true,
        crate::test_support::media::unavailable(),
    )
    .await;

    assert!(
        matches!(
            &over.rotated,
            Err(super::Replacing::NotKnown(said))
                if said.contains("not known") && said.contains("keeps both")
        ),
        "an answer that never came says nothing of which password is in force"
    );
    assert!(over.recorded.is_empty(), "the password in force moved");
    assert!(!over.pending.is_empty());
    assert_eq!(
        over.sent,
        vec![Some(crate::test_support::json(
            &serde_json::json!({ "replacement": over.pending })
        ))]
    );
    assert!(over.handed.is_empty());
}

#[test]
fn the_usenet_password_is_recorded_where_it_is_also_handed_to_every_client() {
    let said = super::elsewhere(config::PROVIDER_PASS_KEY);

    assert!(said.contains("lemonfiber config set USENET_PASS"), "{said}");
    assert!(said.contains("sets it on every Usenet client"), "{said}");
}

#[test]
fn the_indexer_aggregator_is_never_said_to_hold_a_key_nothing_handed_it() {
    let consumers = reached(config::INDEXER_APIKEY_KEY);

    assert!(
        matches!(consumers.as_slice(), [aggregator, check]
            if matches!(&aggregator.reach, Reach::Pending { detail } if detail.contains("config set INDEXER_APIKEY"))
                && check.reach == Reach::Updated),
        "{consumers:?}"
    );
}

#[test]
fn the_indexer_key_is_recorded_where_it_is_also_handed_to_the_aggregator() {
    let said = super::elsewhere(config::INDEXER_APIKEY_KEY);

    assert!(
        said.contains("lemonfiber config set INDEXER_APIKEY"),
        "{said}"
    );
    assert!(
        said.contains("hands it to the indexer aggregator"),
        "{said}"
    );
}
