use std::path::Path;

use lemonfiber_fixtures::serving::{CHOSEN, Serves};

use super::super::Recorded;
use super::super::tests::asking::{SERVED, answering, recorded, sonarr, source};
use crate::certificate::Unkept;
use crate::ports::program::Unran;
use crate::ports::serving::{Body, Host, Hosts, Said};

mod heard;

const TRUSTS: &str = "/etc/ssl/certs/ca-certificates.crt";

const SKYHOOK: &str = r#"{
  "port": 443,
  "tls": true,
  "headers": { "X-Served-By": "skyhook" },
  "answers": [
    { "method": "GET", "path": "/v1/tvdb/search/en/", "query": "term=dune", "status": 200, "body": [] }
  ]
}"#;

const PLAIN: &str = r#"{ "port": 80, "tls": false, "headers": {}, "answers": [] }"#;

/// [`SERVED`] with `added` in its service's table and each of `files` written beneath its
/// source, recorded on `serving`.
async fn standing(
    name: &str,
    serving: &Serves,
    added: &str,
    files: &[(&str, &str)],
) -> Option<Recorded> {
    let manifest = SERVED.replace(
        "media_types = [\"tv\"]\n",
        &format!("media_types = [\"tv\"]\n{added}"),
    );
    let at = source(name, &manifest);
    for (file, text) in files {
        written(at.path(), file, text);
    }
    recorded(
        at.path(),
        serving,
        &answering("{\"page\": 1, \"records\": [], \"totalRecords\": 0}"),
    )
    .await
}

fn written(at: &Path, file: &str, text: &str) {
    let path = at.join(file);
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(path, text);
}

#[tokio::test]
async fn each_stand_in_answers_on_a_port_chosen_for_it_which_its_fence_carries_it_to() {
    let serving = sonarr();
    let read = standing(
        "reached-answered",
        &serving,
        &format!(
            "stand_ins   = {{ \"skyhook.sonarr.tv\" = \"stand-ins/skyhook.json\", \
             \"mirror.sonarr.tv\" = \"stand-ins/mirror.json\" }}\ntrusts      = \"{TRUSTS}\"\n"
        ),
        &[
            ("stand-ins/skyhook.json", SKYHOOK),
            ("stand-ins/mirror.json", PLAIN),
        ],
    )
    .await;
    assert!(
        read.as_ref()
            .is_some_and(|read| read.refusals.is_empty() && read.failed.is_empty()),
        "{read:?}"
    );

    let stood = serving.stood_in();
    assert_eq!(stood.len(), 2, "{stood:?}");
    assert!(stood.iter().all(|one| one.port == 0));
    let (Some(mirror), Some(skyhook)) = (stood.first(), stood.get(1)) else {
        return;
    };
    assert!(mirror.tls.is_none());
    assert!(skyhook.tls.is_some());
    assert_eq!(
        mirror.hosts,
        Hosts::Named(vec![("mirror.sonarr.tv".to_owned(), Host::default())])
    );
    assert_eq!(
        skyhook.hosts,
        Hosts::Named(vec![(
            "skyhook.sonarr.tv".to_owned(),
            Host {
                headers: vec![("X-Served-By".to_owned(), "skyhook".to_owned())],
                answers: vec![Said {
                    query: Some(("term".to_owned(), "dune".to_owned())),
                    ..Said::json("GET", "/v1/tvdb/search/en/", "[]".to_owned())
                }],
            }
        )])
    );

    let fences = serving.fences();
    let fence = fences.first();
    let passes = format!(
        "LEMONFIBER_FENCE_PASSES=mirror.sonarr.tv:80:{CHOSEN},skyhook.sonarr.tv:443:{}",
        CHOSEN + 1
    );
    assert!(
        fence.is_some_and(|fence| fence.env.contains(&passes)
            && fence.reaching == ["mirror.sonarr.tv", "skyhook.sonarr.tv"]),
        "{fences:?}"
    );
    let served = serving.asked();
    let trusted = served
        .first()
        .and_then(|sonarr| sonarr.binds.iter().find(|bound| bound.target == TRUSTS));
    assert!(trusted.is_some_and(|bound| bound.read_only), "{served:?}");
    let authority = serving
        .mounted()
        .into_iter()
        .find(|(at, _)| at == TRUSTS)
        .map(|(_, bytes)| String::from_utf8_lossy(&bytes).into_owned())
        .unwrap_or_default();
    assert!(
        authority.starts_with("-----BEGIN CERTIFICATE-----") && !authority.contains("PRIVATE"),
        "{authority}"
    );
    assert!(
        trusted.is_some_and(|bound| !bound.source.exists()),
        "the authority goes with the run"
    );
}

#[tokio::test]
async fn hosts_reached_on_one_port_share_one_stand_in_each_answering_as_its_own_file_says() {
    let serving = sonarr();
    let read = standing(
        "reached-shared",
        &serving,
        &format!(
            "stand_ins   = {{ \"skyhook.sonarr.tv\" = \"skyhook.json\", \
             \"services.sonarr.tv\" = \"services.json\" }}\ntrusts      = \"{TRUSTS}\"\n"
        ),
        &[
            ("skyhook.json", SKYHOOK),
            ("services.json", &SKYHOOK.replace("skyhook", "services")),
        ],
    )
    .await;
    assert!(
        read.as_ref()
            .is_some_and(|read| read.refusals.is_empty() && read.failed.is_empty()),
        "{read:?}"
    );

    let stood = serving.stood_in();
    assert_eq!(stood.len(), 1, "{stood:?}");
    let served_by = |name: &str| {
        stood
            .first()
            .and_then(|one| one.answering(Some(name)))
            .map(|host| host.headers.clone())
    };
    assert!(stood.iter().all(|one| one.tls.is_some()));
    assert_eq!(
        served_by("skyhook.sonarr.tv"),
        Some(vec![("X-Served-By".to_owned(), "skyhook".to_owned())])
    );
    assert_eq!(
        served_by("SERVICES.sonarr.tv"),
        Some(vec![("X-Served-By".to_owned(), "services".to_owned())])
    );
    assert_eq!(served_by("else.sonarr.tv"), None);
    let passes = format!(
        "LEMONFIBER_FENCE_PASSES=services.sonarr.tv:443:{CHOSEN},skyhook.sonarr.tv:443:{CHOSEN}"
    );
    let fences = serving.fences();
    assert!(
        fences
            .first()
            .is_some_and(|fence| fence.env.contains(&passes)),
        "{fences:?}"
    );
}

#[tokio::test]
async fn a_service_is_told_each_stand_in_s_address_in_the_variable_its_manifest_names() {
    let serving = sonarr();
    let read = standing(
        "reached-told",
        &serving,
        &format!(
            "stand_ins   = {{ \"skyhook.sonarr.tv\" = \"skyhook.json\", \
             \"mirror.sonarr.tv\" = \"mirror.json\" }}\ntrusts      = \"{TRUSTS}\"\n\
             stand_in_env = {{ SKYHOOK_URL = \"skyhook.sonarr.tv\", MIRROR_URL = \"mirror.sonarr.tv\" }}\n"
        ),
        &[("skyhook.json", SKYHOOK), ("mirror.json", PLAIN)],
    )
    .await;
    assert!(
        read.as_ref()
            .is_some_and(|read| read.refusals.is_empty() && read.failed.is_empty()),
        "{read:?}"
    );
    let served = serving.asked();
    let env = served
        .first()
        .map(|sonarr| sonarr.env.clone())
        .unwrap_or_default();
    for told in [
        "SKYHOOK_URL=https://skyhook.sonarr.tv:443",
        "MIRROR_URL=http://mirror.sonarr.tv:80",
    ] {
        assert_eq!(
            env.iter().filter(|one| *one == told).count(),
            1,
            "{told}: {env:?}"
        );
    }
    assert!(
        serving
            .fences()
            .iter()
            .all(|fence| !fence.env.iter().any(|one| one.contains("_URL="))),
        "a fence is told nothing its service is"
    );
}

#[tokio::test]
async fn a_service_reaching_two_hosts_over_tls_is_handed_the_authority_once() {
    let serving = sonarr();
    let read = standing(
        "reached-twice",
        &serving,
        &format!(
            "stand_ins   = {{ \"skyhook.sonarr.tv\" = \"skyhook.json\", \
             \"services.sonarr.tv\" = \"skyhook.json\" }}\ntrusts      = \"{TRUSTS}\"\n"
        ),
        &[("skyhook.json", SKYHOOK)],
    )
    .await;
    assert!(
        read.as_ref()
            .is_some_and(|read| read.refusals.is_empty() && read.failed.is_empty()),
        "{read:?}"
    );
    assert_eq!(serving.stood_in().len(), 1);
    let served = serving.asked();
    let trusted = served.first().map(|sonarr| {
        sonarr
            .binds
            .iter()
            .filter(|bound| bound.target == TRUSTS)
            .count()
    });
    assert_eq!(trusted, Some(1), "{served:?}");
}

#[tokio::test]
async fn a_service_reaching_its_stand_ins_in_the_clear_trusts_nothing_new() {
    let serving = sonarr();
    let read = standing(
        "reached-clear",
        &serving,
        &format!("stand_ins   = {{ \"mirror.sonarr.tv\" = \"mirror.json\" }}\ntrusts      = \"{TRUSTS}\"\n"),
        &[("mirror.json", PLAIN)],
    )
    .await;
    assert!(read.is_some_and(|read| read.failed.is_empty()));
    assert!(
        serving
            .asked()
            .iter()
            .all(|served| served.binds.iter().all(|bound| bound.target != TRUSTS))
    );
}

#[tokio::test]
async fn a_stand_in_that_cannot_answer_fails_its_service_before_anything_is_served() {
    let serving = sonarr().unanswering(Unran::Refused {
        reason: "no port could be taken".to_owned(),
    });
    let read = standing(
        "reached-unanswered",
        &serving,
        "stand_ins   = { \"mirror.sonarr.tv\" = \"mirror.json\" }\n",
        &[("mirror.json", PLAIN)],
    )
    .await;
    let failed = read.as_ref().and_then(|read| read.failed.first());
    assert!(
        failed.is_some_and(|failed| failed.step == "hosts outside the stack"
            && failed
                .why
                .contains("the stand-in for mirror.sonarr.tv did not answer")
            && failed.why.contains("no port could be taken")),
        "{read:?}"
    );
    assert!(serving.asked().is_empty() && serving.fences().is_empty());
}

#[tokio::test]
async fn a_stand_in_that_cannot_be_read_is_refused_and_nothing_is_recorded() {
    let serving = sonarr();
    let read = standing(
        "reached-unread",
        &serving,
        "stand_ins   = { \"skyhook.sonarr.tv\" = \"skyhook.json\" }\n",
        &[("skyhook.json", SKYHOOK)],
    )
    .await;
    assert!(
        read.as_ref().is_some_and(|read| read
            .refusals
            .iter()
            .any(|one| one.to_string().contains("names no trusts"))),
        "{read:?}"
    );
    assert!(serving.asked().is_empty());
}

#[test]
fn an_authority_that_cannot_be_made_is_named_as_the_run_s() {
    assert_eq!(
        super::unmade(Unkept::Unmade("no key".to_owned())),
        "no authority could be made for the run: no key"
    );
}

#[test]
fn a_host_two_services_name_on_one_port_is_answered_once_and_other_ports_apart() {
    let stood = |service: &str, host: &str, file: &str| {
        lemonfiber_plugin::standing_in::read(file.as_bytes())
            .ok()
            .map(|stand_in| crate::plugin::standing_in::Stood {
                service: service.to_owned(),
                host: host.to_owned(),
                stand_in,
                trusts: None,
                told: Vec::new(),
            })
    };
    let named = [
        stood("sonarr", "mirror.sonarr.tv", PLAIN),
        stood("sonarr-adapter", "Mirror.sonarr.tv", PLAIN),
        stood("sonarr", "skyhook.sonarr.tv", SKYHOOK),
    ];
    assert!(named.iter().all(Option::is_some), "the fixtures read");
    let named: Vec<_> = named.into_iter().flatten().collect();
    let mine: Vec<_> = named.iter().collect();

    let ports: Vec<(u16, Vec<(&str, &str)>)> = super::by_port(&mine)
        .into_iter()
        .map(|(port, sharing)| {
            let hosts = sharing
                .iter()
                .map(|one| (one.service.as_str(), one.host.as_str()))
                .collect();
            (port, hosts)
        })
        .collect();

    assert_eq!(
        ports,
        [
            (80, vec![("sonarr", "mirror.sonarr.tv")]),
            (443, vec![("sonarr", "skyhook.sonarr.tv")]),
        ]
    );
}

#[test]
fn one_host_reached_on_two_ports_is_stood_in_for_on_each_apart() {
    let stood = |service: &str, file: &str| {
        lemonfiber_plugin::standing_in::read(file.as_bytes())
            .ok()
            .map(|stand_in| crate::plugin::standing_in::Stood {
                service: service.to_owned(),
                host: "plex.tv".to_owned(),
                stand_in,
                trusts: None,
                told: Vec::new(),
            })
    };
    let named = [stood("plex", SKYHOOK), stood("plex-adapter", PLAIN)];
    assert!(named.iter().all(Option::is_some), "the fixtures read");
    let named: Vec<_> = named.into_iter().flatten().collect();
    let mine: Vec<_> = named.iter().collect();

    let ports: Vec<(u16, Vec<(&str, bool)>)> = super::by_port(&mine)
        .into_iter()
        .map(|(port, sharing)| {
            let hosts = sharing
                .iter()
                .map(|one| (one.service.as_str(), one.stand_in.tls))
                .collect();
            (port, hosts)
        })
        .collect();

    assert_eq!(
        ports,
        [
            (80, vec![("plex-adapter", false)]),
            (443, vec![("plex", true)])
        ]
    );
}

#[tokio::test]
async fn a_host_beneath_a_suffix_is_reached_and_passed_as_written_beside_the_discovery_dropped() {
    let serving = sonarr();
    let read = standing(
        "reached-beneath",
        &serving,
        &format!(
            "stand_ins   = {{ \"*.hash.plex.direct\" = \"direct.json\" }}\ntrusts      = \
             \"{TRUSTS}\"\ndiscovery   = {{ udp = [\"239.255.255.250:1900\"] }}\n"
        ),
        &[("direct.json", SKYHOOK)],
    )
    .await;
    assert!(
        read.as_ref()
            .is_some_and(|read| read.refusals.is_empty() && read.failed.is_empty()),
        "{read:?}"
    );
    let stood = serving.stood_in();
    assert!(
        stood.first().is_some_and(|one| one.tls.is_some()
            && matches!(&one.hosts, Hosts::Named(named)
                if named.iter().map(|(name, _)| name.as_str()).eq(["*.hash.plex.direct"]))),
        "{stood:?}"
    );
    let fences = serving.fences();
    let passes = format!("LEMONFIBER_FENCE_PASSES=*.hash.plex.direct:443:{CHOSEN}");
    assert!(
        fences
            .first()
            .is_some_and(|fence| fence.env.contains(&passes)
                && fence
                    .env
                    .contains(&"LEMONFIBER_FENCE_DISCOVERY=udp:239.255.255.250:1900".to_owned())
                && fence.reaching == ["*.hash.plex.direct"]),
        "{fences:?}"
    );
}

#[test]
fn a_file_s_text_is_answered_as_text_and_its_body_as_json() {
    let read = lemonfiber_plugin::standing_in::read(
        br#"{"port": 80, "tls": false, "headers": {"Content-Type": "application/xml"}, "answers": [
          {"method": "GET", "path": "/sru", "status": 200, "text": "<records/>"},
          {"method": "GET", "path": "/json", "status": 200, "body": {"a": 1}}
        ]}"#,
    );
    let said: Vec<Option<Body>> = read
        .iter()
        .flat_map(|stood| stood.answers.iter().map(|answer| super::said(answer).body))
        .collect();

    assert_eq!(
        said,
        [
            Some(Body::Text("<records/>".to_owned())),
            Some(Body::Json("{\"a\":1}".to_owned()))
        ]
    );
}
