use super::super::heard;
use super::{standing, SKYHOOK, TRUSTS};
use crate::plugin::recording::tests::asking::sonarr;
use crate::ports::serving::{Asked, Standing};

fn asked(host: Option<&str>, path: &str, query: &str, status: Option<u16>) -> Asked {
    Asked {
        host: host.map(str::to_owned),
        method: "GET".to_owned(),
        path: path.to_owned(),
        query: query.to_owned(),
        accept: Some("application/xml".to_owned()),
        status,
    }
}

#[test]
fn a_request_is_said_with_its_address_query_accept_and_answer() {
    assert_eq!(
        heard(
            true,
            &asked(
                Some("servers.plex.tv"),
                "/api/v2/release_channels",
                "channel=public&X-Plex-Product=Plex%20Media%20Server",
                Some(404),
            ),
        ),
        "GET https://servers.plex.tv/api/v2/release_channels?channel=public&\
         X-Plex-Product=Plex%20Media%20Server, Accept application/xml, answered 404"
    );
    assert_eq!(
        heard(
            false,
            &Asked {
                accept: None,
                ..asked(Some("else.example.org"), "/", "", None)
            },
        ),
        "GET http://else.example.org/, no Accept, closed unanswered, as a host it does not answer"
    );
    assert_eq!(
        heard(false, &asked(None, "/ping", "", Some(200))),
        "GET http://(no host named)/ping, Accept application/xml, answered 200"
    );
}

#[test]
fn a_credential_a_request_carries_is_never_said() {
    let said = heard(
        true,
        &asked(
            Some("plex.tv"),
            "/devices/0123456789abcdefABCDEF0123/claim",
            "X-Plex-Token=the-token&api_key=the-key&lonely-value&mode=claim&",
            Some(200),
        ),
    );
    for secret in [
        "the-token",
        "the-key",
        "lonely-value",
        "0123456789abcdefABCDEF0123",
    ] {
        assert!(!said.contains(secret), "a credential is said: {said}");
    }
    assert!(said.contains("X-Plex-Token=(set, not shown)"), "{said}");
    assert!(said.contains("api_key=(set, not shown)"), "{said}");
    assert!(said.contains("mode=claim"), "{said}");
}

#[tokio::test]
async fn a_service_that_fails_says_what_each_stand_in_it_reached_was_asked() {
    let serving = sonarr().standing(Standing::Exited(3)).hearing(vec![
        asked(
            Some("skyhook.sonarr.tv"),
            "/v1/tvdb/search/en/",
            "term=dune&from=172.18.0.2&X-Plex-Token=the-token",
            Some(200),
        ),
        asked(Some("elsewhere.example.org"), "/", "", None),
    ]);
    let read = standing(
        "reached-heard",
        &serving,
        &format!(
            "stand_ins   = {{ \"skyhook.sonarr.tv\" = \"stand-ins/skyhook.json\" }}\n\
             trusts      = \"{TRUSTS}\"\n"
        ),
        &[("stand-ins/skyhook.json", SKYHOOK)],
    )
    .await;
    let failed = read.map(|read| read.failed).unwrap_or_default();
    let asked: Vec<String> = failed.iter().flat_map(|one| one.asked.clone()).collect();
    assert_eq!(
        asked,
        [
            "GET https://skyhook.sonarr.tv/v1/tvdb/search/en/?term=dune&from=<redacted>&\
             X-Plex-Token=(set, not shown), Accept application/xml, answered 200",
            "GET https://elsewhere.example.org/, Accept application/xml, \
             closed unanswered, as a host it does not answer",
        ],
        "{failed:?}"
    );
}
