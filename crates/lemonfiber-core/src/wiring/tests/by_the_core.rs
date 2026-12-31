//! What the core asks over a contract that nothing the stack carries asks: a slot each
//! claimant can be chosen for, and no ask where nothing claims it.

use super::{plugin_filling, service, substituting, written, Chosen};
use crate::origin::Origin;
use crate::wiring::{replaced, settle, substitute, Fillers, Reaches, Settled, Whose};

/// A stack of two quality syncs and nothing asking for either.
fn two_syncs() -> Option<lemonfiber_manifest::Manifest> {
    written(&format!(
        "{}{}",
        service("recycler", "\"quality.sync\""),
        service("configurer", "\"quality.sync\"")
    ))
}

/// What the core's ask of `capability` came to under `chosen`, where it asks.
fn the_cores(
    manifest: Option<&lemonfiber_manifest::Manifest>,
    chosen: &Chosen,
    capability: &str,
) -> Option<(Origin, Vec<String>, Settled)> {
    settle(manifest?, &[], chosen)
        .into_iter()
        .filter(|one| one.by == crate::PRODUCT)
        .find_map(|one| match one.reaches {
            Reaches::Asked {
                capability: asked,
                services,
                settled,
                ..
            } if asked == capability => Some((one.origin, services, settled)),
            Reaches::Asked { .. } | Reaches::ByName { .. } => None,
        })
}

#[test]
fn the_core_asks_what_only_it_asks_of_the_one_service_claiming_it() {
    let manifest = written(&service("recycler", "\"quality.sync\""));

    assert_eq!(
        the_cores(manifest.as_ref(), &Chosen::default(), "quality.sync"),
        Some((
            Origin::Bundled,
            vec!["recycler".to_owned()],
            Settled::Outright
        ))
    );
}

#[test]
fn the_core_asks_nothing_nothing_here_claims() {
    let manifest = written(&service("index", "\"indexer.search\""));

    assert_eq!(
        manifest
            .as_ref()
            .map(|manifest| settle(manifest, &[], &Chosen::default()).len()),
        Some(0)
    );
}

#[test]
fn the_stacks_choice_for_what_only_the_core_asks_settles_its_one_ask() {
    let manifest = written(&format!(
        "{}{}\n[[wiring]]\nby = \"lemonfiber\"\nasks = \"quality.sync\"\n\
         filled_by = \"recycler\"\nwhy = \"It is the stack's\"\n",
        service("recycler", "\"quality.sync\""),
        service("configurer", "\"quality.sync\"")
    ));
    let settled = |chosen: &Chosen| {
        manifest
            .as_ref()
            .map(|manifest| settle(manifest, &[], chosen).len())
            .zip(the_cores(manifest.as_ref(), chosen, "quality.sync"))
            .map(|(asks, (_, services, settled))| (asks, services, settled))
    };

    assert_eq!(
        settled(&Chosen::default()),
        Some((
            1,
            vec!["recycler".to_owned()],
            Settled::Chosen {
                whose: Whose::Stack,
                why: Some("It is the stack's".to_owned()),
                over: vec!["configurer".to_owned()]
            }
        ))
    );
    assert_eq!(
        settled(&Chosen::read(Some("quality.sync=configurer"))),
        Some((
            1,
            vec!["configurer".to_owned()],
            Settled::Chosen {
                whose: Whose::Operator,
                why: None,
                over: vec!["recycler".to_owned()]
            }
        ))
    );
    assert_eq!(
        settled(&Chosen::read(Some("quality.sync=gone"))),
        settled(&Chosen::default()),
        "a choice of a service that is gone is none"
    );
}

#[test]
fn two_claimants_of_what_only_the_core_asks_stand_contested_until_one_is_chosen() {
    let manifest = two_syncs();
    let contested = the_cores(manifest.as_ref(), &Chosen::default(), "quality.sync");
    let chosen = the_cores(
        manifest.as_ref(),
        &Chosen::read(Some("quality.sync=configurer")),
        "quality.sync",
    );

    assert_eq!(
        contested,
        Some((
            Origin::Bundled,
            Vec::new(),
            Settled::Contested {
                claimants: vec!["recycler".to_owned(), "configurer".to_owned()]
            }
        ))
    );
    assert_eq!(
        chosen,
        Some((
            Origin::Bundled,
            vec!["configurer".to_owned()],
            Settled::Chosen {
                whose: Whose::Operator,
                why: None,
                over: vec!["recycler".to_owned()]
            }
        ))
    );
}

#[test]
fn choosing_another_filler_of_what_only_the_core_asks_stops_the_one_it_replaces() {
    let manifest = two_syncs();
    let held = Chosen::read(Some("quality.sync=recycler"));
    let made =
        substituting(manifest.clone(), &held, "quality.sync", "configurer").and_then(Result::ok);

    assert_eq!(
        made.as_ref().map(|made| (
            made.was.clone(),
            made.asked_by.clone(),
            made.stops.clone(),
            made.starts.clone()
        )),
        Some((
            Some("recycler".to_owned()),
            vec![crate::PRODUCT.to_owned()],
            vec!["recycler".to_owned()],
            vec!["configurer".to_owned()]
        ))
    );
    assert_eq!(
        manifest.as_ref().map(|manifest| replaced(
            manifest,
            &[],
            &Chosen::read(Some("quality.sync=configurer"))
        )),
        Some(vec!["recycler".to_owned()])
    );
    assert_eq!(
        manifest.as_ref().and_then(|manifest| Fillers::of(
            manifest,
            &[],
            &Chosen::read(Some("quality.sync=configurer")),
            None
        )
        .filling("quality.sync")
        .map(|(filler, asker)| (filler.id.clone(), asker.map(|one| one.id.clone())))),
        Some(("configurer".to_owned(), None))
    );
}

#[test]
fn a_watcher_a_plugin_brings_stands_in_for_another_with_nothing_in_the_stack_asking() {
    let manifest = written(&service("index", "\"indexer.search\""));
    let installed = [
        plugin_filling("kuma", "kuma", "status.watch"),
        plugin_filling("gatus", "gatus", "status.watch"),
    ];
    let made = manifest.as_ref().map(|manifest| {
        substitute(
            manifest,
            &installed,
            &Chosen::read(Some("status.watch=kuma")),
            "status.watch",
            "gatus",
        )
        .map(|made| (made.was, made.now, made.asked_by))
    });

    assert_eq!(
        made,
        Some(Ok((
            Some("kuma".to_owned()),
            "gatus".to_owned(),
            vec![crate::PRODUCT.to_owned()]
        )))
    );
}

#[test]
fn a_second_renderer_stands_contested_until_chosen_and_then_stops_the_first() {
    let manifest = written(&service("index", "\"indexer.search\""));
    let first = plugin_filling("grafana", "grafana-adapter", "metrics.render");
    let second = plugin_filling("perses", "perses-adapter", "metrics.render");
    let contested = manifest.as_ref().map(|manifest| {
        crate::wiring::contested_by(
            manifest,
            (std::slice::from_ref(&first), std::slice::from_ref(&first)),
            &second,
            &Chosen::default(),
        )
        .into_iter()
        .map(|one| one.claimants)
        .collect::<Vec<_>>()
    });
    let made = manifest.as_ref().map(|manifest| {
        substitute(
            manifest,
            &[first.clone(), second.clone()],
            &Chosen::read(Some("metrics.render=grafana-adapter")),
            "metrics.render",
            "perses-adapter",
        )
        .map(|made| (made.was, made.now, made.stops, made.starts))
    });

    assert_eq!(
        contested,
        Some(vec![vec![
            "grafana-adapter (plugin grafana)".to_owned(),
            "perses-adapter (plugin perses)".to_owned()
        ]])
    );
    assert_eq!(
        made,
        Some(Ok((
            Some("grafana-adapter".to_owned()),
            "perses-adapter".to_owned(),
            vec!["grafana-adapter".to_owned()],
            vec!["perses-adapter".to_owned()]
        )))
    );
}
