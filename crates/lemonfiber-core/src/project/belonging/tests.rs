use std::collections::BTreeMap;

use lemonfiber_manifest::container::IdVariables;

use super::belonging;

const OTHERWISE: (u32, u32) = (1000, 1000);

const PROJECT: &str = r#"
services:
  proxy:
    user: "1000:1000"
    volumes:
      - ./config/proxy:/etc/proxy:ro
      - ./mounts/proxy/data:/data
  proxy-adapter:
    user: "1002:1003"
    volumes:
      - ./config/proxy-adapter:/config
      - ./config/proxy:/proxy
  shelf:
    environment:
      PUID: "1004"
      PGID: "1005"
    volumes:
      - /srv/media:/data
      - ./config/shelf:/config
      - ./mounts/shelf/a$$b:/cache:ro
  shelf-adapter:
    user: "1002:1003"
    volumes:
      - ./config/shelf:/shelf
  a-reader:
    user: "1006:1007"
    volumes:
      - ./config/read:/read:ro
  tunnel:
    volumes:
      - ./config/tunnel:/tunnel
  named:
    user: somebody
    volumes:
      - ./config/named:/named
  viewer:
    environment:
      UID: "1005"
      GID: "1006"
      PUID: "1008"
      PGID: "1009"
    volumes:
      - ./config/viewer:/config
  bare: {}
"#;

/// The variables each service of [`PROJECT`] that reads its ids from any reads them from.
fn named() -> BTreeMap<String, IdVariables> {
    [("shelf", "PUID", "PGID"), ("viewer", "UID", "GID")]
        .map(|(service, uid, gid)| {
            let variables = IdVariables {
                uid_env: uid.to_owned(),
                gid_env: gid.to_owned(),
            };
            (service.to_owned(), variables)
        })
        .into()
}

#[test]
fn each_directory_belongs_to_whoever_writes_in_it_and_first_to_the_service_it_is_named_for() {
    let belonging = belonging(PROJECT, OTHERWISE, &named());

    let expected = [
        ("./config/named", OTHERWISE),
        ("./config/proxy", (1002, 1003)),
        ("./config/proxy-adapter", (1002, 1003)),
        ("./config/read", (1006, 1007)),
        ("./config/shelf", (1004, 1005)),
        ("./config/tunnel", OTHERWISE),
        ("./config/viewer", (1005, 1006)),
        ("./mounts/proxy/data", (1000, 1000)),
        ("./mounts/shelf/a$b", (1004, 1005)),
    ];
    assert_eq!(
        belonging
            .iter()
            .map(|(source, to)| (source.as_str(), *to))
            .collect::<Vec<_>>(),
        expected
    );
}

#[test]
fn a_document_that_is_none_mounts_nothing() {
    assert!(belonging("", OTHERWISE, &named()).is_empty());
    assert!(belonging("services: [", OTHERWISE, &named()).is_empty());
}
