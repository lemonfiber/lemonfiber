use lemonfiber_manifest::Manifest;

use super::super::{contested_by, filled, settle, substitute, Chosen, Reaches, Refused, Settled};
use super::{bundled, came, plugin_filling, service, written};

/// One bundled server and one asker, which is the shape a plugin walks into.
fn one_server() -> Option<Manifest> {
    written(&format!(
        "{}{}\n[[wiring]]\nby = \"asker\"\nasks = \"media.serve\"\n",
        service("asker", ""),
        service("server", "\"media.serve\"")
    ))
}

/// An installed plugin's service that claims what the stack asks for is a candidate
/// on the same terms as the stack's own, so the ask is contested and refused rather
/// than settled in the stack's favour by leaving the plugin out — and every claimant
/// is named beside where it came from.
#[test]
fn a_plugin_claiming_what_the_stack_asks_for_contests_it_and_says_whose_each_is() {
    let installed = [plugin_filling("kavita", "kavita", "media.serve")];
    let reaches = one_server().and_then(|manifest| {
        settle(&manifest, &installed, &Chosen::default())
            .into_iter()
            .find(|one| one.by == "asker")
            .map(|one| one.reaches)
    });
    let mut origins = bundled(&["server"]);
    origins.insert(
        "kavita".to_owned(),
        crate::origin::Origin::Plugin {
            named: "kavita".to_owned(),
        },
    );
    assert_eq!(
        reaches,
        Some(Reaches::Asked {
            native: None,
            files: None,
            capability: "media.serve".to_owned(),
            services: Vec::new(),
            settled: Settled::Contested {
                claimants: vec!["server".to_owned(), "kavita (plugin kavita)".to_owned()],
            },
            origins,
            media_types: Vec::new(),
        })
    );
}

/// And the operator settles it by choosing the plugin's service, which is then what
/// the ask reaches — the way a contest between two bundled services is settled.
#[test]
fn choosing_a_plugin_s_service_settles_the_contest_it_made() {
    let installed = [plugin_filling("kavita", "kavita", "media.serve")];
    let chosen = Chosen::read(Some("media.serve=kavita"));
    let reached = one_server().and_then(|manifest| {
        filled(&settle(&manifest, &installed, &chosen), &installed)
            .get("media.serve")
            .cloned()
    });
    assert_eq!(reached, Some(vec!["kavita".to_owned()]));
}

/// Substitution can choose a plugin's service, and still refuses a name that is
/// neither the stack's nor any installed plugin's.
#[test]
fn a_plugin_s_service_can_be_chosen_and_a_stranger_still_cannot() {
    let installed = [plugin_filling("kavita", "kavita", "media.serve")];
    let chose = one_server().map(|manifest| {
        substitute(
            &manifest,
            &installed,
            &Chosen::default(),
            "media.serve",
            "kavita",
        )
        .map(|one| one.now)
    });
    assert_eq!(chose, Some(Ok("kavita".to_owned())));
    let stranger = one_server().map(|manifest| {
        substitute(
            &manifest,
            &installed,
            &Chosen::default(),
            "media.serve",
            "nobody",
        )
    });
    assert_eq!(
        stranger,
        Some(Err(Refused::NoSuchService("nobody".to_owned())))
    );
}

/// `service` as it can be chosen, by what people call it.
fn candidate(service: &str, called: &str) -> super::super::Candidate {
    super::super::Candidate {
        service: service.to_owned(),
        called: called.to_owned(),
    }
}

/// What installing a plugin would leave contested is exactly the asks it turns into
/// contests — not an ask that was already contested before it came, which is not its
/// doing and is not laid at its door.
#[test]
fn what_an_install_leaves_contested_is_only_what_it_turns_into_a_contest() {
    let first = plugin_filling("kavita", "kavita", "media.serve");
    let made = one_server()
        .map(|manifest| contested_by(&manifest, (&[], &[]), &first, &Chosen::default()));
    assert_eq!(
        made,
        Some(vec![super::super::Contest {
            by: "asker".to_owned(),
            capability: "media.serve".to_owned(),
            claimants: vec!["server".to_owned(), "kavita (plugin kavita)".to_owned()],
            now: Some(candidate("server", "server")),
            goes_on: false,
            candidates: vec![candidate("kavita", "Komga"), candidate("server", "server")],
        }])
    );

    let second = plugin_filling("komga", "komga", "media.serve");
    let joined = one_server().map(|manifest| {
        contested_by(
            &manifest,
            (std::slice::from_ref(&first), std::slice::from_ref(&first)),
            &second,
            &Chosen::default(),
        )
    });
    assert_eq!(joined, Some(Vec::new()), "it was contested already");
}

/// An update of a plugin that stood in a contest leaves it standing, and nothing fills it now.
#[test]
fn an_update_names_what_fills_a_capability_with_the_version_it_replaces_there() {
    let was = plugin_filling("kavita", "kavita", "media.serve");
    let now = |standing: &[crate::plugin::Installed]| {
        one_server()
            .map(|manifest| contested_by(&manifest, (standing, &[]), &was, &Chosen::default()))
            .and_then(|contests| contests.into_iter().next())
            .map(|one| one.now)
    };

    assert_eq!(now(std::slice::from_ref(&was)), Some(None));
    let other = plugin_filling("kavita", "kavita", "status.watch");
    assert_eq!(
        now(std::slice::from_ref(&other)),
        Some(Some(candidate("server", "server")))
    );
}

/// A plugin's service that fills something else is not a candidate for this.
#[test]
fn a_plugin_filling_something_else_is_not_a_candidate() {
    let installed = [plugin_filling("uptime", "uptime", "status.watch")];
    let reached = one_server().and_then(|manifest| {
        filled(
            &settle(&manifest, &installed, &Chosen::default()),
            &installed,
        )
        .get("media.serve")
        .cloned()
    });
    assert_eq!(reached, Some(vec!["server".to_owned()]));
}

/// A link that is neither an ask nor a by-name wiring is nothing this can answer.
/// The validator refuses one; a reader handed one anyway leaves it out rather than
/// inventing an end for it.
#[test]
fn a_link_that_says_neither_what_it_asks_for_nor_what_it_names_is_left_out() {
    let manifest = written(&format!(
        "{}\n[[wiring]]\nby = \"asker\"\n",
        service("asker", "")
    ));
    assert_eq!(came(manifest.clone(), &Chosen::default(), "asker"), None);
    assert_eq!(
        manifest.map(|manifest| settle(&manifest, &[], &Chosen::default())),
        Some(Vec::new())
    );
}

/// A second guard of the media server's streams leaves the first enforcing what it was last
/// told, and a contest over anything else stops what filled it.
#[test]
fn only_a_contested_guard_goes_on_until_one_is_chosen() {
    for (capability, on) in [("stream.guard", true), ("media.serve", false)] {
        let [first, second] = ["first", "second"].map(|id| plugin_filling(id, id, capability));
        let manifest = written(&format!(
            "{}\n[[wiring]]\nby = \"asker\"\nasks = \"{capability}\"\n",
            service("asker", "")
        ));
        let here = std::slice::from_ref(&first);
        let contests = manifest.map(|manifest| {
            contested_by(&manifest, (here, here), &second, &Chosen::default())
                .into_iter()
                .filter(|one| one.by == "asker")
                .map(|one| (one.capability, one.now.map(|now| now.service), one.goes_on))
                .collect::<Vec<_>>()
        });
        assert_eq!(
            contests,
            Some(vec![(capability.to_owned(), Some("first".to_owned()), on)])
        );
    }
}

/// Installing a second stream guard says, before it happens, that nothing is handed either
/// until one is chosen.
#[test]
fn a_second_stream_guard_is_said_to_contest_what_the_core_asks_of_one() {
    let guard = lemonfiber_contract::capabilities::stream::guard::CAPABILITY;
    let manifest = written(&service("door", &format!("\"{guard}\"")));
    let second = plugin_filling("another", "another-guard", guard);
    let made =
        manifest.map(|manifest| contested_by(&manifest, (&[], &[]), &second, &Chosen::default()));
    assert_eq!(
        made,
        Some(vec![super::super::Contest {
            by: crate::PRODUCT.to_owned(),
            capability: guard.to_owned(),
            claimants: vec![
                "door".to_owned(),
                "another-guard (plugin another)".to_owned()
            ],
            now: Some(candidate("door", "door")),
            goes_on: true,
            candidates: vec![
                candidate("another-guard", "Komga"),
                candidate("door", "door")
            ],
        }])
    );
}
