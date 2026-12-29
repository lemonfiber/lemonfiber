use super::{noted, on_record, taken_up, Accesses, Chosen, OnRecord, TakenUp, Way, RECORD};
use crate::app::Ctx;
use crate::instant::Instant;
use crate::ports::service::{Access as Allowed, ClaimedAt, Member};
use crate::test_support::a_context;

/// A context whose record is `kept`, where one is.
fn a_house(kept: Option<&str>) -> Ctx {
    let scratch = lemonfiber_fixtures::scratch::Scratch::named("accesses");
    let env = scratch.join(".env");
    let mut context = a_context().holding(scratch).build();
    if let Some(kept) = kept {
        let _ = std::fs::write(env.with_file_name(RECORD), kept);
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
        access.chosen = Some(chosen)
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
    let told = taken_up(&member("1"), now, &OnRecord::Missing, None);
    assert_eq!(told, TakenUp::NotKnown);
}
