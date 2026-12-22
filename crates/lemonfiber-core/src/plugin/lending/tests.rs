use std::sync::Arc;

use lemonfiber_contract::adapter::{KEY_FILE, UPSTREAM_FILE};
use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::serving::Serves;
use lemonfiber_ports::program::Unran;
use lemonfiber_ports::serving::Standing;

use super::{lent, Borrowing};
use crate::config::Settings;
use crate::test_support::context::a_context;
use crate::test_support::curators::TELEVISION;

/// The port the engine says the lent adapter is published on.
const PUBLISHED: u16 = 41_234;

/// A context whose engine serves as `serves` does and whose transport answers as `http`,
/// keeping its plugins' starting files beside an env file of its own.
fn lending(name: &str, serves: &Arc<Serves>, http: Arc<Fake>) -> crate::app::Ctx {
    let dir_scratch = lemonfiber_fixtures::scratch::Scratch::named(&format!("lending-{name}"));
    let dir = dir_scratch.to_path_buf();
    let mut ctx = a_context()
        .holding(dir_scratch)
        .settings(Settings {
            env_file: Some(dir.join(".env")),
            ..Settings::default()
        })
        .build();
    ctx.seams.serving = Arc::clone(serves) as Arc<dyn lemonfiber_ports::serving::Serving>;
    ctx.seams.http = http;
    ctx
}

/// Sonarr's plugin, and the adapter in front of it.
fn sonarr() -> (crate::plugin::Installed, crate::plugin::Placed) {
    let installed = TELEVISION
        .installed()
        .unwrap_or_else(|| unreachable!("no plugin"));
    let adapter = installed
        .services
        .iter()
        .find(|placed| placed.service == TELEVISION.adapter)
        .cloned()
        .unwrap_or_else(|| unreachable!("no adapter"));
    (installed, adapter)
}

/// What `adapter` of `installed` is lent with in these tests.
fn borrowing<'a>(
    installed: &'a crate::plugin::Installed,
    adapter: &'a crate::plugin::Placed,
) -> Borrowing<'a> {
    Borrowing {
        installed,
        adapter,
        upstream: "http://theirs:8990".to_owned(),
        reaching: vec!["theirs".to_owned()],
        credentials: vec![("api_key".to_owned(), "their-key".to_owned())],
    }
}

#[tokio::test]
async fn a_lent_adapter_is_pointed_at_their_service_with_their_key_alone_and_taken_away() {
    let serves = Arc::new(Serves::on(PUBLISHED));
    let ready = Fake::by_path(vec![(
        "/lemonfiber/adapter/v1/ready",
        Answer::reply(200, "true"),
    )]);
    let ctx = lending("lent", &serves, Arc::clone(&ready));
    let (installed, adapter) = sonarr();

    let lent = lent(&ctx, &borrowing(&installed, &adapter)).await;

    let Ok(lent) = lent else {
        unreachable!("the adapter was not lent: {:?}", lent.err());
    };
    let [asked] = serves.asked().try_into().unwrap_or_else(|_| unreachable!());
    assert_eq!(asked.command, vec!["--upstream", "http://theirs:8990"]);
    assert_eq!(asked.reaching, vec!["theirs"]);
    let held = asked
        .binds
        .first()
        .map(|bind| bind.source.clone())
        .unwrap_or_default();
    let upstream: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(held.join(UPSTREAM_FILE)).unwrap_or_default(),
    )
    .unwrap_or_default();
    assert_eq!(upstream, serde_json::json!({ "api_key": "their-key" }));
    let key = std::fs::read_to_string(held.join(KEY_FILE)).unwrap_or_default();
    assert!(!key.is_empty());
    let wrote = std::fs::metadata(held.join(KEY_FILE))
        .ok()
        .as_ref()
        .and_then(lemonfiber_platform::fs::owned)
        .map(|made| (made.uid, made.gid));
    let runs_as = wrote.map(crate::plugin::adapting::as_adapter);
    assert_eq!(wrote, runs_as, "the key is the lent adapter's to read");
    assert_eq!(
        asked.user,
        runs_as.map(|(uid, gid)| format!("{uid}:{gid}")),
        "a lent adapter runs as whoever its key is written for"
    );
    assert!(ready.requests().iter().any(|request| request
        .headers
        .contains(&("Authorization".to_owned(), format!("Bearer {key}")))));
    assert_eq!(lent.adapter.service(), TELEVISION.adapter);
    assert!(serves.removed().is_empty());

    lent.returned(&ctx).await;

    assert_eq!(serves.removed().len(), 1);
    assert!(!held.exists(), "its configuration was kept");
}

#[tokio::test]
async fn an_adapter_that_never_comes_ready_is_taken_away_and_said_why() {
    let serves = Arc::new(Serves::on(PUBLISHED).standing(Standing::Exited(1)));
    let ctx = lending("exited", &serves, Fake::silent());
    let (installed, adapter) = sonarr();

    let lent = lent(&ctx, &borrowing(&installed, &adapter)).await;

    assert!(
        lent.as_ref()
            .err()
            .is_some_and(|why| why.contains("exited 1")),
        "{:?}",
        lent.err()
    );
    assert_eq!(serves.removed().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn an_adapter_is_lent_only_once_it_answers_and_says_its_upstream_does() {
    let serves = Arc::new(Serves::on(PUBLISHED));
    let ready = Fake::by_path_in_turn(vec![(
        "/lemonfiber/adapter/v1/ready",
        vec![
            Answer::Silent,
            Answer::reply(200, "false"),
            Answer::reply(200, "true"),
        ],
    )]);
    let ctx = lending("settling", &serves, Arc::clone(&ready));
    let (installed, adapter) = sonarr();

    let lent = lent(&ctx, &borrowing(&installed, &adapter)).await;

    assert!(lent.is_ok(), "{:?}", lent.err());
    assert_eq!(ready.requests().len(), 3);
}

#[tokio::test(start_paused = true)]
async fn an_adapter_whose_upstream_never_answers_is_taken_away_and_said_why() {
    let serves = Arc::new(Serves::on(PUBLISHED));
    let unready = Fake::by_path(vec![(
        "/lemonfiber/adapter/v1/ready",
        Answer::reply(200, "false"),
    )]);
    let ctx = lending("unready", &serves, unready);
    let (installed, adapter) = sonarr();

    let lent = lent(&ctx, &borrowing(&installed, &adapter)).await;

    assert_eq!(
        lent.err().as_deref(),
        Some(
            format!(
                "it did not say its upstream answers within {} seconds: it last said its upstream \
                 does not answer yet",
                ctx.patience.as_secs()
            )
            .as_str()
        )
    );
    assert_eq!(serves.removed().len(), 1);
}

#[tokio::test]
async fn an_engine_that_serves_nothing_leaves_nothing_to_take_away() {
    let serves = Arc::new(Serves::refusing(Unran::Unreachable {
        reason: "no engine".to_owned(),
    }));
    let ctx = lending("refused", &serves, Fake::silent());
    let (installed, adapter) = sonarr();

    let lent = lent(&ctx, &borrowing(&installed, &adapter)).await;

    assert!(lent.is_err());
    assert!(serves.removed().is_empty());
}

#[tokio::test]
async fn nothing_is_lent_where_no_starting_files_are_kept() {
    let serves = Arc::new(Serves::on(PUBLISHED));
    let mut ctx = lending("unkept", &serves, Fake::silent());
    ctx.settings.env_file = None;
    let (installed, adapter) = sonarr();

    let lent = lent(&ctx, &borrowing(&installed, &adapter)).await;

    assert!(lent.is_err());
    assert!(serves.asked().is_empty());
}

#[cfg(unix)]
#[tokio::test]
async fn nothing_is_lent_where_its_starting_files_will_not_be_copied() {
    let serves = Arc::new(Serves::on(PUBLISHED));
    let ctx = lending("unkind", &serves, Fake::silent());
    let (installed, adapter) = sonarr();
    let starting = crate::app::plugins::kept::root(&ctx, &installed.plugin)
        .unwrap_or_default()
        .join(crate::project::entry::CONFIGURATION_TREE)
        .join(&adapter.service);
    let _ = std::fs::remove_dir_all(&starting);
    let _ = std::fs::create_dir_all(&starting);
    let _ = std::os::unix::fs::symlink("/etc/hosts", starting.join("linked"));

    let lent = lent(&ctx, &borrowing(&installed, &adapter)).await;

    assert!(
        lent.as_ref()
            .err()
            .is_some_and(|why| why.starts_with("linked is a link")),
        "{:?}",
        lent.err()
    );
    assert!(serves.asked().is_empty());
}

#[tokio::test]
async fn an_adapter_the_engine_publishes_no_port_for_is_taken_away_and_said_why() {
    let serves = Arc::new(Serves::up(lemonfiber_ports::serving::Served {
        container: "4f1c2d3e5a6b7c8d9e0f".to_owned(),
        network: "lemonfiber-lent".to_owned(),
        hostname: "4f1c2d3e5a6b".to_owned(),
        addresses: Vec::new(),
        machine: Vec::new(),
        port: None,
        contract: None,
    }));
    let ctx = lending("portless", &serves, Fake::silent());
    let (installed, adapter) = sonarr();

    let lent = lent(&ctx, &borrowing(&installed, &adapter)).await;

    assert!(
        lent.as_ref()
            .err()
            .is_some_and(|why| why.ends_with("publishes no port, so nothing can ask it")),
        "{:?}",
        lent.err()
    );
    assert_eq!(serves.removed().len(), 1);
}

#[tokio::test]
async fn nothing_is_lent_where_no_key_can_be_made_for_it() {
    let serves = Arc::new(Serves::on(PUBLISHED));
    let ctx = lending("keyless", &serves, Fake::silent())
        .with_random(Arc::new(lemonfiber_fixtures::support::FixedRandom(None)));
    let (installed, adapter) = sonarr();

    let lent = lent(&ctx, &borrowing(&installed, &adapter)).await;

    assert_eq!(
        lent.err().as_deref(),
        Some(crate::secret::NO_RANDOMNESS_FOR_PASSWORD)
    );
    assert!(serves.asked().is_empty());
}

/// Sonarr's plugin as the bundle pins it, with its curator standing in for a mirror it
/// reaches and its adapter told the mirror's address in `MIRROR_URL` while it is recorded,
/// and that adapter.
fn told() -> Option<(crate::plugin::Installed, crate::plugin::Placed)> {
    let copy = lemonfiber_bundled::PINNED
        .iter()
        .find(|one| one.first_party.plugin == TELEVISION.plugin)?
        .copy
        .replacen(
            "[[service]]\nid          = \"sonarr\"\n",
            "[[service]]\nid          = \"sonarr\"\nstand_ins   = { \"mirror.sonarr.tv\" = \"mirror.json\" }\n",
            1,
        )
        .replacen(
            "fronts      = \"sonarr\"\n",
            "fronts      = \"sonarr\"\nstand_in_env = { MIRROR_URL = \"mirror.sonarr.tv\" }\n",
            1,
        );
    let manifest = lemonfiber_plugin::Manifest::from_toml(&copy).ok()?;
    let (bundled, _) = sonarr();
    let mut installed = crate::plugin::Installed::of(&manifest);
    installed.manifest = bundled.manifest;
    installed.tree = bundled.tree;
    let adapter = installed
        .services
        .iter()
        .find(|placed| placed.service == TELEVISION.adapter)
        .cloned()?;
    Some((installed, adapter))
}

#[tokio::test]
async fn a_lent_adapter_is_told_no_stand_in_s_address_its_manifest_names() {
    let serves = Arc::new(Serves::on(PUBLISHED));
    let ready = Fake::by_path(vec![(
        "/lemonfiber/adapter/v1/ready",
        Answer::reply(200, "true"),
    )]);
    let ctx = lending("told", &serves, ready);
    let told = told();
    assert!(
        told.is_some(),
        "the bundle's Sonarr reads with what it is told"
    );
    let Some((installed, adapter)) = told else {
        return;
    };
    assert_eq!(Some(&adapter), Some(&sonarr().1));

    let lent = lent(&ctx, &borrowing(&installed, &adapter)).await;

    assert!(lent.is_ok(), "{:?}", lent.as_ref().err());
    let asked = serves.asked();
    assert_eq!(asked.len(), 1);
    assert!(
        asked
            .iter()
            .all(|served| !served.env.iter().any(|one| one.starts_with("MIRROR_URL="))),
        "{asked:?}"
    );
    if let Ok(lent) = lent {
        lent.returned(&ctx).await;
    }
}

/// Sonarr's plugin as the bundle pins it, its curator and its adapter each started over a
/// recorded file in their recordings alone, and that adapter.
fn recording_over() -> Option<(crate::plugin::Installed, crate::plugin::Placed)> {
    let copy = lemonfiber_bundled::PINNED
        .iter()
        .find(|one| one.first_party.plugin == TELEVISION.plugin)?
        .copy
        .replacen(
            "[[service]]\nid          = \"sonarr\"\n",
            "[[service]]\nid          = \"sonarr\"\nrecorded_files = { \"prefs.xml\" = \"recording/prefs.xml\" }\n",
            1,
        )
        .replacen(
            "fronts      = \"sonarr\"\n",
            "fronts      = \"sonarr\"\nrecorded_files = { \"adapter.xml\" = \"recording/adapter.xml\" }\n",
            1,
        );
    let manifest = lemonfiber_plugin::Manifest::from_toml(&copy).ok()?;
    let declared = manifest
        .services
        .iter()
        .filter(|service| !service.recorded_files.is_empty())
        .count();
    let (bundled, _) = sonarr();
    let mut installed = crate::plugin::Installed::of(&manifest);
    installed.manifest = bundled.manifest;
    installed.tree = bundled.tree;
    let adapter = installed
        .services
        .iter()
        .find(|placed| placed.service == TELEVISION.adapter)
        .cloned()?;
    (declared == 2).then_some((installed, adapter))
}

#[tokio::test]
async fn a_lent_adapter_is_started_over_no_file_its_manifest_records_it_over() {
    let serves = Arc::new(Serves::on(PUBLISHED));
    let ready = Fake::by_path(vec![(
        "/lemonfiber/adapter/v1/ready",
        Answer::reply(200, "true"),
    )]);
    let ctx = lending("recorded", &serves, ready);
    let recording = recording_over();
    assert!(
        recording.is_some(),
        "the bundle's Sonarr reads with the files it is recorded over"
    );
    let Some((installed, adapter)) = recording else {
        return;
    };
    assert_eq!(Some(&adapter), Some(&sonarr().1));

    let lent = lent(&ctx, &borrowing(&installed, &adapter)).await;

    assert!(lent.is_ok(), "{:?}", lent.as_ref().err());
    assert_eq!(serves.asked().len(), 1);
    assert!(
        serves
            .mounted()
            .iter()
            .all(|(path, _)| !path.ends_with("prefs.xml") && !path.ends_with("adapter.xml")),
        "{:?}",
        serves.mounted()
    );
    if let Ok(lent) = lent {
        lent.returned(&ctx).await;
    }
}

#[tokio::test]
async fn a_lent_adapter_is_started_over_no_file_that_replaces_a_starting_file_in_its_recordings() {
    let serves = Arc::new(Serves::on(PUBLISHED));
    let ready = Fake::by_path(vec![(
        "/lemonfiber/adapter/v1/ready",
        Answer::reply(200, "true"),
    )]);
    let ctx = lending("replaced", &serves, ready);
    let (installed, adapter) = sonarr();
    let kept = crate::app::plugins::kept::root(&ctx, &installed.plugin).unwrap_or_default();
    assert!(kept.is_absolute(), "{}", kept.display());
    let manifest = lemonfiber_bundled::PINNED
        .iter()
        .find(|one| one.first_party.plugin == TELEVISION.plugin)
        .map(|one| {
            one.copy.replacen(
                "fronts      = \"sonarr\"\n",
                "fronts      = \"sonarr\"\nrecorded_replacements = { \"told.toml\" = \"recording/told.toml\" }\n",
                1,
            )
        })
        .unwrap_or_default();
    assert!(
        lemonfiber_plugin::Manifest::from_toml(&manifest).is_ok_and(|read| read
            .services
            .iter()
            .any(|service| !service.recorded_replacements.is_empty())),
        "the bundle's Sonarr reads with the file its adapter is recorded over"
    );
    for (path, text) in [
        (lemonfiber_bundle::MANIFEST.to_owned(), manifest.as_str()),
        (format!("config/{}/told.toml", adapter.service), "shipped"),
        ("recording/told.toml".to_owned(), "recorded"),
    ] {
        let file = kept.join(path);
        let _ = file.parent().map(std::fs::create_dir_all);
        let _ = std::fs::write(file, text);
    }

    let lent = lent(&ctx, &borrowing(&installed, &adapter)).await;

    assert!(lent.is_ok(), "{:?}", lent.as_ref().err());
    let laid: Vec<Vec<u8>> = serves
        .mounted()
        .into_iter()
        .filter(|(path, _)| path.ends_with("/told.toml"))
        .map(|(_, bytes)| bytes)
        .collect();
    assert_eq!(laid, vec![b"shipped".to_vec()]);
    if let Ok(lent) = lent {
        lent.returned(&ctx).await;
    }
}
