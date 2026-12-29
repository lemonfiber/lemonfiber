use super::{leaving, Noted, Reach, EVERY};
use crate::config::{Reaching, Settings};

fn a_stack() -> Vec<lemonfiber_manifest::Service> {
    crate::test_support::stack()
        .manifest()
        .map(|manifest| manifest.services)
        .unwrap_or_default()
}

#[test]
fn every_request_this_product_makes_is_listed_once() {
    let listed: Vec<Reach> = leaving(
        &Settings::default(),
        &a_stack(),
        &[],
        &Noted::default(),
        &|_| None,
    )
    .ours
    .into_iter()
    .map(|entry| entry.reach)
    .collect();
    assert_eq!(listed, EVERY.to_vec());
    let mut sorted = listed.clone();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(sorted.len(), listed.len(), "a request is listed twice");
}

#[test]
fn each_entry_says_where_it_goes_why_what_it_sends_and_what_refusing_costs() {
    let ours = leaving(
        &Settings::default(),
        &a_stack(),
        &[],
        &Noted::default(),
        &|_| None,
    )
    .ours;
    // An empty list of what leaves this machine is the answer a reader would most
    // like to be true and the one this must not report by accident.
    assert!(!ours.is_empty(), "nothing was listed as leaving");
    for entry in ours {
        let name = entry.reach.as_str();
        assert!(!name.is_empty());
        for (field, said) in [
            ("purpose", &entry.purpose),
            ("sends", &entry.sends),
            ("cost", &entry.cost),
        ] {
            assert!(
                said.split_whitespace().count() >= 5,
                "{name} says nothing useful about its {field}: {said}"
            );
        }
        // The switch is a setting an operator types, not a sentence: what it
        // owes is that it names one this product recognises, which is what a
        // list nobody can act on would be missing.
        assert!(
            crate::config::SETTINGS.contains(&entry.switch.as_str()),
            "{name} is switched off by {}, which is not a setting this product reads",
            entry.switch
        );
    }
}

#[test]
fn a_machine_that_refuses_everything_says_so_of_every_entry() {
    let settings = Settings {
        ip_echo: Vec::new(),
        reaching: Reaching::none(),
        ..Settings::default()
    };
    let refused: Vec<Reach> = leaving(&settings, &a_stack(), &[], &Noted::default(), &|_| None)
        .ours
        .into_iter()
        .filter(|entry| entry.allowed)
        .map(|entry| entry.reach)
        .collect();
    assert!(refused.is_empty(), "these are still allowed: {refused:?}");
}

#[test]
fn the_stacks_own_requests_are_listed_as_the_stacks() {
    let theirs = leaving(
        &Settings::default(),
        &a_stack(),
        &[],
        &Noted::default(),
        &|_| None,
    )
    .theirs;
    assert!(!theirs.is_empty(), "the stack reaches the network");
    for entry in &theirs {
        assert!(!entry.service.is_empty());
        assert!(
            entry.purpose.split_whitespace().count() >= 5,
            "{} says nothing about what it asks for",
            entry.service
        );
    }
}

#[test]
fn a_stack_with_no_services_leaves_the_stacks_own_list_empty() {
    let leaving = leaving(&Settings::default(), &[], &[], &Noted::default(), &|_| None);
    assert!(leaving.theirs.is_empty());
    assert_eq!(leaving.ours.len(), EVERY.len());
}

#[test]
fn a_name_is_given_for_every_request() {
    let named: Vec<&str> = EVERY.iter().map(|reach| reach.as_str()).collect();
    assert_eq!(
        named,
        vec![
            "registry",
            "guides",
            "echo",
            "indexer",
            "usenet",
            "household",
            "waking",
            "ntfy",
            "gotify",
            "webhook",
            "apprise",
            "posters",
            "updates",
            "plugin-source",
            "catalogue"
        ]
    );
}

/// The git sources installed plugins came from are where fetching from one goes, each
/// once, and a plugin from a directory reaches nowhere.
#[test]
fn the_git_sources_of_installed_plugins_are_where_fetching_one_goes() {
    let from = |source: &str| crate::plugin::Installed {
        granted: Vec::new(),
        declined: Vec::new(),
        plugin: "komga".to_owned(),
        version: "1.0.0".to_owned(),
        name: None,
        description: None,
        services: Vec::new(),
        provides: Vec::new(),
        contributions: Vec::new(),
        run_proofs: Vec::new(),
        request_proofs: Vec::new(),
        owed: Vec::new(),
        marked: Vec::new(),
        declared: crate::plugin::Declaration::default(),
        recipes: Vec::new(),
        from: source.to_owned(),
        revision: String::new(),
        signed: String::new(),
        images: Vec::new(),
        manifest: String::new(),
        tree: String::new(),
        installed_at: None,
        forms: Vec::new(),
    };
    let installed = [
        from("https://example.org/plugin-komga"),
        from("/home/ana/plugin-local"),
        from("https://example.org/plugin-komga"),
        from("git@example.org:ana/plugin-kuma.git"),
    ];

    let leaving = leaving(
        &Settings::default(),
        &[],
        &installed,
        &Noted::default(),
        &|_| None,
    );
    let fetching = leaving
        .ours
        .iter()
        .find(|one| one.reach == Reach::PluginSource)
        .map(|one| one.destination.clone());

    assert_eq!(
        fetching,
        Some(vec![
            "https://example.org/plugin-komga".to_owned(),
            "git@example.org:ana/plugin-kuma.git".to_owned(),
        ])
    );
}

/// What the operator lets reach lemonfiber from behind its fence is listed as staying on this
/// machine, with what ends it, and nothing is where nothing is let through.
#[test]
fn what_is_let_reach_lemonfiber_is_listed_as_staying_here_with_what_ends_it() {
    use crate::test_support::letting::{
        a_renderer, a_renderer_let_through, RENDERER, RENDERER_ADAPTER,
    };
    let staying = |installed: crate::plugin::Installed| {
        leaving(
            &Settings::default(),
            &[],
            &[installed],
            &Noted::default(),
            &|_| None,
        )
        .staying
    };

    let let_through = staying(a_renderer_let_through());

    let services: Vec<&str> = let_through.iter().map(|one| one.service.as_str()).collect();
    assert_eq!(services, [RENDERER, RENDERER_ADAPTER]);
    assert!(let_through.iter().all(|one| one.plugin == RENDERER
        && one.purpose.contains("stays on this machine")
        && one.revoke == "lemonfiber credentials revoke charts core"));
    assert!(staying(a_renderer()).is_empty());
}
