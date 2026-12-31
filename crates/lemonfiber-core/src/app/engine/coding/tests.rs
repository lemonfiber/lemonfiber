//! Which codes a start asks for at a keyboard, before it runs and after it.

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

/// How many codes `action` over `forms` asks for at a keyboard before it runs, and in all once it
/// has: the part `there` before it, or installed by it.
async fn asked(name: &str, forms: &[&str], action: &Action, there: bool) -> (usize, usize) {
    let forms: Vec<String> = forms.iter().map(|id| (*id).to_owned()).collect();
    let scratch = lemonfiber_fixtures::scratch::Scratch::new(&format!("coding-{name}"));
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
    let installed = || {
        let mut register = crate::plugin::Register::empty();
        assert!(register.record(coded()).is_ok());
        let kept = crate::app::targets::beside_env(&ctx, crate::config::paths::PLUGINS);
        assert!(crate::app::record::keep(kept.as_deref(), &register).is_ok());
    };
    if there {
        installed();
    }

    let first = super::asked(&ctx, &forms, action).await;
    let before = typing.asked().len();
    installed();
    let mut report = crate::app::boot::nothing_started("");
    first.after(&ctx, (&forms, action), &mut report).await;

    assert!(report.unsettled.is_empty(), "{name}");
    (before, typing.asked().len())
}

/// **A start asks for the codes of the parts it holds and for no other**, each once: before it runs,
/// or after it for a part it installed itself.
#[tokio::test]
async fn a_start_asks_once_for_the_codes_of_the_parts_it_holds() {
    let start = |id: &str| Action::Start(vec![id.to_owned()]);
    for (name, forms, action, there, asks) in [
        ("every-form", vec![], Action::Up, true, (1, 1)),
        ("its-form", vec!["books"], Action::Up, true, (1, 1)),
        ("another-form", vec!["music"], Action::Up, true, (0, 0)),
        ("its-service", vec![], start("part"), true, (1, 1)),
        ("another-service", vec![], start("other"), true, (0, 0)),
        ("just-installed", vec![], Action::Up, false, (0, 1)),
        ("a-stop", vec![], Action::Down, true, (0, 0)),
    ] {
        assert_eq!(asked(name, &forms, &action, there).await, asks, "{name}");
    }
}
