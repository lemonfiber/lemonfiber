use super::{dropped, taken, unkeyed, wanting};
use crate::app::Ctx;
use crate::automations::metrics_query;
use crate::config::paths::{METRICS_RENDERER, NOTIFY_EVENTS};
use crate::notify::events::{minted, Keyed};
use crate::plugin::Installed;
use crate::ports::digest::sha256;
use crate::test_support::letting::{a_renderer, RENDERER_ADAPTER};
use crate::test_support::{a_context, a_placed, an_installed};

/// The renderer's key.
const DRAWING: &str = "a-key-minted-for-the-renderer-alone";

/// A service of another plugin that tells the core what happened.
const CURATOR: &str = "sonarr-adapter";

/// The plugin that brings [`CURATOR`], speaking `speaks`.
fn a_curator(speaks: &[&str]) -> Installed {
    let mut adapter = a_placed(CURATOR, &[], Some(8080));
    adapter.speaks = speaks.iter().map(|one| (*one).to_owned()).collect();
    an_installed("sonarr", vec![a_placed("sonarr", &[], None), adapter])
}

/// A machine that made the curator and the renderer a key each.
fn machine(name: &str) -> Ctx {
    let dir = lemonfiber_fixtures::scratch::Scratch::new(name);
    let env = dir.join(".env");
    let drawn = serde_json::json!({
        "schema": 1,
        "written_by": "0.1.0",
        "key": sha256(DRAWING),
        "of": RENDERER_ADAPTER,
    });
    assert!(std::fs::write(dir.join(METRICS_RENDERER), drawn.to_string()).is_ok());
    let mut ctx = a_context().holding(dir).build();
    ctx.settings.env_file = Some(env);
    assert!(minted(&ctx, CURATOR).is_ok());
    ctx
}

/// Whether the curator's key works, and whether the renderer's does.
fn working(ctx: &Ctx) -> (bool, bool) {
    let told = crate::app::targets::beside_env(ctx, NOTIFY_EVENTS)
        .and_then(|at| crate::settings::kept::read::<Keyed>(&at).ok())
        .is_some_and(|kept| kept.keys.contains_key(CURATOR));
    (told, metrics_query::holds(ctx, DRAWING))
}

#[test]
fn each_plugin_that_goes_takes_its_own_key_and_no_other() {
    let ctx = machine("keys-dropped-renderer");
    assert_eq!(working(&ctx), (true, true));
    assert!(dropped(&ctx, &a_renderer(), None).is_ok());
    assert_eq!(working(&ctx), (true, false));

    let ctx = machine("keys-dropped-curator");
    let curator = a_curator(&["library.curate@1"]);
    assert!(dropped(&ctx, &curator, None).is_ok());
    assert_eq!(working(&ctx), (false, true));
}

#[test]
fn a_service_that_stays_keeps_its_key_for_as_long_as_it_asks_for_one() {
    let ctx = machine("keys-dropped-updated");
    let was = a_curator(&["library.curate@1"]);

    assert!(dropped(&ctx, &was, Some(&a_curator(&["library.curate@1.4"]))).is_ok());
    assert_eq!(working(&ctx), (true, true));

    assert!(dropped(&ctx, &was, Some(&a_curator(&[]))).is_ok());
    assert_eq!(working(&ctx), (false, true));
}

#[test]
fn a_key_that_cannot_be_taken_away_is_named_and_costs_no_other_plugin_its_removal() {
    let ctx = machine("keys-dropped-unread");
    let at = crate::app::targets::beside_env(&ctx, NOTIFY_EVENTS).unwrap_or_default();
    assert!(std::fs::write(&at, "{").is_ok());
    let mut both = a_curator(&["library.curate@1"]);
    both.services.extend(a_renderer().services);

    let refused = dropped(&ctx, &both, None).err();

    assert!(
        refused.as_ref().is_some_and(|problem| {
            problem.meaning.contains(CURATOR)
                && problem.meaning.contains("may still open")
                && !problem.meaning.contains(RENDERER_ADAPTER)
        }),
        "{refused:?}"
    );
    assert_eq!(
        working(&ctx),
        (false, false),
        "the key that could be taken away was left"
    );
    assert!(dropped(&ctx, &a_renderer(), None).is_ok());
    assert!(dropped(&ctx, &a_curator(&[]), None).is_ok());
}

#[test]
fn a_key_that_went_beside_one_that_would_not_is_said_with_what_makes_another() {
    let ctx = machine("keys-taken-in-part");
    let at = crate::app::targets::beside_env(&ctx, NOTIFY_EVENTS).unwrap_or_default();
    assert!(std::fs::write(&at, "{").is_ok());
    let mut both = a_curator(&["library.curate@1"]);
    both.services.extend(a_renderer().services);

    let refused = taken(&ctx, &both).err();

    let said = refused.and_then(|one| one.detail).unwrap_or_default();
    assert!(
        said.contains(&format!("{RENDERER_ADAPTER}: it holds no key"))
            && said.contains("lemonfiber seed makes it one")
            && !said.contains(CURATOR),
        "{said}"
    );
}

#[test]
fn a_service_put_back_without_its_key_is_said_to_need_a_seed_unless_it_is_not_managed() {
    let mut ctx = machine("keys-wanting");
    let was = a_curator(&["library.curate@1"]);
    assert!(wanting(&ctx, &was).is_empty());
    assert!(dropped(&ctx, &was, None).is_ok());

    let noted = wanting(&ctx, &was);
    assert!(
        matches!(noted.as_slice(), [one] if one.target == CURATOR
            && one.because.why().contains("lemonfiber seed makes it one")),
        "{noted:?}"
    );

    crate::test_support::letting::recorded(&ctx, was.clone());
    ctx.settings.unmanaged = vec![(CURATOR.to_owned(), "by hand".to_owned())];
    let noted = wanting(&ctx, &was);
    assert!(
        matches!(noted.as_slice(), [one] if one.because.why().contains("makes it none")),
        "{noted:?}"
    );
    assert!(wanting(&ctx, &a_curator(&[])).is_empty());
}

#[test]
fn a_service_put_back_that_waits_to_be_let_through_is_said_to_need_that() {
    let ctx = machine("keys-wanting-fenced");
    let fenced = a_renderer();
    crate::test_support::letting::recorded(&ctx, fenced.clone());
    assert!(dropped(&ctx, &fenced, None).is_ok());

    let noted = wanting(&ctx, &fenced);

    assert!(
        matches!(noted.as_slice(), [one] if one.target == RENDERER_ADAPTER
            && one.because.why().contains("lemonfiber credentials grant charts core")
            && !one.because.why().contains("seed")),
        "{noted:?}"
    );
}

#[test]
fn a_service_put_back_whose_keys_cannot_be_read_is_said_so_with_why() {
    let ctx = machine("keys-wanting-unread");
    let at = crate::app::targets::beside_env(&ctx, NOTIFY_EVENTS).unwrap_or_default();
    assert!(std::fs::write(&at, "{").is_ok());

    let noted = wanting(&ctx, &a_curator(&["library.curate@1"]));

    assert!(
        matches!(noted.as_slice(), [one] if one.because.why().contains("could not be read")
            && one.because.why().contains(NOTIFY_EVENTS)
            && !one.because.why().contains("seed")),
        "{noted:?}"
    );
}

/// Where the record of what is installed cannot be read, each service that is without a key is
/// named all the same, with why what makes it one is not known.
#[test]
fn a_service_without_its_key_is_named_where_the_record_cannot_be_read() {
    let ctx = machine("keys-record-unread");
    let curator = a_curator(&["library.curate@1"]);
    assert!(dropped(&ctx, &curator, None).is_ok());
    let record = crate::app::plugins::kept_at(&ctx).unwrap_or_default();
    assert!(std::fs::write(record, "{").is_ok());
    let Some(why) = crate::app::plugins::read(&ctx).err() else {
        unreachable!("the record reads");
    };

    let said = unkeyed(&ctx, &curator, why).detail.unwrap_or_default();

    assert!(
        said.contains(&format!("{CURATOR}: it holds no key"))
            && said.contains("what it needs for one could not be read"),
        "{said}"
    );
}
