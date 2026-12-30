//! Which codes a start asks for at a keyboard.

use super::*;
use crate::plugin::Installed;
use crate::test_support::{a_context, a_placed, an_installed, Typing};

/// A part of the form `books` claimed with a code its adapter is handed.
fn coded() -> Installed {
    let mut adapter = a_placed("part-adapter", &[], Some(8080));
    adapter.speaks = vec!["owner.claim@1".to_owned()];
    adapter.fronts = Some("part".to_owned());
    adapter
        .upstream
        .insert("code".to_owned(), "claim-code".to_owned());
    let mut installed = an_installed("asking", vec![a_placed("part", &[], Some(80)), adapter]);
    installed.forms = vec!["books".to_owned()];
    installed.declared.secrets = vec![crate::plugin::Secret {
        id: "claim-code".to_owned(),
        of: "part".to_owned(),
        why: "The code the account shows".to_owned(),
        minted: false,
        serves: None,
        was: None,
        needs: lemonfiber_manifest::container::choices::Needs::new(),
        needed_to_start: false,
        lapses_s: Some(240),
        captured: false,
    }];
    installed
}

/// How many codes `action` over `forms` asks for at a keyboard, `brought` installed by the start.
async fn asked(name: &str, forms: &[&str], action: &Action, brought: &[&str]) -> usize {
    let owned = |ids: &[&str]| -> Vec<String> { ids.iter().map(|id| (*id).to_owned()).collect() };
    let scratch = lemonfiber_fixtures::scratch::Scratch::new(&format!("before-start-{name}"));
    let env = scratch.join(".env");
    assert!(std::fs::write(&env, "").is_ok());
    let typing = Typing::answering("");
    let ctx = a_context()
        .settings(crate::config::Settings {
            env_file: Some(env),
            ..crate::config::Settings::default()
        })
        .build()
        .with_asking(typing.clone());
    let mut register = crate::plugin::Register::empty();
    assert!(register.record(coded()).is_ok());
    let kept = crate::app::targets::beside_env(&ctx, crate::config::paths::PLUGINS);
    assert!(crate::app::record::keep(kept.as_deref(), &register).is_ok());
    let mut installed = Brought {
        services: owned(brought),
        ..Brought::default()
    };

    super::coded(&ctx, &owned(forms), action, &mut installed).await;

    assert!(installed.unsettled.is_empty(), "{name}");
    typing.asked().len()
}

/// **A start asks for the codes of the parts it holds and for no other**, and for none of what it
/// installed itself, whose install asked them.
#[tokio::test]
async fn a_start_asks_for_the_codes_of_the_parts_it_holds() {
    let start = |id: &str| Action::Start(vec![id.to_owned()]);
    for (name, forms, action, brought, asks) in [
        ("every-form", vec![], Action::Up, vec![], 1),
        ("its-form", vec!["books"], Action::Up, vec![], 1),
        ("another-form", vec!["music"], Action::Up, vec![], 0),
        ("its-service", vec![], start("part"), vec![], 1),
        ("another-service", vec![], start("other"), vec![], 0),
        ("just-installed", vec![], Action::Up, vec!["part"], 0),
    ] {
        assert_eq!(asked(name, &forms, &action, &brought).await, asks, "{name}");
    }
}
