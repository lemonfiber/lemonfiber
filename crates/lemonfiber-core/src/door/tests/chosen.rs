use super::super::{Facing, Reached, candidates, serve};

/// Whichever media server of the bundle the operator has fill `media.serve`, the household
/// watches at one address that answers for it: the guard's, where the server publishes to
/// this machine alone, and the server's own, where it lets the household in itself and the
/// guard passes it nothing.
#[test]
fn whichever_media_server_is_chosen_the_household_watches_where_it_is_served() {
    let manifest = lemonfiber_manifest::Manifest::from_toml(lemonfiber_bundled::STACK).ok();
    let services = manifest
        .as_ref()
        .map(|one| one.services.clone())
        .unwrap_or_default();
    let installed = crate::test_support::adapted::installed_parts();
    let at = |id: &str| {
        installed
            .iter()
            .flat_map(|plugin| &plugin.services)
            .find(|placed| placed.service == id)
            .and_then(|placed| placed.published().map(|port| (placed, port)))
    };
    let guard = at(crate::screening::door::SERVICE).map(|(_, port)| port);
    let (mut behind, mut open) = (0, 0);
    for adapter in installed
        .iter()
        .flat_map(|plugin| &plugin.services)
        .filter(|placed| placed.provides.iter().any(|one| one == serve::CAPABILITY))
    {
        let library = adapter.fronts.as_deref().unwrap_or(&adapter.service);
        let chosen = crate::wiring::Chosen::read(Some(&format!(
            "{}={}",
            serve::CAPABILITY,
            adapter.service
        )));
        let fillers = manifest
            .as_ref()
            .map(|manifest| crate::wiring::Fillers::of(manifest, &installed, &chosen, None))
            .unwrap_or_default();
        let every = candidates(&services, &installed, &fillers);
        let watching: Vec<_> = every
            .iter()
            .filter(|one| one.facing == Some(Facing::Watching))
            .map(|one| (one.id, one.name, one.reached))
            .collect();
        let Some((placed, port)) = at(library) else {
            unreachable!("{library} publishes nothing");
        };
        let lets_in = matches!(
            placed.reached,
            Some(crate::plugin::Reached::Household { .. })
        );
        let (id, port) = if lets_in {
            open += 1;
            (library, Some(port))
        } else {
            behind += 1;
            (crate::screening::door::SERVICE, guard)
        };
        assert_eq!(
            watching,
            [(id, placed.called(), Reached::Port(port))],
            "{library}"
        );
    }
    assert!(
        behind > 0 && open > 0,
        "the bundle holds {behind} behind the guard and {open} past it"
    );
}
