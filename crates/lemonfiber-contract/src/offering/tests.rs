use crate::adapter::{Release, Statement};
use crate::capabilities::subtitles::fetch;
use crate::wire::Kind;
use crate::{Named, Offered, Reasoned, Spoken, capabilities};

/// What the adapter of these tests refuses whatever is asked.
const WITHHELD: &[Reasoned] = &[Reasoned {
    operation: fetch::flag::OPERATION,
    why: "the finder flags nothing",
}];

/// What the adapter of these tests offers and no recording of it shows.
const UNSHOWN: &[Reasoned] = &[Reasoned {
    operation: fetch::watch::OPERATION,
    why: "it needs a licence",
}];

const SPOKEN: Spoken = fetch::speaking(1).without(WITHHELD).unshown(UNSHOWN);

fn statement() -> Statement {
    Statement {
        speaks: &[SPOKEN],
        upstream: "a finder",
        releases: vec![Release {
            version: "3.4".to_owned(),
            digest: "sha256:abc".to_owned(),
        }],
    }
}

/// Every operation of `offered`, in the order of its name.
fn names(offered: &Offered) -> Vec<&str> {
    offered.operations.iter().map(String::as_str).collect()
}

#[test]
fn every_contract_names_its_operations_as_its_descriptor_does() {
    let named = |operations: &[Named]| {
        operations
            .iter()
            .map(|one| (one.capability, one.major, one.operation, one.since))
            .collect::<Vec<_>>()
    };
    let described = capabilities::subtitles::fetch::capability()
        .operations
        .iter()
        .map(|one| (one.capability, one.major, one.name, one.since))
        .collect::<Vec<_>>();
    assert_eq!(named(fetch::OPERATIONS), described);
    assert_eq!(named(fetch::speaking(0).operations), described);
}

#[test]
fn an_adapter_offers_what_its_minor_holds_and_it_does_not_withhold() {
    let offered = SPOKEN.offered();
    assert!(!offered.operations.contains("flag"), "{offered:?}");
    assert!(offered.operations.contains("fetch"), "{offered:?}");
    assert_eq!(
        offered.unshown.into_iter().collect::<Vec<_>>(),
        [("watch".to_owned(), "it needs a licence".to_owned())]
    );
    assert_eq!(names(&fetch::speaking(0).offered()), ["watch", "watching"]);
    let built = fetch::speaking(1).without(WITHHELD).unshown(UNSHOWN);
    assert_eq!(built, SPOKEN);
    assert!(SPOKEN.offers(&fetch::fetch::OPERATION));
    assert!(!SPOKEN.offers(&fetch::flag::OPERATION));
    assert!(!fetch::speaking(0).offers(&fetch::fetch::OPERATION));
}

#[test]
fn an_adapter_says_of_itself_what_it_states() {
    let about = statement().about();
    assert_eq!(about.speaks, ["subtitles.fetch@1.1"]);
    assert_eq!(
        about.offers.get("subtitles.fetch@1"),
        Some(&SPOKEN.offered())
    );
    assert_eq!(about.offers.len(), 1);
    assert_eq!(about.upstream, "a finder");
    assert_eq!(about.releases, statement().releases);
    assert_eq!(fetch::speaking(0).declared(), "subtitles.fetch@1");
}

#[test]
fn an_operation_withheld_is_refused_with_why_and_no_other_is() {
    let refused = |capability: &str, major: u32, operation: &str| {
        statement()
            .refusal(capability, major, operation)
            .map(|refusal| (refusal.kind, refusal.detail))
    };
    assert_eq!(
        refused(fetch::CAPABILITY, fetch::MAJOR, "flag"),
        Some((Kind::Unsupported, "the finder flags nothing".to_owned()))
    );
    assert_eq!(refused(fetch::CAPABILITY, fetch::MAJOR, "watch"), None);
    assert_eq!(refused(fetch::CAPABILITY, 2, "flag"), None);
    assert_eq!(refused("media.serve", fetch::MAJOR, "flag"), None);
}

/// An operation newer than the minor an adapter declares is refused as not known, one it
/// withholds as well included; at the minor it came at it is asked, and so is one the adapter
/// names as answered ahead of its minor, of which it then says nothing in what it says it is.
#[test]
fn an_operation_newer_than_the_minor_declared_is_refused_as_not_known() {
    static BEFORE: [Spoken; 1] = [fetch::speaking(0).without(&[Reasoned {
        operation: fetch::fetch::OPERATION,
        why: "the finder fetches nothing",
    }])];
    static SINCE: [Spoken; 1] = [fetch::speaking(fetch::fetch::OPERATION.since)];
    static AHEAD: [Spoken; 1] = [fetch::speaking(0).answering_ahead(&[fetch::fetch::OPERATION])];
    static ANOTHER: [Spoken; 1] =
        [fetch::speaking(0).answering_ahead(&[fetch::missing::OPERATION])];
    static PLAIN: [Spoken; 1] = [fetch::speaking(0)];
    let stating = |speaks: &'static [Spoken]| Statement {
        speaks,
        ..statement()
    };
    let refused = |speaks: &'static [Spoken]| {
        stating(speaks)
            .refusal(fetch::CAPABILITY, fetch::MAJOR, "fetch")
            .map(|refusal| refusal.kind)
    };

    assert_eq!(refused(&BEFORE), Some(Kind::NotKnown));
    assert_eq!(refused(&SINCE), None);
    assert_eq!(refused(&AHEAD), None);
    assert_eq!(refused(&ANOTHER), Some(Kind::NotKnown));
    assert_eq!(stating(&AHEAD).about(), stating(&PLAIN).about());
    let ahead = fetch::speaking(0).answering_ahead(&[fetch::fetch::OPERATION]);
    assert_eq!([ahead], AHEAD);
    assert!(!ahead.predates("fetch") && ahead.predates("missing"));
}

#[test]
fn an_adapter_that_states_nothing_of_what_it_offers_is_read_as_offering_nothing() {
    let about: Result<crate::adapter::About, _> =
        serde_json::from_str(r#"{"speaks":["media.serve@1"],"upstream":"x","releases":[]}"#);
    assert_eq!(about.ok().map(|about| about.offers.len()), Some(0));
}
