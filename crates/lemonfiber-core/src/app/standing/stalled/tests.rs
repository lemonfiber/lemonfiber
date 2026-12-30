use super::{stalled, Act};
use crate::plugin::{Mark, Stands};
use crate::test_support::{a_placed, an_installed};

/// A plugin whose one service fills `provides`, marked where `marked`.
fn filling(provides: &[&str], marked: bool) -> crate::plugin::Installed {
    let mut one = an_installed("filler", vec![a_placed("filler", provides, None)]);
    if marked {
        one.mark(vec![Mark {
            plugin: None,
            service: "filler".to_owned(),
            stands: Stands::Stopped,
            proofs: Some(Vec::new()),
        }]);
    }
    one
}

#[test]
fn each_act_a_marked_service_serves_is_stalled_and_nothing_else_is() {
    assert_eq!(
        stalled(&[filling(&["media.serve"], true)]),
        vec![Act::Play, Act::LiveTv]
    );
    assert_eq!(
        stalled(&[filling(&["stream.guard"], true)]),
        vec![Act::Play, Act::LiveTv]
    );
    assert_eq!(
        stalled(&[filling(&["request.intake", "request.gate"], true)]),
        vec![Act::Ask]
    );
    assert_eq!(
        stalled(&[filling(&["identity.source"], true)]),
        vec![Act::SignIn]
    );
    assert_eq!(stalled(&[filling(&["indexer.search"], true)]), Vec::new());
    assert_eq!(stalled(&[filling(&["media.serve"], false)]), Vec::new());
}

#[test]
fn an_act_is_said_the_way_a_member_reads_it() {
    assert_eq!(
        serde_json::to_string(&[Act::Play, Act::Ask, Act::LiveTv, Act::SignIn]).ok(),
        Some(r#"["play","ask","live-tv","sign-in"]"#.to_owned())
    );
}
