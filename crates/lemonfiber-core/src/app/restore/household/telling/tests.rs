use super::{ruling, said, untold};
use crate::app::staying::alone::Stuck;
use crate::app::staying::Out;
use crate::model::KeptOutHow;
use crate::ports::service::Untried;
use crate::test_support::{a_context, an_installed};

/// Somebody called `name` who administers the media server and could not be kept out of it.
fn stuck(name: &str, is_untold: bool) -> Stuck {
    Stuck {
        id: name.to_owned(),
        name: name.to_owned(),
        why: "it refused".to_owned(),
        is_administrator: true,
        is_untold,
        is_removed: false,
    }
}

#[test]
fn how_far_back_the_removals_noted_here_reach_is_said() {
    let all = untold("jellyfin", "it did not answer", true);
    assert!(
        all.contains("removed since the backup is kept out, and"),
        "{all}"
    );
    let some = untold("jellyfin", "it did not answer", false);
    assert!(some.contains("as far as this machine noted it"), "{some}");
}

/// Two are named as two, whether or not it could be told that they have a password, and a media
/// server that publishes no port is named by its plugin.
#[test]
fn several_who_administer_it_are_named_together() {
    let ctx = a_context().build();
    let would = an_installed("jellyfin", Vec::new());
    let shut = |stuck: &[Stuck], is_by_hand: bool| {
        let came = ruling(&ctx, &would, stuck, is_by_hand).household_shut;
        came.map(|one| (one.why, one.remedy)).unwrap_or_default()
    };

    let (why, remedy) = shut(&[stuck("Ada", true), stuck("Eve", true)], true);
    assert!(
        why.starts_with("Ada, Eve administer the media server"),
        "{why}"
    );
    assert!(
        why.contains("whether those accounts have a password"),
        "{why}"
    );
    assert!(remedy.contains("open jellyfin here"), "{remedy}");
    assert!(remedy.contains("role from Ada, Eve"), "{remedy}");

    let (why, _) = shut(&[stuck("Ada", true)], false);
    assert!(why.starts_with("Ada administers the media server"), "{why}");
    assert!(why.contains("whether that account has a password"), "{why}");
}

/// Whoever signs in through an outside service gets no way back in from here.
#[test]
fn an_account_an_outside_service_answers_for_names_no_way_back() {
    let by = "ldap".to_owned();
    let kept = said("Bea", &Out::Untold(Untried::Outside { by }));
    assert_eq!((kept.how, kept.again), (KeptOutHow::SwitchedOff, None));
    assert!(kept.why.is_some());
}
