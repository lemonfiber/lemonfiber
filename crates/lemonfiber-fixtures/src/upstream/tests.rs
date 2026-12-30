use lemonfiber_ports::media::preset::Preset;
use lemonfiber_ports::media::Kind;
use lemonfiber_ports::service::{
    AppKeys, Catalogued, Clearing, CuratorId, CustomFormats, Deletion, IdentitySource, MediaServer,
    Profiled, Protocol, QualityProfile, Recounting, RegisteredTarget, Requests, Subtitles, Syncing,
    TargetFiling, Watched,
};

use super::subtitles::WatchingNothing;
use super::*;

/// What the upstream is told is written down in order, and what it answers names what it
/// was asked about.
#[tokio::test]
async fn what_the_upstream_is_told_is_written_down_and_its_answers_name_what_was_asked() {
    let upstream = Upstream::default();
    let source = IdentitySource {
        at: "http://media:8096".to_owned(),
        protocol: Protocol("jellyfin".to_owned()),
        credential: None,
        members_sign_in: false,
    };
    let watched = Watched {
        which: Kind::Tv,
        host: "curator".to_owned(),
        port: 8989,
        api_key: "key".to_owned(),
    };

    assert!(upstream.replace_admin_password("secret").await.is_ok());
    assert!(upstream.establish(&source).await.is_ok());
    assert!(upstream.watch(&watched).await.is_ok());
    assert!(upstream
        .events(Some("http://media"), None, Some("key"), Some(30))
        .await
        .is_ok_and(|heard| heard.is_some_and(|heard| heard.every == Some(30))));
    assert!(upstream
        .events(None, Some("pin"), None, None)
        .await
        .is_ok_and(|heard| heard.is_none()));
    assert_eq!(
        upstream.operations(),
        ["rotated", "establish", "watch", "events", "events"]
    );

    assert!(upstream
        .minted_as()
        .await
        .is_ok_and(|minted| minted == "Seerr"));
    assert!(upstream
        .astray("lemonfiber")
        .await
        .is_ok_and(|astray| astray.iter().all(|one| one.name == "lemonfiber")));
    assert!(upstream
        .account("lemonfiber")
        .await
        .is_ok_and(|account| account.username == "lemonfiber"));
    assert!(upstream
        .listed_as()
        .await
        .is_ok_and(|server| !server.name.is_empty()));
    assert!(WatchingNothing.watch(&watched).await.is_ok());
}

/// The upstream as a request service names what a target fetches at, and writes down a
/// target refiled.
#[tokio::test]
async fn a_target_is_named_fetching_at_one_profile_and_its_refiling_is_written_down() {
    let upstream = Upstream::default();
    let held = RegisteredTarget {
        id: "1".to_owned(),
        at: super::request::endpoint("series"),
        key: "series-key".to_owned(),
        kind: Kind::Tv,
    };

    let filing = TargetFiling {
        profile: QualityProfile {
            id: 1,
            name: "Any".to_owned(),
        },
        folder: "/data/media/tv".to_owned(),
    };

    assert!(upstream
        .fulfilment_target_filing(&held)
        .await
        .is_ok_and(|held| held == filing));
    assert!(upstream
        .refile_fulfilment_target(&held, &filing)
        .await
        .is_ok());
    assert_eq!(upstream.operations(), ["refile"]);
}

/// The upstream as a curator answers its scores and what a release matches, and as a
/// quality sync what the catalogue gives, writing down what it removes and was asked.
/// The upstream as a curator holds no file of a title, and deletes each file it is named,
/// writing down what it was asked.
#[tokio::test]
async fn the_upstream_holds_no_file_and_deletes_each_it_is_named_writing_down_the_ask() {
    let upstream = Upstream::default();
    assert!(upstream
        .files(Kind::Movies, &CuratorId::from(7))
        .await
        .is_ok_and(|files| files.is_empty()));
    assert!(upstream
        .delete_files(
            Kind::Tv,
            &CuratorId::from(9),
            &[CuratorId::from(70), CuratorId::from(71)],
        )
        .await
        .is_ok_and(|deleted| deleted
            .iter()
            .map(|file| (file.id.clone(), file.came_to))
            .eq([
                (CuratorId::from(70), Deletion::Deleted),
                (CuratorId::from(71), Deletion::Deleted)
            ])));
    assert_eq!(upstream.operations(), ["files", "delete"]);
}

#[tokio::test]
async fn the_upstream_answers_scores_and_the_catalogue_and_writes_down_what_it_removes() {
    let upstream = Upstream::default();
    let profiled = Profiled {
        which: Kind::Tv,
        host: "curator".to_owned(),
        port: 8989,
        api_key: "key".to_owned(),
        preset: Preset::Balanced,
    };

    assert!(upstream
        .custom_formats()
        .await
        .is_ok_and(|held| held.formats.len() == 1 && held.profiles.len() == 1));
    assert!(upstream.remove_custom_format(2).await.is_ok());
    assert!(upstream
        .matched("A.Release.1080p")
        .await
        .is_ok_and(|matched| matched.profile == Some(1)));
    assert!(upstream
        .intended(&profiled)
        .await
        .is_ok_and(|read| matches!(read, Catalogued::Read { .. })));
    assert_eq!(upstream.operations(), ["remove", "matched", "intended"]);
}

#[tokio::test]
async fn the_upstream_as_a_subtitle_finder_answers_and_writes_down_what_it_is_told() {
    use lemonfiber_ports::service::{
        ChosenProviders, Finding, SubtitleFlag, SubtitleFlagged, SubtitleLanguages, SubtitledItem,
    };

    let upstream = Upstream::default();
    let tv = SubtitledItem {
        which: Kind::Tv,
        id: lemonfiber_ports::service::CuratorId::from(1),
        episode: None,
    };
    let films = SubtitledItem {
        which: Kind::Movies,
        id: lemonfiber_ports::service::CuratorId::from(7),
        episode: None,
    };

    let held = upstream
        .languages(&SubtitleLanguages {
            codes: vec!["en".to_owned()],
        })
        .await;
    let providers = upstream.providers().await.unwrap_or_default();
    let placed = upstream.placed(tv.clone()).await.unwrap_or_default();
    let flagged = placed.first().map(|placement| SubtitleFlag {
        item: tv.clone(),
        placement: placement.clone(),
    });

    assert_eq!(
        held.map(|held| held.codes).ok(),
        Some(vec![subtitles::HELD_LANGUAGE.to_owned()])
    );
    assert_eq!(
        upstream.held_languages().await.map(|held| held.codes).ok(),
        Some(vec![subtitles::HELD_LANGUAGE.to_owned()])
    );
    assert_eq!(providers, subtitles::providers());
    assert!(providers.iter().any(|one| one.paid) && providers.iter().any(|one| one.account));
    assert!(upstream
        .use_providers(&ChosenProviders::default())
        .await
        .is_ok());
    assert!(upstream
        .fetch(tv.clone())
        .await
        .is_ok_and(|fetched| fetched.placed == placed && fetched.unfound.len() == 1));
    assert!(upstream
        .missing()
        .await
        .is_ok_and(|missing| missing.iter().all(|one| one.item == films)));
    assert!(upstream
        .placed(films.clone())
        .await
        .is_ok_and(|placed| placed.is_empty()));
    if let Some(flag) = flagged {
        assert!(matches!(
            upstream.flag(&flag).await,
            Ok(SubtitleFlagged::Replaced { placement }) if placement.provider == subtitles::FREE_PROVIDER
        ));
    }
    assert!(upstream.forget(films.clone()).await.is_ok());
    assert_eq!(
        upstream.operations(),
        ["languages", "use_providers", "fetch", "flag", "forget"]
    );
}

/// A finder watching nothing holds no language and no provider, has placed nothing and
/// replaces nothing it is asked to.
#[tokio::test]
async fn a_finder_watching_nothing_holds_and_has_placed_nothing() {
    use lemonfiber_ports::service::{
        ChosenProviders, Finding, SubtitleFlag, SubtitleFlagged, SubtitleLanguages,
        SubtitlePlacement, SubtitledItem,
    };

    let item = SubtitledItem {
        which: Kind::Tv,
        id: lemonfiber_ports::service::CuratorId::from(1),
        episode: None,
    };
    let flag = SubtitleFlag {
        item: item.clone(),
        placement: SubtitlePlacement {
            language: "en".to_owned(),
            provider: subtitles::FREE_PROVIDER.to_owned(),
            file: "/data/media/tv/Show.en.srt".to_owned(),
        },
    };

    assert!(WatchingNothing
        .languages(&SubtitleLanguages {
            codes: vec!["en".to_owned()],
        })
        .await
        .is_ok_and(|held| held.codes.is_empty()));
    assert!(WatchingNothing
        .held_languages()
        .await
        .is_ok_and(|held| held.codes.is_empty()));
    assert!(WatchingNothing
        .providers()
        .await
        .is_ok_and(|providers| providers.is_empty()));
    assert!(WatchingNothing
        .use_providers(&ChosenProviders::default())
        .await
        .is_ok());
    assert!(WatchingNothing
        .fetch(item.clone())
        .await
        .is_ok_and(|fetched| fetched.placed.is_empty() && fetched.unfound.is_empty()));
    assert!(WatchingNothing
        .missing()
        .await
        .is_ok_and(|missing| missing.is_empty()));
    assert!(WatchingNothing
        .placed(item.clone())
        .await
        .is_ok_and(|placed| placed.is_empty()));
    assert!(matches!(
        WatchingNothing.flag(&flag).await,
        Ok(SubtitleFlagged::Unreplaced { why }) if why == subtitles::NOTHING_PLACED
    ));
    assert!(WatchingNothing.forget(item).await.is_ok());
}

#[tokio::test]
async fn the_upstream_as_a_request_service_reaches_out_itself_and_writes_down_a_route_it_is_handed()
{
    use lemonfiber_ports::service::{RouteOut, RoutingOut};

    let upstream = Upstream::default();
    let route = RouteOut {
        proxy: Some("http://request-egress:3128".to_owned()),
        carried: ["api.themoviedb.org".to_owned()].into(),
        direct: ["series".to_owned()].into(),
    };

    let unproxied = RouteOut {
        proxy: None,
        ..route.clone()
    };

    let held = upstream.route_out().await;
    let written = upstream.set_route_out(&route).await;
    let unwritten = upstream.set_route_out(&unproxied).await;

    assert!(matches!(held, Ok(ref one) if *one == RouteOut::default()));
    assert!(written.is_ok() && unwritten.is_ok());
    assert_eq!(
        upstream.told(),
        [
            r#"route {"proxy":"http://request-egress:3128","carried":["api.themoviedb.org"],"direct":["series"]}"#,
            r#"route {"proxy":null,"carried":["api.themoviedb.org"],"direct":["series"]}"#,
        ]
    );
}

/// The upstream as a cross-seed tool answers each read with a hardlinked match proved to be
/// its source, and writes down what it is told.
#[tokio::test]
async fn the_upstream_as_a_cross_seed_tool_answers_and_writes_down_what_it_is_told() {
    use lemonfiber_ports::service::{
        Credential, CrossSeedAsked, CrossSeedClient, CrossSeedIndexers, CrossSeedStarted,
        CrossSeedTestFile, CrossSeedTested, CrossSeeding, Handed, TestFileMatch,
    };

    let upstream = Upstream::default();

    assert!(upstream.paths().await.is_ok_and(|paths| paths
        .sources
        .iter()
        .all(|source| source.starts_with("/data/torrents/"))));
    assert!(upstream
        .search(CrossSeedAsked { dry_run: true })
        .await
        .is_ok_and(|started| started == CrossSeedStarted::Started));
    assert!(upstream
        .pass()
        .await
        .is_ok_and(|pass| pass.is_some_and(|pass| pass.ended.is_some())));
    assert!(upstream.matches().await.is_ok_and(|items| items.len() == 1));
    assert!(upstream.credentials().await.is_ok());
    assert!(upstream
        .test_match(0)
        .await
        .is_ok_and(|tested| matches!(tested, CrossSeedTested::Matched { .. })));
    let file = CrossSeedTestFile {
        path: "/data/torrents/test.txt".to_owned(),
    };
    assert!(upstream
        .test_file(&file)
        .await
        .is_ok_and(|tested| tested.matched == TestFileMatch::Matched && tested.left.is_none()));
    let client = CrossSeedClient {
        dry_run: false,
        host: "qbittorrent".to_owned(),
        port: 8081,
        protocol: Protocol("qbittorrent".to_owned()),
        credential: Credential::ApiKey("the-clients-key".to_owned()),
    };
    assert!(upstream
        .use_client(&client)
        .await
        .is_ok_and(|handed| handed == Handed::Changed));
    let indexers = CrossSeedIndexers {
        dry_run: true,
        indexers: Vec::new(),
    };
    assert!(upstream
        .use_indexers(&indexers)
        .await
        .is_ok_and(|handed| handed == Handed::Unchanged));
    assert_eq!(
        upstream.told(),
        [
            "paths",
            "search true",
            "pass",
            "matches",
            "credentials",
            "test_match 0",
            "test_file /data/torrents/test.txt",
            "use_client false qbittorrent:8081",
            "use_indexers true 0"
        ]
    );
}

/// The upstream as an announce watcher answers each read, a test line caught by the test's
/// own filter, and writes down what it is told.
#[tokio::test]
async fn the_upstream_as_an_announce_watcher_answers_and_writes_down_what_it_is_told() {
    use lemonfiber_ports::service::{
        AnnounceDecision, AnnounceDestinations, AnnounceReplay, Announcing, Handed,
    };

    let upstream = Upstream::default();
    let tested = upstream.test_line("IPTorrents").await.ok().flatten();
    assert!(tested.as_ref().is_some_and(|tested| tested.decision
        == AnnounceDecision::Caught {
            filter: tested.filter.clone(),
        }));
    let replay = AnnounceReplay {
        line: tested.map(|tested| tested.line).unwrap_or_default(),
        tracker: "IPTorrents".to_owned(),
        filter: None,
    };

    assert!(upstream
        .channels()
        .await
        .is_ok_and(|channels| channels.len() == 1));
    assert!(upstream.held().await.is_ok_and(|held| held.len() == 1));
    assert!(upstream.unparsed().await.is_ok());
    assert!(upstream.destinations().await.is_ok());
    assert!(upstream
        .reload()
        .await
        .is_ok_and(|filters| filters.len() == 1));
    assert!(upstream
        .replay(&replay)
        .await
        .is_ok_and(|decision| matches!(
            decision,
            AnnounceDecision::Caught { filter }
                if filter == "films"
        )));
    assert_eq!(
        upstream.operations().first().map(String::as_str),
        Some("test_line")
    );
    assert!(upstream
        .told()
        .iter()
        .any(|told| told == &format!("replay {}", replay.tracker)));
    let destinations = AnnounceDestinations {
        dry_run: true,
        destinations: Vec::new(),
    };
    assert!(upstream
        .use_destinations(&destinations)
        .await
        .is_ok_and(|handed| handed == Handed::OnRestart));
    assert_eq!(
        upstream.told().last().map(String::as_str),
        Some("use_destinations true 0")
    );
    the_filters_of_an_announce_watcher(&upstream).await;
}

/// Its filters are read, handed over and switched, each written down.
async fn the_filters_of_an_announce_watcher(upstream: &Upstream) {
    use lemonfiber_ports::service::{
        AnnounceWants, Announcing, CapPer, HandedFilter, HandedFilters, OriginalSwitch, RuleCap,
    };

    assert!(upstream
        .choices()
        .await
        .is_ok_and(|choices| choices.trackers == ["IPTorrents"]));
    let given = HandedFilters {
        dry_run: true,
        filters: vec![HandedFilter {
            id: "a".to_owned(),
            name: "films".to_owned(),
            enabled: true,
            trackers: Vec::new(),
            destination: "qbittorrent".to_owned(),
            cap: RuleCap {
                grabs: 1,
                per: CapPer::Day,
            },
            wants: AnnounceWants::default(),
            priority: 0,
        }],
    };
    assert!(upstream
        .use_filters(&given)
        .await
        .is_ok_and(|settled| settled.len() == 1));
    let switch = OriginalSwitch {
        id: "7".to_owned(),
        enabled: false,
        made_into: "a".to_owned(),
    };
    assert!(upstream
        .switch_original(&switch)
        .await
        .is_ok_and(|standing| standing.there && !standing.enabled));
    let told = upstream.told();
    for one in ["choices", "use_filters true 1", "switch_original 7 false"] {
        assert!(told.iter().any(|told| told == one), "{one}: {told:?}");
    }
}

/// The upstream as an indexer hands each feed it searches and writes down that it was asked.
#[tokio::test]
async fn the_upstream_as_an_indexer_hands_its_feeds_and_writes_down_the_ask() {
    use lemonfiber_ports::service::Feeding;

    let upstream = Upstream::default();

    assert!(upstream
        .feeds()
        .await
        .is_ok_and(|feeds| feeds.iter().all(|feed| !feed.url.is_empty()) && feeds.len() == 1));
    assert_eq!(upstream.told(), ["feeds"]);
}
