use super::{decided, lapsing, lapsing_across, renamed};
use crate::instant::Instant;
use crate::plugin::Grant;

/// A grant of `credential`, `of`'s, for `serves`, carried for the ask of `asks` where one
/// is named, approved at `at` where it was.
fn a_grant(credential: &str, of: &str, asks: Option<&str>, at: Option<u64>) -> Grant {
    Grant {
        credential: credential.to_owned(),
        of: of.to_owned(),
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
            of: (*service).to_owned(),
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
                of: "gone".to_owned(),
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
