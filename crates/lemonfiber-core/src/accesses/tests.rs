use super::{
    Access, Accesses, Chosen, OnRecord, RECORD, TakenUp, Way, kept_over, noted, on_record, taken_up,
};
use crate::app::Ctx;
use crate::instant::Instant;
use crate::invitation::Offer;
use crate::ports::service::{
    Access as Allowed, ClaimedAt, Member, PasswordChanged, PasswordsChanged,
};
use crate::test_support::a_context;

/// A context whose record is `kept`, where one is.
fn a_house(kept: Option<&str>) -> Ctx {
    let scratch = lemonfiber_fixtures::scratch::Scratch::named("accesses");
    let _ = std::fs::create_dir_all(&scratch);
    let env = scratch.join(".env");
    let mut context = a_context().holding(scratch).build();
    if let Some(kept) = kept {
        assert!(std::fs::write(env.with_file_name(RECORD), kept).is_ok());
    }
    context.settings.env_file = Some(env);
    context
}

fn member(id: &str) -> Member {
    Member {
        id: id.to_owned(),
        name: format!("{id}-name"),
        claimed: true,
        tells_password: false,
        last_signed_in: None,
        locks: None,
        taken_out: crate::ports::service::TakenOut::NotKnown,
        access: Allowed::default(),
        last_seen: None,
    }
}

fn read(ctx: &Ctx) -> Option<Accesses> {
    match on_record(ctx) {
        OnRecord::Read(held) => Some(held),
        OnRecord::Missing | OnRecord::Unreadable(_) => None,
    }
}

#[test]
fn a_record_that_is_missing_is_told_apart_from_one_that_cannot_be_read() {
    assert!(matches!(on_record(&a_house(None)), OnRecord::Missing));
    for kept in [
        "",
        "null",
        "[7]",
        "{}",
        r#"{"accounts":{"1":{"name":"ana","else":1}}}"#,
    ] {
        let house = a_house(Some(kept));
        assert!(
            matches!(on_record(&house), OnRecord::Unreadable(_)),
            "{kept}"
        );
    }
    let house = a_house(Some(r#"{"accounts":{}}"#));
    assert_eq!(read(&house), Some(Accesses::default()));
}

#[test]
fn what_is_noted_of_one_account_leaves_every_other_as_it_was() {
    let house = a_house(None);
    let at = house.stamp();
    let chosen = Chosen {
        at,
        by: ClaimedAt::Contract.into(),
        finished: true,
    };
    let first = noted(&house, &member("1"), &mut |access| access.reset = Some(at));
    let second = noted(&house, &member("2"), &mut |access| {
        access.chosen = Some(chosen);
    });
    let third = noted(&house, &member("1"), &mut |access| access.owed = Some(at));
    assert!(first.is_ok() && second.is_ok() && third.is_ok());

    let accounts = read(&house).unwrap_or_default().accounts;
    let one = accounts.get("1").cloned().unwrap_or_default();
    let two = accounts.get("2").cloned().unwrap_or_default();
    assert_eq!(
        (one.reset, one.owed, one.chosen),
        (Some(at), Some(at), None)
    );
    assert_eq!((two.reset, two.chosen), (None, Some(chosen)));
    assert_eq!((two.name.as_str(), chosen.by), ("2-name", Way::App));
}

#[test]
fn a_record_that_cannot_be_read_is_not_written_over() {
    let house = a_house(Some("not a record"));
    let written = noted(&house, &member("1"), &mut |access| access.owed = None);

    assert!(written.is_err());
    let at = crate::app::targets::beside_env(&house, RECORD).unwrap_or_default();
    let left = std::fs::read_to_string(at).unwrap_or_default();
    assert_eq!(left, "not a record");
}

#[test]
fn a_password_chosen_on_the_page_is_told_apart_from_one_chosen_in_the_app() {
    assert_eq!(Way::from(ClaimedAt::Page), Way::Page);
    assert_eq!(Way::from(ClaimedAt::Contract), Way::App);
}

#[test]
fn an_account_the_server_calls_claimed_is_not_taken_up_on_that_word() {
    let now: Instant = a_house(None).stamp();
    let offer = Offer::begun(now);
    let told = taken_up(&member("1"), &offer, &OnRecord::Missing, None, now);
    assert_eq!(told, TakenUp::NotKnown);
}

/// Seconds after the clock's day began.
fn at(seconds: u64) -> Instant {
    a_house(None).stamp().later(seconds)
}

/// The media server's record of the password of `id` changed at each of `moments`.
fn changed(id: &str, reaches_back: bool, moments: &[Option<u64>]) -> PasswordsChanged {
    PasswordsChanged {
        reaches_back,
        changed: moments
            .iter()
            .map(|moment| PasswordChanged {
                member: id.to_owned(),
                at: moment.map(at),
            })
            .collect(),
    }
}

/// What is on record where `chosen` is the last password somebody chose on account 1.
fn holding(chosen: Chosen) -> OnRecord {
    let access = Access {
        chosen: Some(chosen),
        ..Access::default()
    };
    OnRecord::Read(Accesses {
        claims_read: None,
        accounts: [("1".to_owned(), access)].into(),
    })
}

fn choosing(seconds: u64, by: Way, finished: bool) -> Chosen {
    Chosen {
        at: at(seconds),
        by,
        finished,
    }
}

/// An offer made at 100 on account 1, held against `held` and `changed`.
fn told(held: &OnRecord, changed: Option<&PasswordsChanged>) -> TakenUp {
    taken_up(&member("1"), &Offer::begun(at(100)), held, changed, at(900))
}

#[test]
fn nobody_took_up_an_offer_only_where_the_server_can_say_so() {
    for nothing in [
        changed("1", true, &[]),
        changed("1", true, &[Some(40), Some(100)]),
        changed("2", true, &[Some(200), None]),
    ] {
        assert_eq!(told(&OnRecord::Missing, Some(&nothing)), TakenUp::No);
    }
    for unsure in [
        changed("1", false, &[]),
        changed("1", true, &[None]),
        changed("1", true, &[Some(40), None]),
    ] {
        assert_eq!(told(&OnRecord::Missing, Some(&unsure)), TakenUp::NotKnown);
    }
    let unread = on_record(&a_house(Some("not a record")));
    let nothing = changed("1", true, &[]);
    assert_eq!(told(&unread, Some(&nothing)), TakenUp::NotKnown);
}

#[test]
fn a_password_changed_since_is_somebodys_own_whatever_else_is_not_known() {
    let there = choosing(200, Way::MediaServer, true);
    let unread = on_record(&a_house(Some("not a record")));
    for held in [&OnRecord::Missing, &unread] {
        for reaches_back in [true, false] {
            let since = changed("1", reaches_back, &[Some(150), Some(200), None]);
            assert_eq!(told(held, Some(&since)), TakenUp::Yes(there));
        }
    }
}

#[test]
fn a_claim_on_record_counts_from_the_offer_it_was_made_on() {
    let nothing = changed("1", true, &[]);
    let page = choosing(150, Way::Page, true);
    assert_eq!(told(&holding(page), None), TakenUp::Yes(page));
    let at_once = choosing(100, Way::App, true);
    assert_eq!(told(&holding(at_once), None), TakenUp::Yes(at_once));

    for finished in [true, false] {
        let before = holding(choosing(99, Way::Page, finished));
        assert_eq!(told(&before, Some(&nothing)), TakenUp::No);
        assert_eq!(told(&before, None), TakenUp::NotKnown);
    }
}

#[test]
fn a_claim_only_begun_is_neither_finished_nor_nothing() {
    let begun = choosing(150, Way::Page, false);
    let nothing = changed("1", true, &[]);
    assert_eq!(told(&holding(begun), Some(&nothing)), TakenUp::Yes(begun));
    assert_eq!(told(&holding(begun), None), TakenUp::Yes(begun));

    let took = changed("1", true, &[Some(151)]);
    let finished = choosing(151, Way::Page, true);
    assert_eq!(told(&holding(begun), Some(&took)), TakenUp::Yes(finished));
}

/// A restore keeps what this machine has on record, also where that does not read as a record,
/// and takes the backup's only where this machine has none.
#[test]
fn a_restore_keeps_this_machines_record_and_takes_the_backups_only_where_there_is_none() {
    for (ours, theirs, kept) in [
        (Some("ours"), Some("the backup's"), Some("ours")),
        (Some("ours"), None, Some("ours")),
        (None, Some("the backup's"), Some("the backup's")),
        (None, None, None),
    ] {
        let scratch = lemonfiber_fixtures::scratch::Scratch::named("accesses-kept");
        let (config, staged) = (scratch.join("config"), scratch.join("staged"));
        for (directory, held) in [(&config, ours), (&staged, theirs)] {
            assert!(std::fs::create_dir_all(directory).is_ok());
            if let Some(held) = held {
                assert!(std::fs::write(directory.join(RECORD), held).is_ok());
            }
        }

        assert!(kept_over(&config, &staged).is_ok());

        let left = std::fs::read_to_string(staged.join(RECORD)).ok();
        assert_eq!(left.as_deref(), kept, "{ours:?} beside {theirs:?}");
    }
}

/// A record of this machine's that is there and cannot be read stops the restore rather than
/// giving way to the backup's.
#[test]
fn a_record_that_cannot_be_read_never_gives_way_to_a_backups() {
    let scratch = lemonfiber_fixtures::scratch::Scratch::named("accesses-unread");
    let (config, staged) = (scratch.join("config"), scratch.join("staged"));
    assert!(std::fs::create_dir_all(config.join(RECORD)).is_ok());
    assert!(std::fs::create_dir_all(&staged).is_ok());

    assert!(kept_over(&config, &staged).is_err());
}
