use super::{named, named_ones, unknown};
use crate::credential::{Held, Origin, Settled, State};

/// Two lines to look up between.
fn inventory() -> Vec<Held> {
    vec![
        line("qBittorrent web UI password", "QBITTORRENT_PASSWORD"),
        line("Sonarr API key", "SONARR_API_KEY"),
    ]
}

fn line(name: &str, setting: &str) -> Held {
    Held {
        name: name.to_owned(),
        setting: setting.to_owned(),
        consumers: Vec::new(),
        location: "somewhere".to_owned(),
        origin: Origin::Lemonfiber,
        from: crate::origin::Origin::Bundled,
        state: State::Active,
        fingerprint: None,
        advisory: None,
    }
}

#[test]
fn a_name_typed_exactly_as_it_is_printed_finds_its_line() {
    let held = inventory();
    let found = named(&held, "qBittorrent web UI password");

    assert_eq!(
        found.map(|one| one.setting.as_str()),
        Some("QBITTORRENT_PASSWORD")
    );
}

#[test]
fn the_setting_it_is_recorded_under_finds_it_too() {
    let held = inventory();
    let found = named(&held, "sonarr_api_key");

    assert_eq!(found.map(|one| one.name.as_str()), Some("Sonarr API key"));
}

#[test]
fn a_word_out_of_the_name_finds_it_without_the_rest_of_the_sentence() {
    let held = inventory();
    let found = named(&held, "  QBITTORRENT  ");

    assert_eq!(
        found.map(|one| one.name.as_str()),
        Some("qBittorrent web UI password")
    );
}

#[test]
fn nothing_typed_names_nothing_rather_than_the_first_line() {
    let held = inventory();
    assert!(named(&held, "   ").is_none());
}

#[test]
fn a_name_nothing_answers_to_finds_nothing() {
    let held = inventory();
    assert!(named(&held, "the wifi password").is_none());
}

#[test]
fn a_name_nothing_answers_to_is_told_what_would_have_been_accepted() {
    let held = inventory();
    let stopped = unknown("the wifi password", &named_ones(&held));

    assert!(stopped.kept_the_existing());
    assert!(stopped.consumers.is_empty());
    assert_eq!(
        stopped.settled,
        Settled::Unknown {
            known: vec![
                "qBittorrent web UI password".to_owned(),
                "Sonarr API key".to_owned(),
            ],
        }
    );
}

/// **A grant whose service is passed over is listed as neither held nor waiting.** The
/// curator a plugin brings is gone while that plugin is not installed, so the grant of its
/// credential to another plugin has lapsed and the inventory leaves it out.
#[test]
fn a_lapsed_grant_is_left_out_of_the_inventory() {
    let Ok(stack) = lemonfiber_manifest::Manifest::from_toml(lemonfiber_bundled::STACK) else {
        return;
    };
    let ctx = crate::test_support::a_context().build();
    let kept = crate::test_support::an_installed(
        "kept",
        vec![crate::test_support::a_placed(
            "kept",
            &["library.curate"],
            Some(8990),
        )],
    );
    let wired = crate::wiring::Fillers::of(
        &stack,
        std::slice::from_ref(&kept),
        &crate::wiring::Chosen::default(),
        None,
    )
    .numbered(crate::app::targets::ordinals(&ctx));
    let mut reader = crate::test_support::a_crossing_reader();
    reader.granted = vec![crate::plugin::Grant {
        credential: wired
            .service("kept")
            .and_then(|one| wired.credential(one))
            .unwrap_or_default(),
        owner: crate::plugin::Owner::Service("kept".to_owned()),
        ..crate::test_support::a_grant()
    }];
    let installed = vec![reader];

    let listed = crate::credential::Inventory::of(Vec::new()).granting(&installed, Vec::new());
    let read = super::granted(
        &ctx,
        &stack,
        &installed,
        crate::credential::Inventory::of(Vec::new()),
    );

    let of_kept = |grants: &[crate::credential::Granted]| {
        grants
            .iter()
            .filter(|one| one.of.as_deref() == Some("kept"))
            .count()
    };
    assert_eq!(of_kept(&listed.grants), 1, "{listed:?}");
    assert_eq!(of_kept(&read.grants), 0, "{read:?}");
}

/// The media server's certificate is not replaced while the data location that server mounts
/// is not there, since it could not start again to present the new one.
#[tokio::test]
async fn a_certificate_is_not_replaced_where_its_media_server_could_not_start_again() {
    let Ok(stack) = crate::test_support::stack().manifest() else {
        unreachable!("the carried stack has a manifest");
    };
    let installed: Vec<_> = crate::test_support::media::moved().into_iter().collect();
    let chosen = crate::wiring::Chosen::default();
    let fillers = crate::wiring::Fillers::of(&stack, &installed, &chosen, None);
    let runner = std::sync::Arc::new(crate::test_support::Recording::answering(Ok(
        crate::test_support::spoke(""),
    )));
    let mut ctx = crate::test_support::a_context()
        .runner(runner.clone())
        .engine(std::sync::Arc::new(
            crate::test_support::Reporting::holding(
                &["jellyfin"],
                crate::ports::docker::Lifecycle::Running,
                crate::ports::docker::Health::Healthy,
            ),
        ))
        .build();
    crate::test_support::drive_gone(&mut ctx);
    let certificate = line(super::certifying::NAME, super::certifying::SETTING);

    let answered = super::replacing(
        &ctx,
        vec![certificate],
        (super::certifying::SETTING, None),
        super::Reaching {
            services: &stack.services,
            fillers: &fillers,
            installed: &installed,
        },
    )
    .await;

    let rotated = answered.ok().and_then(|inventory| inventory.rotated);
    assert!(
        rotated.as_ref().is_some_and(|one| one.offer.is_none()
            && matches!(&one.settled, Settled::Refused { detail }
                if detail.contains("/Volumes/media is not there")
                    && detail.contains("Nothing was replaced"))),
        "{rotated:?}"
    );
    assert!(runner.seen().is_empty(), "{:?}", runner.seen());
}
