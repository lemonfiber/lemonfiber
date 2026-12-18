//! The renderer provisioned with the generated dashboards and the datasource it reads the
//! store through: a key minted for it, kept only as its digest, and handed again only where
//! what it holds or where it reads has changed.

use lemonfiber_fixtures::rendering::Held;
use lemonfiber_fixtures::scratch::Scratch;
use lemonfiber_ports::service::{Dashboard, Handed, Panel};

use super::super::renderer::{self, Keyed, QUERY};
use crate::app::Ctx;
use crate::companion::served::{record, Served};
use crate::config::Settings;
use crate::platform::Environment;
use crate::ports::digest::sha256;

/// The port the web surface was served on in these cases.
const PORT: u16 = 8471;

fn dashboards(query: &str) -> Vec<Dashboard> {
    vec![Dashboard {
        name: "stack".to_owned(),
        title: "Stack".to_owned(),
        panels: vec![Panel {
            title: query.to_owned(),
            query: query.to_owned(),
        }],
    }]
}

/// A machine whose web surface was served encrypted on the network, where `served`.
fn machine(name: &str, served: bool) -> Ctx {
    let dir = Scratch::new(&format!("metrics-provisioning-{name}"));
    let path = dir.to_path_buf();
    if served {
        let _ = record(
            &path,
            Served {
                port: PORT,
                encrypted: true,
                network: true,
            },
        );
    }
    let mut ctx = crate::test_support::a_context()
        .environment(Environment::LinuxNative)
        .settings(Settings {
            companion: Some(path.clone()),
            ..Settings::default()
        })
        .holding(dir)
        .build();
    ctx.settings.env_file = Some(path.join(".env"));
    ctx
}

fn kept(ctx: &Ctx) -> Keyed {
    renderer::at(ctx)
        .and_then(|path| crate::settings::kept::read::<Keyed>(&path).ok())
        .unwrap_or_default()
}

#[tokio::test]
async fn the_renderer_is_handed_the_dashboards_and_a_key_kept_only_as_its_digest() {
    let ctx = machine("handed", true);
    let held = Held::default();
    let handed = renderer::provisioned(&ctx, &held, &dashboards("up"), false).await;
    assert_eq!(handed, Ok(Handed::Changed));

    let asked = held.asked();
    let [provisioned] = asked.as_slice() else {
        unreachable!("{}", asked.len())
    };
    let datasource = &provisioned.datasource;
    assert_eq!(
        datasource.address,
        format!("https://host.docker.internal:{PORT}{QUERY}")
    );
    assert_eq!(provisioned.dashboards, dashboards("up"));
    assert!(!provisioned.dry_run);
    let keyed = kept(&ctx);
    assert_eq!(keyed.key, Some(sha256(&datasource.key)));
    assert_eq!(keyed.address.as_deref(), Some(datasource.address.as_str()));
    assert_eq!(keyed.pin.as_deref(), Some(datasource.pin.as_str()));
    let written = renderer::at(&ctx)
        .and_then(|path| std::fs::read_to_string(path).ok())
        .unwrap_or_default();
    assert!(!written.contains(&datasource.key));
    assert!(!format!("{datasource:?}").contains(&datasource.key));
}

#[tokio::test]
async fn a_renderer_holding_the_dashboards_with_its_key_kept_is_left_alone_until_they_change() {
    let ctx = machine("unchanged", true);
    let held = Held::default();
    let _ = renderer::provisioned(&ctx, &held, &dashboards("up"), false).await;
    let first = kept(&ctx);

    let again = renderer::provisioned(&ctx, &held, &dashboards("up"), false).await;
    assert_eq!(again, Ok(Handed::Unchanged));
    assert_eq!(held.asked().len(), 1);
    assert_eq!(kept(&ctx), first);

    let changed = renderer::provisioned(&ctx, &held, &dashboards("rate(up[5m])"), false).await;
    assert_eq!(changed, Ok(Handed::Changed));
    assert_eq!(held.asked().len(), 2);
    assert_eq!(
        kept(&ctx).key,
        held.asked()
            .get(1)
            .map(|second| sha256(&second.datasource.key))
    );

    let whole = renderer::provisioned(&ctx, &held, &dashboards("rate(up[5m])"), true).await;
    assert_eq!(whole, Ok(Handed::Changed));
    assert_eq!(held.asked().len(), 3);
}

#[tokio::test]
async fn a_rehearsal_asks_what_provisioning_would_change_and_keeps_no_key() {
    let mut ctx = machine("rehearsed", true);
    ctx.dry_run = true;
    let held = Held::default();
    let handed = renderer::provisioned(&ctx, &held, &dashboards("up"), false).await;
    assert_eq!(handed, Ok(Handed::Changed));
    assert!(held.asked().iter().all(|asked| asked.dry_run));
    assert_eq!(kept(&ctx), Keyed::default());
}

#[tokio::test]
async fn a_renderer_is_handed_nothing_where_no_address_reaches_the_core() {
    let ctx = machine("unserved", false);
    let held = Held::default();
    let handed = renderer::provisioned(&ctx, &held, &dashboards("up"), false).await;
    assert!(handed.is_err());
    assert!(held.asked().is_empty());
    assert_eq!(kept(&ctx), Keyed::default());
}

#[tokio::test]
async fn a_renderer_is_handed_nothing_where_its_key_has_nowhere_to_be_kept_or_cannot_be_made() {
    let mut placeless = machine("placeless", true);
    placeless.settings.env_file = None;
    let random = std::sync::Arc::new(lemonfiber_fixtures::support::FixedRandom(None));
    let keyless = machine("keyless", true).with_random(random);
    let held = Held::default();

    let unplaced = renderer::provisioned(&placeless, &held, &dashboards("up"), true).await;
    let unminted = renderer::provisioned(&keyless, &held, &dashboards("up"), true).await;

    assert_eq!(unplaced, Err("there is nowhere to keep its key".to_owned()));
    assert_eq!(
        unminted,
        Err(crate::secret::NO_RANDOMNESS_FOR_PASSWORD.to_owned())
    );
    assert!(held.asked().is_empty());
    assert_eq!(kept(&keyless), Keyed::default());
}

#[tokio::test]
async fn a_renderer_refusing_to_say_what_it_holds_or_to_be_provisioned_keeps_the_key_it_had() {
    let ctx = machine("refusing", true);
    let _ = renderer::provisioned(&ctx, &Held::default(), &dashboards("up"), false).await;
    let first = kept(&ctx);
    let refusing = Held::refusing();

    let unasked = renderer::provisioned(&ctx, &refusing, &dashboards("up"), false).await;
    let unprovisioned = renderer::provisioned(&ctx, &refusing, &dashboards("up"), true).await;

    let refused = Err("the renderer answered unexpectedly: it refused".to_owned());
    assert_eq!(unasked, refused);
    assert_eq!(unprovisioned, refused);
    assert_eq!(refusing.asked().len(), 1);
    assert_eq!(kept(&ctx), first);
}

#[tokio::test]
async fn a_renderer_whose_key_cannot_be_recorded_is_said_not_to_be_provisioned() {
    let ctx = machine("unrecorded", true);
    let at = renderer::at(&ctx).unwrap_or_else(|| unreachable!());
    let _ = std::fs::create_dir_all(&at);
    let held = Held::default();

    let handed = renderer::provisioned(&ctx, &held, &dashboards("up"), false).await;

    assert!(handed.is_err(), "{handed:?}");
    assert_eq!(held.asked().len(), 1);
}
