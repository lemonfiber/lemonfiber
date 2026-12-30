//! A household on Emby with another media server installed beside it.

use super::*;

/// Emby chosen beside a media server answering in Jellyfin's API, with the request service
/// signing a household in through Jellyfin alone.
fn beside_one_that_fits(project: &std::path::Path) -> crate::wiring::Fillers {
    let requests = signing_in_through(&["jellyfin"]);
    beside_another(project, requests.into_iter().chain([emby_gate()]))
}

/// Emby chosen beside a media server answering in Jellyfin's API, with `rest` installed too.
fn beside_another(
    project: &std::path::Path,
    rest: impl IntoIterator<Item = crate::plugin::Installed>,
) -> crate::wiring::Fillers {
    let other = crate::test_support::a_contracted_media_server(Some(
        lemonfiber_manifest::ApiKind::Jellyfin.name(),
    ));
    let installed: Vec<_> = embied().into_iter().chain([other]).chain(rest).collect();
    let trusted: Vec<_> = beside_the_bundle(&GATE_TRUSTED)
        .into_iter()
        .chain(crate::test_support::first_party("contracted"))
        .collect();
    let unchosen = crate::wiring::Chosen::default();
    let chosen = unchosen.recorded(&unchosen.with("identity.source", media::MOVED.adapter));
    crate::test_support::stack_fillers_choosing(
        services(),
        &installed,
        (Some(project), &trusted),
        &chosen,
    )
}

/// Where no gate stands between them, a request service has moved only where it reaches a media
/// server installed here: any other address may be the chosen server under another name.
#[tokio::test]
async fn without_a_gate_only_another_installed_media_server_is_one_the_household_left() {
    for (name, elsewhere) in [("another", false), ("elsewhere", true)] {
        let (at, env) = project(&format!("emby-moved-ungated-{name}"));
        let fillers = beside_another(&at, REQUESTS.installed().map(saying_who_is_due));
        let other = fillers
            .services()
            .filter_map(|filler| crate::app::targets::MediaServer::at(&fillers, filler))
            .find(|one| one.id() != SERVER)
            .and_then(|one| one.pairing);
        let Some(other) = other else {
            unreachable!("another media server is installed");
        };
        let host = if elsewhere {
            "elsewhere".to_owned()
        } else {
            other.at.host.clone()
        };
        let from = Endpoint {
            host,
            port: other.at.port,
            base: String::new(),
        };
        let http = but(
            vec![
                (
                    requests::intake("minted_as"),
                    vec![requests::answered(&"Seerr")],
                ),
                (media::serve("mint"), vec![media::answered(&KEY)]),
            ],
            (
                requests::answered(&true),
                from,
                requests::taken(),
                vec![media::taken()],
            ),
        );
        let (ctx, _) = emby_ctx((&at, env), holding_emby(), http.clone());

        let wirings = seeded_beside(&ctx, fillers).await;

        let pointed: Vec<Endpoint> = requests::told(&http.requests(), "link_media_server", "at");
        assert_eq!(
            pointed
                .iter()
                .map(|at| at.host.as_str())
                .collect::<Vec<_>>(),
            if elsewhere { vec![] } else { vec![SERVER] },
            "{name}: {wirings:?}"
        );
        assert_eq!(password(&wirings), Some(&State::Wired), "{name}");
    }
}

/// The failure offers the command that chooses each service that would let the household ask.
#[tokio::test]
async fn a_media_server_that_would_let_the_household_ask_is_offered_by_its_command() {
    let http = coming(requests::taken(), vec![media::taken()]);
    let (at, env) = project("emby-unsigned-offered");
    let (ctx, _) = emby_ctx((&at, env), holding_emby(), http.clone());

    let wirings = seeded_beside(&ctx, beside_one_that_fits(&at)).await;

    let offered = format!(
        "Choose another: lemonfiber wiring fill identity.source {}",
        crate::test_support::MEDIA_ADAPTER
    );
    assert!(
        matches!(identity(&wirings), Some(State::Failed { detail }) if detail.contains(&offered)),
        "{wirings:?}"
    );
    assert!(handed(&http).is_empty());
}
