use crate::refusing::tests::siblings::{refused_at, running};

const OWN: &str = "own = { from = \"1.2\", majors = [1], told_at = { path = \"/about\", \
                   id = \"/id\", version = \"/version\", name = \"/name\" } }";

#[test]
fn a_server_an_adapter_can_connect_may_be_the_operators_own() {
    let said = running(
        "speaks      = [\"server.connect@1\"]\nfronts      = \"komga-server\"\n",
        &[("komga-server", OWN)],
    );
    assert!(
        refused_at(&said, "komga-server", "own").is_empty(),
        "{said:?}"
    );
}

#[test]
fn a_server_nothing_could_connect_is_refused_as_the_operators_own() {
    for adapter in [
        "",
        "speaks      = [\"media.serve@1\"]\nfronts      = \"komga-server\"\n",
        "speaks      = [\"server.connect@1\"]\n",
    ] {
        let said = running(adapter, &[("komga-server", OWN)]);
        assert!(
            matches!(
                refused_at(&said, "komga-server", "own").as_slice(),
                [one] if one.ends_with("so nothing could connect the operator's own")
            ),
            "{adapter:?}: {said:?}"
        );
    }
}
