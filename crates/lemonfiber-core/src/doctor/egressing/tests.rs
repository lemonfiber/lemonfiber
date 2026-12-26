use lemonfiber_manifest::container::egressed::{Egress, Host, Opens};

use super::{Declared, EgressCheck, CHECK};
use crate::doctor::{Check, Verdict};

fn host(name: &str) -> Host {
    Host {
        host: name.to_owned(),
        read_from: vec!["server/index.ts:186".to_owned()],
    }
}

fn seerr() -> Egress {
    Egress {
        hosts: vec![host("api.themoviedb.org")],
        opens: vec![
            Opens {
                name: "Image cache".to_owned(),
                hosts: vec![host("image.tmdb.org")],
                settings: vec!["seerr:image_cache".to_owned()],
                plex_link: None,
            },
            Opens {
                name: "TheTVDB artwork".to_owned(),
                hosts: vec![host("artworks.thetvdb.com")],
                settings: vec!["seerr:image_cache".to_owned(), "seerr:tvdb".to_owned()],
                plex_link: None,
            },
            Opens {
                name: "Plex sign-in".to_owned(),
                hosts: vec![host("plex.tv")],
                settings: Vec::new(),
                plex_link: Some("owner".to_owned()),
            },
        ],
        read_at: None,
    }
}

fn note(verdict: &Verdict) -> String {
    match verdict {
        Verdict::Pass { note } => note.clone().unwrap_or_default(),
        other => format!("not a pass: {other:?}"),
    }
}

#[tokio::test]
async fn each_closed_opens_is_named_with_what_opens_it_as_information() {
    let declared = Declared::of("seerr", &seerr(), &|_| None);
    let findings = EgressCheck::new(vec![declared]).run().await;

    assert_eq!(findings.len(), 1);
    let finding = findings.first();
    assert_eq!(finding.map(|one| one.check.as_str()), Some(CHECK));
    let said = finding.map(|one| note(&one.verdict)).unwrap_or_default();
    assert!(
        said.contains("seerr reaches api.themoviedb.org through its egress"),
        "{said}"
    );
    assert!(
        said.contains("Image cache is closed; it opens while seerr:image_cache is on"),
        "{said}"
    );
    assert!(
        said.contains(
            "TheTVDB artwork is closed; it opens while seerr:image_cache and seerr:tvdb are on"
        ),
        "{said}"
    );
    assert!(
        said.contains("Plex sign-in is closed; it opens while PLEX_LINK_MODE is owner"),
        "{said}"
    );
}

#[tokio::test]
async fn an_open_opens_is_not_named_closed_and_its_hosts_are_reached() {
    let on = |name: &str| (name == "seerr:image_cache").then(|| crate::egress::OPEN.to_owned());
    let findings = EgressCheck::new(vec![Declared::of("seerr", &seerr(), &on)])
        .run()
        .await;

    let said = findings
        .first()
        .map(|one| note(&one.verdict))
        .unwrap_or_default();
    assert!(
        said.contains("api.themoviedb.org, image.tmdb.org"),
        "{said}"
    );
    assert!(!said.contains("Image cache"), "{said}");
}

#[tokio::test]
async fn the_check_is_skipped_where_no_service_declares_egress() {
    let findings = EgressCheck::new(Vec::new()).run().await;

    assert!(matches!(
        findings.first().map(|one| &one.verdict),
        Some(Verdict::Skipped { .. })
    ));
}

#[tokio::test]
async fn a_service_opened_to_no_host_is_said_to_reach_nothing_with_no_egress() {
    let tracker = Egress {
        hosts: Vec::new(),
        opens: vec![Opens {
            name: "Screenshot hosting".to_owned(),
            hosts: vec![host("api.pixhost.to")],
            settings: vec!["trackarr:screenshots".to_owned()],
            plex_link: None,
        }],
        read_at: None,
    };
    let declared = Declared::of("trackarr", &tracker, &|_| None);
    let findings = EgressCheck::new(vec![declared]).run().await;

    assert_eq!(findings.len(), 1);
    let said = findings
        .first()
        .map(|one| note(&one.verdict))
        .unwrap_or_default();
    assert!(
        said.starts_with("trackarr reaches nothing outside the machine, and runs with no egress"),
        "{said}"
    );
    assert!(!said.contains("through its egress"), "{said}");
    assert!(said.contains("Screenshot hosting is closed"), "{said}");
}
