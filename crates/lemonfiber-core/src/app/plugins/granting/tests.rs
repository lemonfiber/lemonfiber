use super::lapses::lapsing_across;
use super::{asked, decided, given_since, lapsing, readers, removed_with, renamed, unkept};
use crate::instant::Instant;
use crate::plugin::Grant;

/// A grant of `credential`, `of`'s, for `serves`, carried for the ask of `asks` where one
/// is named, approved at `at` where it was.
fn a_grant(credential: &str, of: &str, asks: Option<&str>, at: Option<u64>) -> Grant {
    Grant {
        credential: credential.to_owned(),
        owner: crate::plugin::Owner::Service(of.to_owned()),
        serves: "library.curate".to_owned(),
        asks: asks.map(str::to_owned),
        at: at.map(Instant::from_seconds),
    }
}

/// **An update names only what no grant held covers, and every secret's grant again.** A
/// held grant covering what an ask would carry is kept as it was approved; the same setting
/// of another service is named, since a grant is for one service's credential; a secret's
/// grant is named again; and a held grant for what the new version no longer asks is in
/// neither.
#[test]
fn an_update_names_what_no_grant_held_covers_and_keeps_what_one_does() {
    let held = vec![
        a_grant(
            "LIBRARY_CURATE_TV_API_KEY",
            "sonarr",
            Some("finder"),
            Some(1),
        ),
        a_grant("DOWNLOAD_TORRENT_PASSWORD", "qbittorrent", None, Some(2)),
        a_grant(
            "LIBRARY_CURATE_MOVIES_API_KEY",
            "radarr",
            Some("finder"),
            Some(3),
        ),
    ];
    let asking = vec![
        a_grant("DOWNLOAD_TORRENT_PASSWORD", "qbittorrent", None, None),
        a_grant("LIBRARY_CURATE_TV_API_KEY", "sonarr", Some("finder"), None),
        a_grant("LIBRARY_CURATE_TV_API_KEY", "medusa", Some("finder"), None),
        a_grant(
            "LIBRARY_CURATE_BOOKS_API_KEY",
            "readarr",
            Some("finder"),
            None,
        ),
    ];

    let (named, kept) = renamed(asking, &held);

    assert_eq!(
        named,
        vec![
            a_grant("DOWNLOAD_TORRENT_PASSWORD", "qbittorrent", None, None),
            a_grant("LIBRARY_CURATE_TV_API_KEY", "medusa", Some("finder"), None),
            a_grant(
                "LIBRARY_CURATE_BOOKS_API_KEY",
                "readarr",
                Some("finder"),
                None
            ),
        ]
    );
    assert_eq!(
        kept,
        vec![a_grant(
            "LIBRARY_CURATE_TV_API_KEY",
            "sonarr",
            Some("finder"),
            Some(1)
        )]
    );
}

/// **Each credential named is granted as approved or refused as declined.** What is
/// approved is stamped with the act; what is declined is recorded unstamped, approved by
/// nobody.
#[test]
fn what_is_approved_is_granted_and_what_is_declined_is_recorded_as_declined() {
    let named = vec![
        a_grant("LIBRARY_CURATE_TV_API_KEY", "sonarr", Some("finder"), None),
        a_grant(
            "LIBRARY_CURATE_MOVIES_API_KEY",
            "radarr",
            Some("finder"),
            None,
        ),
    ];
    let consent = crate::app::plugins::Consent {
        agreement: Some("offer".to_owned()),
        approved: vec!["LIBRARY_CURATE_TV_API_KEY@comics".to_owned()],
        declined: vec!["LIBRARY_CURATE_MOVIES_API_KEY@comics".to_owned()],
        inputs: crate::app::plugins::Inputs::default(),
    };

    let (given, refused) = decided("comics", &named, &consent, Some(Instant::from_seconds(9)));

    assert_eq!(
        given,
        vec![a_grant(
            "LIBRARY_CURATE_TV_API_KEY",
            "sonarr",
            Some("finder"),
            Some(9)
        )]
    );
    assert_eq!(
        refused,
        vec![a_grant(
            "LIBRARY_CURATE_MOVIES_API_KEY",
            "radarr",
            Some("finder"),
            None
        )]
    );
}

/// **A grant is for one service's credential.** Giving a plugin the same setting of
/// another service is a grant of its own beside the first, and the grant given takes the
/// place of the decline of that credential the record kept.
#[test]
fn a_grant_is_held_by_its_setting_and_its_service() {
    let mut one = crate::test_support::an_installed("comics", Vec::new());
    one.granted = vec![a_grant(
        "LIBRARY_CURATE_TV_API_KEY",
        "sonarr",
        Some("finder"),
        Some(1),
    )];
    one.declined = vec![a_grant(
        "LIBRARY_CURATE_TV_API_KEY",
        "medusa",
        Some("finder"),
        None,
    )];
    let mut register = crate::plugin::Register::default();
    assert!(register.record(one).is_ok());

    let replacing = a_grant(
        "LIBRARY_CURATE_TV_API_KEY",
        "medusa",
        Some("finder"),
        Some(2),
    );
    assert!(register.regrant("comics", &replacing, true));
    assert!(!register.regrant("comics", &replacing, true));

    let held = register.holds("comics");
    assert_eq!(held.map(|one| one.granted.len()), Some(2));
    assert_eq!(held.map(|one| one.declined.is_empty()), Some(true));
}

/// The reader holding `granted`, a grant of each of `of`'s curator key.
fn holding(of: &[&str]) -> Vec<crate::plugin::Installed> {
    let mut reader = crate::test_support::a_crossing_reader();
    reader.granted = of
        .iter()
        .map(|service| Grant {
            owner: crate::plugin::Owner::Service((*service).to_owned()),
            ..crate::test_support::a_grant()
        })
        .collect();
    vec![reader]
}

/// **A grant ends where the service whose credential it carries is not the one holding
/// it.** The series curator's key granted as the series curator's is held; the same setting
/// granted as a service the stack does not hold, as a release before kept a grant whose
/// service was later removed, lapses.
#[test]
fn a_grant_lapses_where_its_service_is_gone() {
    let Ok(stack) = lemonfiber_manifest::Manifest::from_toml(lemonfiber_bundled::STACK) else {
        return;
    };
    let chosen = crate::wiring::Chosen::default();
    let ctx = crate::test_support::a_context().build();

    assert!(lapsing(&ctx, &stack, &holding(&["sonarr"]), &chosen).is_empty());
    assert_eq!(
        lapsing(&ctx, &stack, &holding(&["gone"]), &chosen),
        vec![(
            "reader".to_owned(),
            Grant {
                owner: crate::plugin::Owner::Service("gone".to_owned()),
                ..crate::test_support::a_grant()
            }
        )]
    );
}

/// **What lapsed before an act ends with it, once.** A grant lapsing before the act and
/// still held after it ends with the act, named once however often it lapses; one the act
/// itself takes away is not named again.
#[test]
fn a_grant_lapsing_before_an_act_ends_with_it_once() {
    let Ok(stack) = lemonfiber_manifest::Manifest::from_toml(lemonfiber_bundled::STACK) else {
        return;
    };
    let chosen = crate::wiring::Chosen::default();
    let ctx = crate::test_support::a_context().build();
    let stale = holding(&["gone"]);

    assert_eq!(
        lapsing_across(&ctx, &stack, (&stale, &stale), (&chosen, &chosen)).len(),
        1
    );
    assert!(lapsing_across(&ctx, &stack, (&stale, &[]), (&chosen, &chosen)).is_empty());
    assert!(lapsing_across(
        &ctx,
        &stack,
        (&stale, &holding(&["sonarr"])),
        (&chosen, &chosen)
    )
    .is_empty());
}

/// **A grant lapsed before an act ends with it though the act brings its service back.**
/// The grant of a curator a plugin brings lapses while that plugin is not installed, and
/// still ends with the act that installs it.
#[test]
fn a_grant_lapsed_before_an_act_ends_though_the_act_brings_its_service_back() {
    let Ok(stack) = lemonfiber_manifest::Manifest::from_toml(lemonfiber_bundled::STACK) else {
        return;
    };
    let chosen = crate::wiring::Chosen::default();
    let ctx = crate::test_support::a_context().build();
    let kept = crate::test_support::an_installed(
        "kept",
        vec![crate::test_support::a_placed(
            "kept",
            &["library.curate"],
            Some(8990),
        )],
    );
    let wired = crate::wiring::Fillers::of(&stack, std::slice::from_ref(&kept), &chosen, None)
        .numbered(crate::app::targets::ordinals(&ctx));
    let credential = wired.service("kept").and_then(|one| wired.credential(one));
    assert!(credential.is_some());
    let mut reader = crate::test_support::a_crossing_reader();
    reader.granted = vec![Grant {
        credential: credential.unwrap_or_default(),
        owner: crate::plugin::Owner::Service("kept".to_owned()),
        ..crate::test_support::a_grant()
    }];
    let before = vec![reader.clone()];
    let after = vec![reader, kept];

    assert_eq!(lapsing(&ctx, &stack, &before, &chosen).len(), 1);
    assert!(lapsing(&ctx, &stack, &after, &chosen).is_empty());
    assert_eq!(
        lapsing_across(&ctx, &stack, (&before, &after), (&chosen, &chosen)),
        lapsing(&ctx, &stack, &before, &chosen)
    );
}

/// **Removing a plugin ends its own grants, as its reading states them.**
#[test]
fn removing_a_plugin_ends_its_own_grants() {
    let Ok(stack) = lemonfiber_manifest::Manifest::from_toml(lemonfiber_bundled::STACK) else {
        return;
    };
    let ctx = crate::test_support::a_context().build();
    let mut going = crate::test_support::a_crossing_reader();
    going.granted = vec![crate::test_support::a_grant()];
    let mut held = crate::plugin::Register::default();
    assert!(held.record(going.clone()).is_ok());

    let (lapsing, ended) = removed_with(&ctx, &stack, &held, &going);

    assert!(lapsing.is_empty(), "{lapsing:?}");
    assert_eq!(
        ended,
        vec![crate::credential::Ended::of(
            "reader",
            &crate::test_support::a_grant()
        )]
    );
}

/// **An update ends each grant its new version holds nothing alike.** A grant held again,
/// approved anew, is not ended.
#[test]
fn an_update_ends_each_grant_its_new_version_holds_nothing_alike() {
    let mut was = crate::test_support::a_crossing_reader();
    was.granted = vec![
        a_grant(
            "LIBRARY_CURATE_TV_API_KEY",
            "sonarr",
            Some("finder"),
            Some(1),
        ),
        a_grant("DOWNLOAD_TORRENT_PASSWORD", "qbittorrent", None, Some(2)),
    ];
    let still = vec![a_grant(
        "LIBRARY_CURATE_TV_API_KEY",
        "sonarr",
        Some("finder"),
        Some(3),
    )];

    assert_eq!(
        unkept(&was, &still),
        vec![crate::credential::Ended::of(
            "reader",
            &a_grant("DOWNLOAD_TORRENT_PASSWORD", "qbittorrent", None, Some(2))
        )]
    );
}

/// **An undone update gives each grant the version coming back holds that the other did not.**
#[test]
fn a_version_put_back_is_given_what_the_other_held_nothing_alike() {
    let mut now = crate::test_support::a_crossing_reader();
    let (kept, back) = (
        a_grant("LIBRARY_CURATE_TV_API_KEY", "sonarr", None, Some(1)),
        a_grant("DOWNLOAD_TORRENT_PASSWORD", "qbittorrent", None, Some(2)),
    );
    now.granted = vec![kept.clone(), back.clone()];

    assert_eq!(
        given_since(&now, &[kept]),
        vec![crate::credential::Granted::of("reader", &back)]
    );
}

/// **What a third-party plugin's ask would carry is asked for, by the service that asks.**
/// Installing a plugin whose finder asks for a curator another plugin brings asks a grant
/// of that curator's key for the finder's ask, unapproved. The stack's own curators, which
/// name no API of their own to be connected in, carry nothing over this ask.
#[test]
fn what_an_ask_would_carry_is_asked_for_by_the_service_that_asks() {
    let Ok(stack) = lemonfiber_manifest::Manifest::from_toml(lemonfiber_bundled::STACK) else {
        return;
    };
    let ctx = crate::test_support::a_context().build();
    let mut curator = crate::test_support::a_placed("kept", &["library.curate"], Some(8990));
    curator.native = Some("servarr".to_owned());
    curator.media_types = vec!["tv".to_owned()];
    let kept = crate::test_support::an_installed("kept", vec![curator]);
    let mut finder = crate::test_support::a_placed("finder", &[], Some(9797));
    finder.speaks = vec![lemonfiber_contract::spoken(
        lemonfiber_contract::capabilities::subtitles::fetch::CAPABILITY,
        lemonfiber_contract::capabilities::subtitles::fetch::MAJOR,
    )];
    finder.asks = vec![crate::plugin::Asking {
        capability: "library.curate".to_owned(),
        each: true,
        native: None,
        files: None,
        media_types: Vec::new(),
    }];
    let comics = crate::test_support::an_installed("comics", vec![finder]);
    let wired = crate::wiring::Fillers::of(
        &stack,
        &[kept.clone(), comics.clone()],
        &crate::wiring::Chosen::default(),
        None,
    )
    .numbered(crate::app::targets::ordinals(&ctx));
    let credential = wired.service("kept").and_then(|one| wired.credential(one));
    assert!(credential.is_some());

    assert_eq!(
        asked(&ctx, &stack, &[kept], &comics, &[]),
        vec![Grant {
            credential: credential.unwrap_or_default(),
            owner: crate::plugin::Owner::Service("kept".to_owned()),
            serves: "library.curate".to_owned(),
            asks: Some("finder".to_owned()),
            at: None,
        }]
    );
}

/// The operator's Usenet login granted to the Usenet client's plugin, approved at `at`.
fn the_login_granted(at: Option<u64>) -> Grant {
    Grant {
        credential: crate::config::PROVIDER_PASS_KEY.to_owned(),
        owner: crate::plugin::Owner::Operator,
        serves: lemonfiber_contract::capabilities::download::usenet::CAPABILITY.to_owned(),
        asks: Some(crate::test_support::usenet::PLUGIN.to_owned()),
        at: at.map(Instant::from_seconds),
    }
}

/// **A third-party Usenet client asks for the operator's login by name.** Installing a
/// plugin whose service would fill `download.usenet` names `USENET_PASS@<plugin>` as the
/// operator's own, for the client it would be handed to, whether or not a login is held;
/// the same plugin trusted as first-party asks nothing.
#[test]
fn a_third_party_usenet_client_asks_for_the_operators_login() {
    let (Ok(stack), Some(client)) = (
        lemonfiber_manifest::Manifest::from_toml(lemonfiber_bundled::STACK),
        crate::test_support::usenet::moved(),
    ) else {
        return;
    };
    let ctx = crate::test_support::a_context().build();

    let asking = asked(&ctx, &stack, &[], &client, &[]);

    assert!(asking.contains(&the_login_granted(None)), "{asking:?}");
    assert_eq!(
        the_login_granted(None).approval(crate::test_support::usenet::PLUGIN),
        "USENET_PASS@sabnzbd"
    );
    assert!(asked(
        &ctx,
        &stack,
        &[],
        &client,
        crate::plugin::first_party::EMBEDDED
    )
    .is_empty());
}

/// **An operator's grant ends once its plugin fills nothing it is handed for.** The
/// login granted to the Usenet client's plugin holds while that plugin's client fills
/// `download.usenet`, and lapses on a plugin with no Usenet client.
#[test]
fn an_operators_grant_lapses_once_its_plugin_fills_nothing_it_is_handed_for() {
    let (Ok(stack), Some(mut client)) = (
        lemonfiber_manifest::Manifest::from_toml(lemonfiber_bundled::STACK),
        crate::test_support::usenet::moved(),
    ) else {
        return;
    };
    let chosen = crate::wiring::Chosen::default();
    let ctx = crate::test_support::a_context().build();
    client.granted = vec![the_login_granted(Some(1))];
    let mut reader = crate::test_support::a_crossing_reader();
    reader.granted = vec![the_login_granted(Some(1))];

    assert!(lapsing(&ctx, &stack, &[client], &chosen).is_empty());
    assert_eq!(
        lapsing(&ctx, &stack, &[reader], &chosen),
        vec![("reader".to_owned(), the_login_granted(Some(1)))]
    );
}

/// **An update keeps an operator's grant it still covers.** The login granted before is
/// kept as it was approved, not named again.
#[test]
fn an_update_keeps_the_operators_grant_it_still_covers() {
    let (named, kept) = renamed(vec![the_login_granted(None)], &[the_login_granted(Some(4))]);

    assert!(named.is_empty(), "{named:?}");
    assert_eq!(kept, vec![the_login_granted(Some(4))]);
}

/// **The operator's own credential restarts no service.** It crosses over a contract and
/// never in an environment, so granting or revoking it restarts none of a plugin's
/// services, while another service's credential restarts each service reading its secret.
#[test]
fn the_operators_credential_restarts_no_service_reading_a_secret() {
    let reader = crate::test_support::a_crossing_reader();

    assert!(readers(&reader, &the_login_granted(None)).is_empty());
    assert_eq!(
        readers(&reader, &crate::test_support::a_grant()),
        vec!["reader", "reader-worker"]
    );
}

/// Letting a service reach the core starts that service again, and none the plugin does not
/// bring.
#[test]
fn letting_a_service_reach_the_core_restarts_it_alone() {
    use crate::test_support::letting::{a_renderer, letting, RENDERER_ADAPTER};

    assert_eq!(
        readers(&a_renderer(), &letting(RENDERER_ADAPTER, None)),
        [RENDERER_ADAPTER]
    );
    assert!(readers(&a_renderer(), &letting("elsewhere", None)).is_empty());
}
