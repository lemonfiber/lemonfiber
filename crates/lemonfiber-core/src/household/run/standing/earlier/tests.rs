use std::collections::BTreeMap;

use super::{astray, left_open, told};
use crate::accesses::OnRecord;
use crate::accesses::judging::{Judged, Stand};
use crate::instant::Instant;
use crate::invitation::{Offer, Offers, Seen, Stage};
use crate::ports::service::{Access, Member};

const HOUR: u64 = 3_600;

/// `hours` after the offers were made.
const fn after(hours: u64) -> Instant {
    Instant::from_seconds(1_785_574_800 + hours * HOUR)
}

/// An offer 0.19.2 made on each of `ids`.
fn open(ids: &[&str]) -> Offers {
    let offer = Offer {
        stage: Stage::Open,
        ..Offer::begun(after(0))
    };
    ids.iter()
        .map(|id| ((*id).to_owned(), offer.clone()))
        .collect()
}

fn account(id: &str, name: &str) -> Member {
    Member {
        id: id.to_owned(),
        name: name.to_owned(),
        ..Member::default()
    }
}

/// Only an account such an offer leaves open now is named: none that is switched off, over,
/// somebody's own, or offered by this build.
#[test]
fn each_account_left_open_is_named_with_what_closes_it() {
    let mut off = account("3", "cy");
    off.access = Access {
        disabled: true,
        ..Access::default()
    };
    let mut judged = Judged {
        accounts: vec![
            account("1", "ana"),
            account("2", "bo"),
            off,
            account("4", "ed"),
            account("5", "fay"),
        ],
        stands: [
            ("1", Stand::Out),
            ("2", Stand::Out),
            ("3", Stand::Out),
            ("4", Stand::Theirs(None)),
            ("5", Stand::Out),
        ]
        .map(|(id, stand)| (id.to_owned(), stand))
        .into(),
        passwordless: std::collections::BTreeSet::new(),
        held: OnRecord::Missing,
        heard: true,
        outside: None,
    };
    let mut offers = open(&["1", "2", "3", "4"]);
    offers.insert("5".to_owned(), Offer::begun(after(0)));

    let said = left_open(&judged, &offers, (&|id| id == "2", &|_| true));

    assert_eq!(said.len(), 1, "{said:?}");
    let said = said.concat();
    assert!(
        said.contains("ana was invited by an earlier version")
            && said.contains("anybody who knows the name"),
        "{said}"
    );
    assert!(said.contains("lemonfiber reissue ana"), "{said}");
    assert!(said.contains("is switched off once"), "{said}");

    let gone = open(&["9"]);
    offers.extend(gone.iter().map(|(id, offer)| (id.clone(), offer.clone())));
    let removed = BTreeMap::new();
    let whole = |judged: &Judged| {
        told(
            judged,
            &offers,
            (&|id| id == "2", &|_| false),
            (&removed, after(1)),
        )
    };
    let said = whole(&judged);
    assert_eq!(said.len(), 2);
    assert!(
        said.concat().contains("nothing is sure to close"),
        "{said:?}"
    );
    judged.outside = Some("accounts.example".to_owned());
    assert!(whole(&judged).is_empty());
}

/// An account that is gone is counted while its invitation would have been good, and not where the
/// decline service took it back.
#[test]
fn who_has_no_account_any_more_is_counted_until_the_invitation_runs_out() {
    let offers = open(&["1", "2", "3"]);
    let household = [account("1", "ana")];
    let seen = Seen {
        household: &household,
        offers: &offers,
    };
    let removed = BTreeMap::from([("2".to_owned(), "bo".to_owned())]);

    let said = astray(&seen, &removed, after(47)).unwrap_or_default();
    assert!(said.contains(" 1 had an account"), "{said}");

    assert_eq!(astray(&seen, &removed, after(48)), None);
    let everybody = BTreeMap::from(["2", "3"].map(|id| (id.to_owned(), String::new())));
    assert_eq!(astray(&seen, &everybody, after(47)), None);
}
