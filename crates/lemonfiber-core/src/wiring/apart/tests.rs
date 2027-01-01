use lemonfiber_contract::capabilities::identity::source;
use lemonfiber_contract::capabilities::media::serve;
use lemonfiber_manifest::Manifest;

use super::{Apart, apart};
use crate::wiring::{Chosen, Fillers};

/// Every server the bundle holds that fills `capability`, as the adapter that fills it and
/// the server it stands in front of.
fn filling(capability: &str) -> Vec<(String, String)> {
    crate::test_support::adapted::installed_parts()
        .iter()
        .flat_map(|plugin| plugin.services.clone())
        .filter(|placed| placed.provides.iter().any(|one| one == capability))
        .map(|placed| {
            let server = placed.fronts.clone().unwrap_or(placed.service.clone());
            (placed.service, server)
        })
        .collect()
}

/// What `choice` leaves apart among every part of the bundle, as the ids of the server
/// watched from and the one holding the accounts, and what is said of it.
fn left(choice: &str, open: bool) -> Option<(String, Option<String>, String)> {
    let manifest = Manifest::from_toml(lemonfiber_bundled::STACK).ok()?;
    let installed = crate::test_support::adapted::installed_parts();
    let fillers = Fillers::of(&manifest, &installed, &Chosen::read(Some(choice)), None);
    apart(&fillers, open).map(|one| {
        (
            one.watched.id.clone(),
            one.accounts.map(|accounts| accounts.id.clone()),
            one.said(),
        )
    })
}

/// Whichever server the household watches from and whichever holds the accounts, they are
/// apart exactly where they are not one server.
#[test]
fn the_two_are_apart_exactly_where_they_are_not_one_server() {
    let (mut one, mut other) = (0, 0);
    for (watching, watched) in filling(serve::CAPABILITY) {
        for (holding, holder) in filling(source::CAPABILITY) {
            let choice = format!(
                "{}={watching},{}={holding}",
                serve::CAPABILITY,
                source::CAPABILITY
            );
            let said = left(&choice, false);
            if watched == holder {
                one += 1;
                assert_eq!(said, None, "{choice}");
            } else {
                other += 1;
                assert_eq!(
                    said.map(|(watched, accounts, _)| (watched, accounts)),
                    Some((watched.clone(), Some(holder.clone()))),
                    "{choice}"
                );
            }
        }
    }
    assert!(one > 0 && other > 0, "{one} together and {other} apart");
}

/// A server watched from where nothing holds the accounts is said without one to keep.
#[test]
fn a_household_with_no_accounts_elsewhere_is_told_of_none() {
    let manifest = Manifest::from_toml(lemonfiber_bundled::STACK).ok();
    let installed = crate::test_support::adapted::installed_parts();
    let said = manifest.and_then(|manifest| {
        let fillers = Fillers::of(&manifest, &installed, &Chosen::read(None), None);
        let watched = fillers
            .filling(serve::CAPABILITY)
            .map(|(filler, _)| filler)?;
        let alone = Apart {
            watched,
            accounts: None,
        };
        Some((watched.name.clone(), alone.said()))
    });
    assert!(
        said.as_ref().is_some_and(|(watched, said)| {
            said.contains(&format!("an account made in {watched} itself"))
                && said.ends_with("nobody can be invited from lemonfiber")
        }),
        "{said:?}"
    );
}

/// The words name the server to sign in to, and say that nobody loses an account.
#[test]
fn what_is_said_names_both_servers_and_keeps_every_account() {
    let adapter = |capability: &str, server: &str| {
        filling(capability)
            .into_iter()
            .find(|(_, behind)| behind == server)
            .map(|(adapter, _)| format!("{capability}={adapter}"))
            .unwrap_or_default()
    };
    let choice = [
        adapter(serve::CAPABILITY, "navidrome"),
        adapter(source::CAPABILITY, "jellyfin"),
    ]
    .join(",");
    let said = left(&choice, true)
        .map(|(_, _, said)| said)
        .unwrap_or_default();
    let names_the_server = said.contains("an account made in Navidrome itself");
    let keeps_accounts = said.ends_with("Whoever has an account in Jellyfin keeps it");
    assert_eq!((names_the_server, keeps_accounts), (true, true));
}
