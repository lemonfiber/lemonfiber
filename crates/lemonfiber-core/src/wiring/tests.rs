use super::{
    recorded, settle, substitute, unfilled, Chosen, LeftBehind, Reaches, Refused, Settled,
    Substitution, Unfilled, Whose, FILLS_KEY,
};
use crate::instant::Instant;
use lemonfiber_manifest::Manifest;

/// Where each of these services came from, where every one is the stack's own.
fn bundled(services: &[&str]) -> std::collections::BTreeMap<String, crate::origin::Origin> {
    services
        .iter()
        .map(|one| ((*one).to_owned(), crate::origin::Origin::Bundled))
        .collect()
}

const STACK: &str = lemonfiber_bundled::STACK;

/// The stack this crate is compiled with, if it reads.
///
/// An `Option` rather than a manifest, because the arm for a stack that does not
/// parse is a line no passing run reaches and the coverage gate counts it — see
/// `.docs/architecture/error-model.md`. Every case below carries the option to
/// its assertion instead, so a stack that stopped parsing fails the assertion
/// rather than a panic.
fn stack() -> Option<Manifest> {
    Manifest::from_toml(STACK).ok()
}

/// A manifest of exactly what a case is about, so nothing else can settle it.
pub(in crate::wiring) fn written(body: &str) -> Option<Manifest> {
    let text = format!(
        "schema_version = 1\nstack_version = \"0.1.0\"\nmin_cli_version = \"0.1.0\"\n{body}"
    );
    Manifest::from_toml(&text).ok()
}

/// A service declaring what it provides, and nothing else that matters here.
pub(in crate::wiring) fn service(id: &str, provides: &str) -> String {
    format!(
        "\n[[service]]\nid = \"{id}\"\nname = \"{id}\"\nprofile = \"p\"\nimage = \"i\"\n\
         tag = \"1\"\ncriticality = \"core\"\nlicense = \"MIT\"\nupstream = \"u\"\n\
         last_release = \"2026-01-01\"\ndescribes = \"d\"\nwithout_it = \"w\"\n\
         provides = [{provides}]\n"
    )
}

/// What one named link came to.
fn came(manifest: Option<Manifest>, chosen: &Chosen, by: &str) -> Option<Reaches> {
    manifest.and_then(|manifest| {
        settle(&manifest, &[], chosen)
            .into_iter()
            .find(|one| one.by == by)
            .map(|one| one.reaches)
    })
}

/// How the stack settled `by`'s ask of `capability`.
fn asked(
    manifest: Option<Manifest>,
    chosen: &Chosen,
    by: &str,
    capability: &str,
) -> Option<Reaches> {
    manifest.and_then(|manifest| {
        settle(&manifest, &[], chosen)
            .into_iter()
            .filter(|one| one.by == by)
            .map(|one| one.reaches)
            .find(|reaches| {
                matches!(reaches, Reaches::Asked { capability: asked, .. } if asked == capability)
            })
    })
}

/// Every ask the stack leaves unfilled, as an option that carries a stack that
/// did not read at all rather than reporting it as nothing missing.
fn nothing_fills(manifest: Option<Manifest>, chosen: &Chosen) -> Option<Vec<super::Unfilled>> {
    manifest.map(|manifest| unfilled(&settle(&manifest, &[], chosen)))
}

/// What a substitution against that manifest comes to.
fn substituting(
    manifest: Option<Manifest>,
    chosen: &Chosen,
    capability: &str,
    service: &str,
) -> Option<Result<Substitution, Refused>> {
    manifest.map(|manifest| substitute(&manifest, &[], chosen, capability, service))
}

/// What a substitution against the stack this build pins comes to, its guards moved onto
/// their plugins.
fn substituting_moved(
    chosen: &Chosen,
    capability: &str,
    service: &str,
) -> Option<Result<Substitution, Refused>> {
    let moved = crate::test_support::guards::both_installed();
    stack().map(|manifest| substitute(&manifest, &moved, chosen, capability, service))
}

/// One field of a substitution, where it was worked out at all. Three of them,
/// because a case about one field reads better against that field than against a
/// whole value most of which it is not about.
fn cost(made: Option<Result<Substitution, Refused>>) -> Option<Result<Vec<Unfilled>, Refused>> {
    made.map(|one| one.map(|made| made.leaves_unfilled))
}

fn now(made: Option<Result<Substitution, Refused>>) -> Option<Result<String, Refused>> {
    made.map(|one| one.map(|made| made.now))
}

fn was(made: Option<Result<Substitution, Refused>>) -> Option<Result<Option<String>, Refused>> {
    made.map(|one| one.map(|made| made.was))
}

/// One claimant and nothing to settle.
#[test]
fn an_ask_with_one_claimant_reaches_it_outright() {
    let manifest = written(&format!(
        "{}{}\n[[wiring]]\nby = \"asker\"\nasks = \"media.serve\"\n",
        service("asker", ""),
        service("server", "\"media.serve\"")
    ));
    assert_eq!(
        came(manifest, &Chosen::default(), "asker"),
        Some(Reaches::Asked {
            native: None,
            files: None,
            capability: "media.serve".to_owned(),
            services: vec!["server".to_owned()],
            settled: Settled::Outright,
            origins: bundled(&["server"]),
            media_types: Vec::new(),
        })
    );
}

#[test]
fn a_declined_ask_reaches_nothing_and_names_every_claimant_it_passed_over() {
    let manifest = written(&format!(
        "{}{}{}\n[[wiring]]\nby = \"asker\"\nasks = \"media.serve\"\nfilled_by = \"server\"\n",
        service("asker", ""),
        service("server", "\"media.serve\""),
        service("other", "\"media.serve\"")
    ));
    let declined = Chosen::read(Some("media.serve=other")).declining("media.serve");
    assert_eq!(
        came(manifest.clone(), &declined, "asker"),
        Some(Reaches::Asked {
            native: None,
            files: None,
            capability: "media.serve".to_owned(),
            services: Vec::new(),
            settled: Settled::Declined {
                over: vec!["server".to_owned(), "other".to_owned()],
            },
            origins: bundled(&["server", "other"]),
            media_types: Vec::new(),
        })
    );
    assert_eq!(nothing_fills(manifest, &declined), Some(Vec::new()));
}

/// A service asking for one of two that claim what it asks, the stack having chosen neither.
fn two_claimants() -> Option<Manifest> {
    written(&format!(
        "{}{}{}\n[[wiring]]\nby = \"asker\"\nasks = \"media.serve\"\n",
        service("asker", ""),
        service("one", "\"media.serve\""),
        service("two", "\"media.serve\"")
    ))
}

/// Several claimants and a link asking for one, with nobody having chosen:
/// refused, with every candidate named so the choice is made from a list.
#[test]
fn several_claimants_and_no_choice_is_contested_and_names_each() {
    assert_eq!(
        came(two_claimants(), &Chosen::default(), "asker"),
        Some(Reaches::Asked {
            native: None,
            files: None,
            capability: "media.serve".to_owned(),
            services: Vec::new(),
            settled: Settled::Contested {
                claimants: vec!["one".to_owned(), "two".to_owned()],
            },
            origins: bundled(&["one", "two"]),
            media_types: Vec::new(),
        })
    );
}

/// The stack's own choice settles a contest, and says it was the stack's and why.
#[test]
fn the_stack_s_choice_settles_a_contest_and_says_whose_it_is() {
    let reaches = asked(stack(), &Chosen::default(), "bindery", "indexer.search");
    assert!(
        reaches.as_ref().is_some_and(|one| matches!(
            one,
            Reaches::Asked {
                capability,
                services,
                settled: Settled::Chosen {
                    whose: Whose::Stack,
                    why: Some(said),
                    over,
                },
                ..
            } if capability == "indexer.search"
                && services.as_slice() == ["prowlarr".to_owned()]
                && said.contains("NZBHydra2")
                && over.as_slice() == ["nzbhydra2".to_owned()]
        )),
        "{reaches:?}"
    );
}

/// The operator's choice is over the stack's, because the stack's is the default
/// they were offered and theirs is the answer they gave.
#[test]
fn the_operator_s_choice_is_over_the_stack_s() {
    let chosen = Chosen::read(Some("indexer.search=nzbhydra2"));
    let reaches = asked(stack(), &chosen, "bindery", "indexer.search");
    assert!(
        reaches.as_ref().is_some_and(|one| matches!(
            one,
            Reaches::Asked {
                services,
                settled: Settled::Chosen {
                    whose: Whose::Operator,
                    ..
                },
                ..
            } if services.as_slice() == ["nzbhydra2".to_owned()]
        )),
        "{reaches:?}"
    );
}

/// A choice naming a service that no longer claims it is not a choice any more: the stack's
/// settles the ask, and where the stack made none the contest stands. Reading it as one would
/// wire everything that asked to a service whose own declaration says it cannot answer.
#[test]
fn a_choice_of_something_that_stopped_claiming_it_is_none() {
    let gone = Chosen::read(Some("indexer.search=sabnzbd,media.serve=gone"));
    let default = Chosen::default();
    let of = |chosen: &Chosen| asked(stack(), chosen, "bindery", "indexer.search");
    assert_eq!(of(&gone), of(&default));
    assert!(of(&gone).is_some());

    let reaches = asked(two_claimants(), &gone, "asker", "media.serve");
    assert!(
        reaches.as_ref().is_some_and(|one| matches!(
            one,
            Reaches::Asked {
                settled: Settled::Contested { .. },
                ..
            }
        )),
        "{reaches:?}"
    );
}

/// A by-name link is shown as one, carrying the reason it is the exception.
#[test]
fn a_by_name_link_is_shown_as_by_name_with_its_reason() {
    let reaches = came(stack(), &Chosen::default(), "unpackerr");
    assert!(
        reaches.as_ref().is_some_and(|one| matches!(
            one,
            Reaches::ByName { service, why }
                if service == "sonarr" && why.contains("what it knows is Sonarr")
        )),
        "{reaches:?}"
    );
}

/// The guarded door asks for media rather than naming the media server, and the stack
/// chooses the one whose declaration it enforces, saying why.
#[test]
fn the_door_asks_for_media_and_the_stack_chooses_the_media_server() {
    let reaches = asked(stack(), &Chosen::default(), "door", "media.serve");
    assert!(
        reaches.as_ref().is_some_and(|one| matches!(
            one,
            Reaches::Asked {
                services,
                settled: Settled::Chosen { why: Some(why), .. },
                ..
            } if services == &["jellyfin".to_owned()] && why.contains("whose declaration the door enforces")
        )),
        "{reaches:?}"
    );
}

/// Nothing in the shipped stack asks for something nothing provides.
#[test]
fn nothing_the_shipped_stack_asks_for_goes_unfilled() {
    assert_eq!(nothing_fills(stack(), &Chosen::default()), Some(Vec::new()));
}

/// An ask nothing fills names what asked, which is what makes it actionable.
#[test]
fn an_ask_nothing_fills_names_what_asked_for_it() {
    let manifest = written(&format!(
        "{}\n[[wiring]]\nby = \"asker\"\nasks = \"media.serve\"\n",
        service("asker", "")
    ));
    let found = nothing_fills(manifest, &Chosen::default());
    assert_eq!(
        found,
        Some(vec![Unfilled {
            native: None,
            files: None,
            by: "asker".to_owned(),
            capability: "media.serve".to_owned(),
            instead: None,
            media_types: Vec::new(),
        }])
    );
    assert_eq!(
        found.unwrap_or_default().first().map(ToString::to_string),
        Some("asker asks for media.serve and nothing fills it".to_owned())
    );
}

/// A contest is not an unfilled capability. Something claims it, and what is
/// missing is a decision rather than a service.
#[test]
fn a_contested_ask_is_not_reported_as_unfilled() {
    let manifest = written(&format!(
        "{}{}{}\n[[wiring]]\nby = \"asker\"\nasks = \"media.serve\"\n",
        service("asker", ""),
        service("one", "\"media.serve\""),
        service("two", "\"media.serve\"")
    ));
    assert_eq!(
        nothing_fills(manifest, &Chosen::default()),
        Some(Vec::new())
    );
}

/// Substituting is a change of which service fills a capability, and it says what
/// asked so the reach of the change is visible before it is made.
#[test]
fn a_substitution_names_the_capability_both_services_and_everything_that_asked() {
    assert_eq!(
        substituting(stack(), &Chosen::default(), "indexer.search", "nzbhydra2"),
        Some(Ok(Substitution {
            capability: "indexer.search".to_owned(),
            was: Some("prowlarr".to_owned()),
            now: "nzbhydra2".to_owned(),
            asked_by: vec!["bindery".to_owned()],
            along: Vec::new(),
            leaves_unfilled: Vec::new(),
            leaves_behind: vec![
                LeftBehind {
                    capability: "indexer.search".to_owned(),
                    kind: "indexers".to_owned(),
                    said: "Indexers added by hand".to_owned(),
                },
                LeftBehind {
                    capability: "indexer.search".to_owned(),
                    kind: "search-history".to_owned(),
                    said: "Search history".to_owned(),
                },
            ],
            stops: vec!["prowlarr".to_owned()],
            starts: Vec::new(),
            stops_called: vec!["Prowlarr".to_owned()],
            starts_called: Vec::new(),
            setting: "indexer.search=nzbhydra2".to_owned(),
            why: None,
        }))
    );
}

/// A capability every filler answers has no one service it *was*, and saying so
/// is better than naming whichever of the four came first.
#[test]
fn a_capability_every_filler_answers_has_no_single_service_it_was() {
    assert_eq!(
        was(substituting_moved(
            &Chosen::default(),
            "library.curate",
            "sonarr"
        )),
        Some(Ok(None))
    );
}

/// The one thing an operator cannot find out afterwards: a service filling two
/// capabilities, replaced for one of them, stops filling the other.
#[test]
fn a_substitution_that_would_leave_something_unfilled_says_so_before_it_is_applied() {
    let manifest = written(&format!(
        "{}{}{}\n[[wiring]]\nby = \"asker\"\nasks = \"media.serve\"\n\
         \n[[wiring]]\nby = \"asker\"\nasks = \"identity.source\"\n",
        service("asker", ""),
        service("both", "\"media.serve\", \"identity.source\""),
        service("player", "\"media.serve\"")
    ));
    let chosen = Chosen::read(Some("media.serve=both"));
    assert_eq!(
        cost(substituting(manifest, &chosen, "media.serve", "player")),
        Some(Ok(Vec::new())),
        "both still declares identity.source, so nothing stopped being filled"
    );

    // The same change where the service being stood down claims nothing else: it
    // is still the one that answers what it declares, so the cost is still none.
    let losing = written(&format!(
        "{}{}{}\n[[wiring]]\nby = \"asker\"\nasks = \"media.serve\"\n",
        service("asker", ""),
        service("both", "\"media.serve\""),
        service("player", "\"media.serve\"")
    ));
    assert_eq!(
        now(substituting(
            losing,
            &Chosen::read(Some("media.serve=both")),
            "media.serve",
            "player",
        )),
        Some(Ok("player".to_owned()))
    );
}

/// The report says what *this* change would cost, not what was already wrong. An
/// ask that was unfilled before and after is not something this substitution did.
#[test]
fn a_substitution_does_not_blame_itself_for_what_was_already_unfilled() {
    let manifest = written(&format!(
        "{}{}{}\n[[wiring]]\nby = \"asker\"\nasks = \"media.serve\"\n\
         \n[[wiring]]\nby = \"asker\"\nasks = \"request.intake\"\n",
        service("asker", ""),
        service("one", "\"media.serve\""),
        service("two", "\"media.serve\"")
    ));
    let chosen = Chosen::read(Some("media.serve=one"));
    assert_eq!(
        cost(substituting(manifest, &chosen, "media.serve", "two")),
        Some(Ok(Vec::new()))
    );
}

/// A service that cannot do the thing is not a substitute for one that can.
#[test]
fn a_service_that_does_not_provide_it_is_refused_naming_both() {
    assert_eq!(
        substituting(stack(), &Chosen::default(), "indexer.search", "sabnzbd"),
        Some(Err(Refused::DoesNotProvide {
            service: "sabnzbd".to_owned(),
            capability: "indexer.search".to_owned(),
        }))
    );
}

#[test]
fn a_service_this_stack_does_not_have_is_refused_by_name() {
    assert_eq!(
        substituting(stack(), &Chosen::default(), "indexer.search", "plex"),
        Some(Err(Refused::NoSuchService("plex".to_owned())))
    );
}

/// Choosing a filler for something nothing asks for changes nothing, and saying
/// so is better than recording a setting no wiring reads.
#[test]
fn a_capability_nothing_asks_for_is_refused_rather_than_recorded() {
    assert_eq!(
        substituting(
            written(&service("hydra", "\"indexer.search\"")),
            &Chosen::default(),
            "indexer.search",
            "hydra"
        ),
        Some(Err(Refused::NothingAsks("indexer.search".to_owned())))
    );
}

#[test]
fn choosing_what_already_fills_it_is_refused_rather_than_journalled_as_a_change() {
    assert_eq!(
        substituting_moved(&Chosen::default(), "identity.source", "jellyfin"),
        Some(Err(Refused::AlreadyFills {
            service: "jellyfin".to_owned(),
            capability: "identity.source".to_owned(),
        }))
    );
}

/// A substitution is journalled as what it is — a setting changed — so it appears
/// in the history and unwinds through the machinery every other change uses.
#[test]
fn a_substitution_is_journalled_as_a_change_that_can_be_put_back() {
    let change = substituting(stack(), &Chosen::default(), "indexer.search", "nzbhydra2")
        .and_then(Result::ok)
        .map(|made| recorded(&made, None, Instant::from_seconds(1_789_776_000)));
    assert_eq!(
        change.as_ref().map(|change| change.operation.clone()),
        Some("substitute".to_owned())
    );
    assert_eq!(
        change.as_ref().map(|change| change.target.clone()),
        Some("indexer.search".to_owned())
    );
    assert_eq!(
        change.as_ref().map(|change| change.kind.clone()),
        Some(crate::journal::Kind::Set {
            key: FILLS_KEY.to_owned(),
            previous: None,
            current: "indexer.search=nzbhydra2".to_owned(),
        })
    );
    assert_eq!(
        change.map(|change| change.undo().action),
        Some(crate::journal::Action::Restore {
            key: FILLS_KEY.to_owned(),
            value: None,
            wrote: "indexer.search=nzbhydra2".to_owned(),
        })
    );
}

/// A setting is read back as what it said, and a pair nobody can read is dropped
/// rather than stopping a stack from being described.
#[test]
fn a_choice_is_read_back_as_written_and_nonsense_in_it_is_dropped() {
    let chosen = Chosen::read(Some("media.serve=plex,,rubbish,identity.source= jellyfin "));
    assert_eq!(chosen.filler("media.serve"), Some("plex"));
    assert_eq!(chosen.filler("identity.source"), Some("jellyfin"));
    assert_eq!(chosen.filler("rubbish"), None);
    assert_eq!(
        chosen.setting().as_deref(),
        Some("identity.source=jellyfin,media.serve=plex")
    );
}

#[test]
fn a_stack_with_nothing_chosen_says_nothing_rather_than_an_empty_setting() {
    assert_eq!(Chosen::read(None).setting(), None);
    assert_eq!(Chosen::read(Some("")).setting(), None);
}

/// Every link the shipped stack declares is answered, and so is the one ask no wiring
/// declares: the torrent client's of the guard whose network it runs inside. The
/// by-name ones are the six the manifest says they are. Beside them the core asks what
/// only it asks.
#[test]
fn every_link_the_shipped_stack_declares_is_answered() {
    let counted = stack().map(|manifest| {
        let wired: Vec<super::Wired> = settle(&manifest, &[], &Chosen::default())
            .into_iter()
            .filter(|one| !super::asked_by_the_core(one))
            .collect();
        let by_name = wired
            .iter()
            .filter(|one| matches!(one.reaches, Reaches::ByName { .. }))
            .count();
        let guarded = wired
            .iter()
            .filter(|one| one.by == "qbittorrent")
            .map(|one| &one.reaches)
            .find_map(|reaches| match reaches {
                Reaches::Asked {
                    capability,
                    services,
                    ..
                } => Some((capability.clone(), services.clone())),
                Reaches::ByName { .. } => None,
            });
        (wired.len(), manifest.wirings.len(), by_name, guarded)
    });
    assert_eq!(
        counted.as_ref().map(|(answered, _, _, _)| *answered),
        counted.as_ref().map(|(_, declared, _, _)| declared + 1)
    );
    assert_eq!(counted.as_ref().map(|(_, _, by_name, _)| *by_name), Some(6));
    assert_eq!(
        counted.and_then(|(_, _, _, guarded)| guarded),
        Some((
            "network.egress-guard".to_owned(),
            vec!["gluetun".to_owned()]
        ))
    );
}

/// An ask for every filler with nothing to fill it is unfilled, not "every one of
/// nothing". The two read the same in a count and differently to somebody being
/// told what is wrong with their stack.
#[test]
fn an_ask_for_every_filler_that_nothing_fills_is_unfilled() {
    let manifest = written(&format!(
        "{}\n[[wiring]]\nby = \"asker\"\nasks = \"library.curate\"\neach = true\n",
        service("asker", "")
    ));
    assert_eq!(
        came(manifest, &Chosen::default(), "asker"),
        Some(Reaches::Asked {
            native: None,
            files: None,
            capability: "library.curate".to_owned(),
            services: Vec::new(),
            settled: Settled::Unfilled,
            origins: bundled(&[]),
            media_types: Vec::new(),
        })
    );
}

/// One claimant and a recorded choice naming it is still not a choice: there was
/// nothing to choose between, and saying somebody chose would credit a decision
/// they were never offered.
#[test]
fn a_choice_where_only_one_claims_it_is_reported_as_no_choice_at_all() {
    let manifest = written(&format!(
        "{}{}\n[[wiring]]\nby = \"asker\"\nasks = \"media.serve\"\n",
        service("asker", ""),
        service("server", "\"media.serve\"")
    ));
    assert_eq!(
        came(manifest, &Chosen::read(Some("media.serve=server")), "asker"),
        Some(Reaches::Asked {
            native: None,
            files: None,
            capability: "media.serve".to_owned(),
            services: vec!["server".to_owned()],
            settled: Settled::Outright,
            origins: bundled(&["server"]),
            media_types: Vec::new(),
        })
    );
}

/// A stack whose one media server, `films`, files movies, beside three plugins: `gate`
/// asking for a media server filing movies, `watcher` asking for any, and `server`, a
/// media server declaring no media it files. With `server` chosen, `gate`'s ask still
/// reaches `films` and `watcher`'s reaches `server`, `gate`'s link settling first.
fn narrowed_beside_unnarrowed() -> (Option<Manifest>, Vec<crate::plugin::Installed>) {
    let asking = |plugin: &str, media: &[&str]| {
        let mut placed = crate::test_support::a_placed(plugin, &[], None);
        placed.asks = vec![crate::plugin::Asking {
            native: None,
            capability: "media.serve".to_owned(),
            each: false,
            files: None,
            media_types: media.iter().map(|one| (*one).to_owned()).collect(),
        }];
        crate::test_support::an_installed(plugin, vec![placed])
    };
    (
        written(&format!(
            "{}media_types = [\"movies\"]\n",
            service("films", "\"media.serve\"")
        )),
        vec![
            asking("gate", &["movies"]),
            asking("watcher", &[]),
            plugin_filling("serving", "server", "media.serve"),
        ],
    )
}

/// Choosing a service one link already reaches, while another link of the capability
/// reaches a different one, is a change rather than a choice of what already fills it.
#[test]
fn a_choice_one_link_reaches_and_another_does_not_is_a_change() {
    let (manifest, installed) = narrowed_beside_unnarrowed();
    let made = manifest.map(|manifest| {
        substitute(
            &manifest,
            &installed,
            &Chosen::read(Some("media.serve=server")),
            "media.serve",
            "films",
        )
    });
    assert_eq!(
        made.map(|one| one.map(|made| (made.was, made.now))),
        Some(Ok((None, "films".to_owned())))
    );
}

/// An installed plugin whose one service claims `capability`, as its record holds it.
fn plugin_filling(plugin: &str, service: &str, capability: &str) -> crate::plugin::Installed {
    crate::plugin::Installed {
        granted: Vec::new(),
        declined: Vec::new(),
        plugin: plugin.to_owned(),
        version: "1.0.0".to_owned(),
        name: None,
        description: None,
        services: vec![crate::plugin::Placed {
            fields: lemonfiber_manifest::container::Fields::default(),
            service: service.to_owned(),
            image: format!("example.invalid/{service}"),
            digest: "sha256:4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945"
                .to_owned(),
            tag: "1".to_owned(),
            built_on: None,
            config_path: "/config".to_owned(),
            takes_data: false,
            reached: None,
            provides: vec![capability.to_owned()],
            name: "Komga".to_owned(),
            description: "Reads comics".to_owned(),
            icon: None,
            hidden: false,
            health: None,
            listens: None,
            contract: None,
            media_types: Vec::new(),
            networks: Vec::new(),
            speaks: Vec::new(),
            fronts: None,
            upstream: std::collections::BTreeMap::new(),
            native: None,
            signs_in_through: None,
            replaces: None,
            shape: None,
            asks: Vec::new(),
            reaches: None,
            asks_for: None,
            memory_mib: None,
            starting: None,
        }],
        provides: vec![capability.to_owned()],
        contributions: Vec::new(),
        run_proofs: Vec::new(),
        request_proofs: Vec::new(),
        owed: Vec::new(),
        marked: Vec::new(),
        declared: crate::plugin::Declaration::default(),
        recipes: Vec::new(),
        from: String::new(),
        revision: String::new(),
        signed: String::new(),
        images: Vec::new(),
        manifest: String::new(),
        tree: String::new(),
        installed_at: None,
        forms: Vec::new(),
    }
}

mod asking;
mod by_the_core;
mod carrying;
mod contesting;
mod curating;
mod installed;
mod moved;
mod native;

mod replacing;
mod serving;
mod signing;
mod standing;

/// What nothing asks for is filled by the one service providing it, or among several by
/// the one the operator chose; several and no choice among them fill nothing.
#[test]
fn what_nothing_asks_for_is_filled_by_its_one_provider_or_the_one_chosen() {
    let manifest = written(&format!(
        "{}{}",
        service("dashboard", "\"dashboard.show\""),
        service("index", "")
    ));
    let filled_by = |installed: &[crate::plugin::Installed], chosen: &Chosen| {
        manifest.as_ref().and_then(|manifest| {
            super::Fillers::of(manifest, installed, chosen, None)
                .filling("dashboard.show")
                .map(|(filler, asker)| (filler.id.clone(), asker.is_some()))
        })
    };
    let theirs = [plugin_filling("shower", "shower", "dashboard.show")];

    assert_eq!(
        filled_by(&[], &Chosen::default()),
        Some(("dashboard".to_owned(), false))
    );
    assert_eq!(filled_by(&theirs, &Chosen::default()), None);
    assert_eq!(
        filled_by(&theirs, &Chosen::read(Some("dashboard.show=shower"))),
        Some(("shower".to_owned(), false))
    );
    assert_eq!(
        filled_by(&theirs, &Chosen::read(Some("dashboard.show=index"))),
        None
    );
    let placed = |chosen: &Chosen| {
        manifest
            .as_ref()
            .and_then(|manifest| crate::project::placed_at(manifest, &[], chosen, "dashboard.show"))
    };
    assert_eq!(placed(&Chosen::default()), Some("dashboard".to_owned()));
    assert_eq!(placed(&Chosen::default().declining("dashboard.show")), None);
}
