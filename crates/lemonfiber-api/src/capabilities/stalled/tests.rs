use std::collections::BTreeMap;

use lemonfiber_core::app::needing::{NEEDED, Needed};
use lemonfiber_core::app::standing::{Act, StackStanding};
use lemonfiber_core::keys::Scope;
use lemonfiber_error::codes::stack::SERVICE_MARKED;
use lemonfiber_error::household::{FAULT, FAULT_REMEDY};

use super::super::{Standing, declared, served_at};
use super::stalled;
use crate::admission::Caller;

const EVERY: [Act; 4] = [Act::Play, Act::Ask, Act::LiveTv, Act::SignIn];

/// The acts `answered` names.
fn acts(answered: &[super::Stalled]) -> Vec<Act> {
    answered.iter().map(|one| one.act).collect()
}

#[test]
fn an_act_is_said_only_where_the_member_may_do_it() {
    let capabilities: BTreeMap<String, Standing> = [
        (served_at("play"), Standing::Available),
        (served_at("ask"), Standing::Unpermitted),
    ]
    .into_iter()
    .collect();
    assert_eq!(
        acts(&stalled(&EVERY, &capabilities)),
        vec![Act::Play, Act::SignIn]
    );
    let unconfigured: BTreeMap<String, Standing> = [(served_at("tune"), Standing::Unconfigured)]
        .into_iter()
        .collect();
    assert_eq!(
        acts(&stalled(&[Act::LiveTv], &unconfigured)),
        vec![Act::LiveTv]
    );
    assert_eq!(acts(&stalled(&[], &capabilities)), Vec::new());
}

#[test]
fn each_act_is_told_in_the_households_words_with_the_operator_told_and_no_service_named() {
    let told: Vec<_> = stalled(&[Act::SignIn], &BTreeMap::new())
        .into_iter()
        .map(|one| (one.obstacle.code, one.obstacle.said, one.obstacle.remedy))
        .collect();
    assert_eq!(
        told,
        vec![(SERVICE_MARKED, FAULT.to_owned(), FAULT_REMEDY.to_owned())]
    );
}

#[test]
fn only_a_member_is_told_which_of_their_acts_is_stalled() {
    let standing = StackStanding {
        reaches: NEEDED.iter().map(Needed::named).collect(),
        stalled: EVERY.to_vec(),
        ..StackStanding::default()
    };
    let member = declared(&standing, &Caller::Member("ana".to_owned()));
    assert_eq!(acts(&member.stalled), EVERY.to_vec());
    let keyed = |scope| {
        Caller::Key(crate::admission::Keyed {
            name: "home-assistant".to_owned(),
            scope,
        })
    };
    for caller in [
        Caller::Machine,
        Caller::Operator,
        keyed(Scope::Read),
        keyed(Scope::Act),
    ] {
        assert_eq!(
            declared(&standing, &caller).stalled,
            Vec::new(),
            "{caller:?}"
        );
    }
    let quiet = declared(
        &StackStanding {
            stalled: Vec::new(),
            ..standing
        },
        &Caller::Member("ana".to_owned()),
    );
    assert_eq!(quiet.stalled, Vec::new());
    assert!(
        serde_json::to_value(&quiet)
            .ok()
            .and_then(|answered| answered.get("stalled").cloned())
            .is_none()
    );
}
