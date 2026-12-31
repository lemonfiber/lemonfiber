use crate::app::Ctx;
use crate::plugin::Installed;
use crate::test_support::{a_context, a_placed, an_installed};

use super::Codes;

/// The code, by its name in the secret store.
const CODE: &str = "asking:claim-code";

/// The seconds it holds.
const LAPSES_S: u32 = 240;

/// A part claimed with a code its adapter is handed.
fn coded() -> Installed {
    let mut adapter = a_placed("part-adapter", &[], Some(8080));
    adapter.speaks = vec!["owner.claim@1".to_owned()];
    adapter.fronts = Some("part".to_owned());
    adapter
        .upstream
        .insert("code".to_owned(), "claim-code".to_owned());
    let mut installed = an_installed("asking", vec![a_placed("part", &[], Some(80)), adapter]);
    installed.declared.secrets = vec![crate::plugin::Secret {
        id: "claim-code".to_owned(),
        of: "part".to_owned(),
        why: "The code the account shows".to_owned(),
        minted: false,
        serves: None,
        was: None,
        needs: lemonfiber_manifest::container::choices::Needs::new(),
        needed_to_start: false,
        lapses_s: Some(LAPSES_S),
        captured: false,
    }];
    installed
}

/// A context keeping its record and its secrets in `scratch`, `seconds` into the day.
fn at(scratch: &lemonfiber_fixtures::scratch::Scratch, seconds: u64) -> Ctx {
    let env = scratch.join(".env");
    let _ = std::fs::write(&env, "");
    let mut ctx = a_context()
        .settings(crate::config::Settings {
            env_file: Some(env),
            ..crate::config::Settings::default()
        })
        .build();
    ctx.seams.clock = lemonfiber_fixtures::ports::Stopped::into_today(seconds);
    ctx
}

/// Whether the part and its adapter wait at `ctx`, by their ids.
fn waiting(ctx: &Ctx) -> Vec<String> {
    let manifest = ctx.stack.checked_manifest(ctx.today()).ok();
    let mut held: Vec<String> = manifest
        .map(|manifest| crate::settings::run::waiting(ctx, &manifest, &[coded()]))
        .unwrap_or_default()
        .into_iter()
        .map(|one| one.service)
        .filter(|one| one.starts_with("part"))
        .collect();
    held.sort();
    held
}

/// Enter the code at `ctx` now.
fn entered(ctx: &Ctx) {
    let store = crate::settings::secrets_at(ctx).unwrap_or_default();
    let typed = lemonfiber_fixtures::passwords::a_password();
    assert!(crate::settings::lapsing(&store, CODE, &typed, ctx.seconds()).is_ok());
}

/// Record in the baseline at `ctx` that `field` of the part holds `value`.
fn recorded(ctx: &Ctx, field: &str, value: &str) {
    let mut baseline = crate::baseline::Baseline::new();
    baseline.record("part", field, value, ctx.stamp());
    crate::seed::run::save_baseline(ctx, &baseline);
}

#[test]
fn a_part_waits_with_its_adapter_until_its_code_is_entered_and_again_once_it_lapsed() {
    let scratch = lemonfiber_fixtures::scratch::Scratch::new("codes-entered");
    let ctx = at(&scratch, 1_000);
    assert_eq!(waiting(&ctx), ["part", "part-adapter"]);

    entered(&ctx);
    assert_eq!(waiting(&ctx), Vec::<String>::new());
    assert!(!Codes::of(&ctx, &[coded()]).settled(CODE));

    let late = at(&scratch, 1_000 + u64::from(LAPSES_S));
    assert_eq!(waiting(&late), ["part", "part-adapter"]);
}

/// **A part somebody holds never waits for a code**, though none is kept and one that was entered
/// has lapsed; nor does any where nothing says who holds it, since it may be held.
#[test]
fn a_part_that_is_held_waits_for_no_code() {
    use crate::seed::run::owning::{ELSEWHERE, FIELD, UNKNOWN};
    for (name, field, value, waits) in [
        ("ours", FIELD, "ours", false),
        ("theirs", ELSEWHERE, "somebody-else", false),
        ("to-ask", UNKNOWN, "to-ask", false),
        ("nobodys", FIELD, "not-ours", true),
    ] {
        let scratch = lemonfiber_fixtures::scratch::Scratch::new(&format!("codes-{name}"));
        entered(&at(&scratch, 1_000));
        let ctx = at(&scratch, 1_000 + u64::from(LAPSES_S));
        recorded(&ctx, field, value);
        assert_eq!(!waiting(&ctx).is_empty(), waits, "{name}");
        assert_eq!(Codes::of(&ctx, &[coded()]).settled(CODE), !waits, "{name}");
    }
    let scratch = lemonfiber_fixtures::scratch::Scratch::new("codes-unread");
    let ctx = at(&scratch, 1_000);
    let _ = std::fs::write(scratch.join(crate::config::paths::BASELINE), "{");
    assert!(waiting(&ctx).is_empty());
}

#[test]
fn a_secret_that_is_no_code_is_held_where_it_is_kept() {
    let codes = Codes::default();
    assert!(codes.held("a:key", || true));
    assert!(!codes.held("a:key", || false));
    assert!(!codes.settled("a:key"));
}
