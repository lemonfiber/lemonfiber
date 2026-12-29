//! A full disk stopping the household asking, and giving back what it took.

use super::*;

/// The same, on a volume with no room left, keeping the transport so what was
/// written to the request service can be read back off it.
fn no_room_with(fake: &Fake, tag: &str) -> (Ctx, Arc<Transport>) {
    let transport = fake.transport();
    (ctx_over(Arc::clone(&transport), tag, true), transport)
}

/// Where this context keeps what the disk is holding back.
fn record_of(ctx: &Ctx) -> std::path::PathBuf {
    ctx.settings
        .env_file
        .as_ref()
        .map(|env| env.with_file_name("held-back.json"))
        .unwrap_or_default()
}

/// A household the request service holds an account for, able to ask for things: taking
/// its asking away answers `held`, and giving it back answers `given`.
fn asking_household(held: Answer, given: Answer) -> Fake {
    Fake {
        account: Some("5"),
        may_ask: request_service::answered(&Holding { taken: 32 }),
        holding: (held, given),
        ..Fake::default()
    }
}

/// [`asking_household`], taking `taken` away and giving anything back.
fn taking(taken: u64) -> Fake {
    Fake {
        may_ask: request_service::answered(&Holding { taken }),
        ..asking_household(
            request_service::answered(&Holding { taken }),
            request_service::taken(),
        )
    }
}

/// The member the request service was asked to take the asking of, in order.
fn held_back(transport: &Arc<Transport>) -> Vec<String> {
    request_service::told(&transport.requests(), "hold_requests", "id")
}

/// What the request service was asked to give back, by member, in order.
fn given_back(transport: &Arc<Transport>) -> Vec<(String, u64)> {
    let sent = transport.requests();
    request_service::told::<String>(&sent, "release_requests", "id")
        .into_iter()
        .zip(
            request_service::told::<Holding>(&sent, "release_requests", "holding")
                .into_iter()
                .map(|holding| holding.taken),
        )
        .collect()
}

/// A household the request service no longer holds an account for.
fn gone() -> Fake {
    Fake {
        account: None,
        ..Fake::default()
    }
}

/// A full disk stops the household asking, and writes down what it took.
///
/// The block a full disk needs and the sentence explaining it go out on the one
/// reading. What is taken has to be written down because giving it back is not a
/// grant: what a household may ask for is the operator's to decide.
#[tokio::test]
async fn a_full_disk_stops_the_household_asking_and_writes_down_what_it_took() {
    let (context, transport) = no_room_with(&taking(32), "held-back");

    let report = household(&context, None).await.unwrap_or_default();

    assert!(
        report
            .findings
            .iter()
            .all(|said| !said.said.contains("would not stop")),
        "{report:?}"
    );
    assert_eq!(
        held_back(&transport),
        vec!["5".to_owned()],
        "the household was left able to ask for what cannot be fetched"
    );
    let kept = std::fs::read_to_string(record_of(&context)).unwrap_or_default();
    assert!(
        kept.contains(r#""5":32"#),
        "what was taken was not written down: {kept}"
    );
}

/// A disk with room again gives back exactly what was taken, and nothing else.
///
/// What came off is handed back as it was taken, rather than an account restored.
#[tokio::test]
async fn a_disk_with_room_gives_back_exactly_what_was_taken() {
    let transport = taking(0).transport();
    let context = ctx_over(Arc::clone(&transport), "given-back", false);
    let _ = std::fs::write(record_of(&context), r#"{"5":32}"#);

    let report = household(&context, None).await.unwrap_or_default();

    assert!(report.available, "{report:?}");
    assert_eq!(
        given_back(&transport),
        vec![("5".to_owned(), 32)],
        "what was given back was not what was taken"
    );
    let kept = std::fs::read_to_string(record_of(&context)).unwrap_or_default();
    assert_eq!(
        kept, "{}",
        "somebody stayed written down as held back: {kept}"
    );
}

/// A service that will not stop the asking says so, rather than reporting a block.
#[tokio::test]
async fn a_service_that_will_not_stop_the_asking_says_so() {
    let (context, _) = no_room_with(
        &asking_household(request_service::refusing(), request_service::taken()),
        "unstoppable",
    );

    let report = household(&context, None).await.unwrap_or_default();

    assert!(
        report
            .findings
            .iter()
            .any(|said| said.said.contains("would not stop the household asking")),
        "{report:?}"
    );
    let kept = std::fs::read_to_string(record_of(&context)).unwrap_or_default();
    assert!(
        kept.contains(r#""5":32"#),
        "what may have been taken was not written down: {kept}"
    );
}

/// A request service that will not say what somebody may ask for has nothing taken from it,
/// since there would be nothing to give back.
#[tokio::test]
async fn nothing_is_taken_where_what_a_member_may_ask_for_cannot_be_read() {
    for (tag, unread) in [
        ("unread", request_service::unavailable()),
        (
            "unsupported",
            crate::test_support::media::refused(lemonfiber_contract::wire::Kind::Unsupported),
        ),
    ] {
        let (context, transport) = no_room_with(
            &Fake {
                may_ask: unread,
                ..taking(32)
            },
            tag,
        );

        let report = household(&context, None).await.unwrap_or_default();

        assert!(
            report
                .findings
                .iter()
                .any(|said| said.said.contains("would not stop the household asking")),
            "{tag}: {report:?}"
        );
        assert!(held_back(&transport).is_empty(), "{tag}");
        assert!(!record_of(&context).exists(), "{tag}");
    }
}

/// Somebody nothing came off, though they could ask a moment before, stays written down with
/// what they could ask for: it may have come off unheard.
#[tokio::test]
async fn somebody_nothing_came_off_stays_written_down() {
    let (context, transport) = no_room_with(
        &asking_household(
            request_service::answered(&Holding { taken: 0 }),
            request_service::taken(),
        ),
        "nothing-came-off",
    );

    let _ = household(&context, None).await;

    assert_eq!(held_back(&transport), ["5"]);
    let kept = std::fs::read_to_string(record_of(&context)).unwrap_or_default();
    assert!(kept.contains(r#""5":32"#), "{kept}");
}

/// Somebody written down who may ask for something as it would go back is left as they are:
/// nothing was taken from them, or the operator has decided since.
#[tokio::test]
async fn somebody_who_may_ask_already_is_given_nothing_and_forgotten() {
    let transport = taking(128).transport();
    let context = ctx_over(Arc::clone(&transport), "may-already", false);
    let _ = std::fs::write(record_of(&context), r#"{"5":32}"#);

    let _ = household(&context, None).await;

    assert!(given_back(&transport).is_empty());
    let kept = std::fs::read_to_string(record_of(&context)).unwrap_or_default();
    assert_eq!(kept, "{}");
}

/// A member nothing was taken from, as the request service answers for an owner, is not
/// written down as held back: there is nothing to give back.
#[tokio::test]
async fn an_owner_is_not_written_down_as_held_back() {
    let (context, _) = no_room_with(&taking(0), "the-owner");

    let report = household(&context, None).await.unwrap_or_default();

    assert!(report.available, "{report:?}");
    assert!(
        !record_of(&context).exists(),
        "the owner was written down as held back"
    );
}

/// A service that will not give it back keeps the record, so the next reading tries.
#[tokio::test]
async fn a_service_that_will_not_give_it_back_keeps_the_record() {
    let context = ctx_over(
        Fake {
            may_ask: request_service::answered(&Holding { taken: 0 }),
            ..asking_household(
                request_service::answered(&Holding { taken: 0 }),
                request_service::refusing(),
            )
        }
        .transport(),
        "still-held",
        false,
    );
    let _ = std::fs::write(record_of(&context), r#"{"5":32}"#);

    let report = household(&context, None).await.unwrap_or_default();

    assert!(
        report
            .findings
            .iter()
            .any(|said| said.said.contains("give the household back")),
        "{report:?}"
    );
    let kept = std::fs::read_to_string(record_of(&context)).unwrap_or_default();
    assert!(
        kept.contains(r#""5":32"#),
        "the record was forgotten: {kept}"
    );
}

/// Where what somebody may ask for cannot be read, nothing is given back and the record is
/// kept, so the next reading tries.
#[tokio::test]
async fn nothing_is_given_back_where_what_a_member_may_ask_for_cannot_be_read() {
    let transport = Fake {
        may_ask: request_service::unavailable(),
        ..taking(32)
    }
    .transport();
    let context = ctx_over(Arc::clone(&transport), "still-unread", false);
    let _ = std::fs::write(record_of(&context), r#"{"5":32}"#);

    let report = household(&context, None).await.unwrap_or_default();

    assert!(
        report
            .findings
            .iter()
            .any(|said| said.said.contains("give the household back")),
        "{report:?}"
    );
    assert!(given_back(&transport).is_empty());
    let kept = std::fs::read_to_string(record_of(&context)).unwrap_or_default();
    assert!(kept.contains(r#""5":32"#), "{kept}");
}

/// A record that cannot be written is said out loud rather than swallowed.
///
/// Silence there would leave an operator believing a household could be let go
/// again from a note that was never made.
#[tokio::test]
async fn a_record_that_cannot_be_written_is_said_out_loud() {
    let (context, transport) = no_room_with(&taking(32), "unwritable");
    // A directory standing where the record goes, which is the one way to make the
    // write fail without making the settings unreachable as well.
    let _ = std::fs::create_dir_all(record_of(&context));

    let report = household(&context, None).await.unwrap_or_default();

    assert!(
        report
            .findings
            .iter()
            .any(|said| said.said.contains("could not be written down")),
        "{report:?}"
    );
    assert!(
        held_back(&transport).is_empty(),
        "somebody was held back with nothing written down to give it back from"
    );
}

/// A member the request service no longer holds is forgotten rather than carried.
///
/// An account that has gone is nothing to give anything back to, which the request
/// service answers as given back, and a record that kept the line would carry somebody
/// who left for as long as the household did.
#[tokio::test]
async fn a_member_the_service_no_longer_holds_is_forgotten() {
    let transport = gone().transport();
    let context = ctx_over(Arc::clone(&transport), "gone", false);
    let _ = std::fs::write(record_of(&context), r#"{"5":32}"#);

    let report = household(&context, None).await.unwrap_or_default();

    assert!(report.available, "{report:?}");
    let kept = std::fs::read_to_string(record_of(&context)).unwrap_or_default();
    assert_eq!(kept, "{}", "somebody who left stayed written down: {kept}");
}

/// Nothing is taken from a member the request service no longer holds either.
#[tokio::test]
async fn nothing_is_taken_from_a_member_who_is_gone() {
    let (context, transport) = no_room_with(&gone(), "gone-full");

    let report = household(&context, None).await.unwrap_or_default();

    assert!(report.available, "{report:?}");
    assert!(
        held_back(&transport).is_empty(),
        "an account that is gone was written to"
    );
    assert!(
        !record_of(&context).exists(),
        "an account that is gone was written down as held back"
    );
}

/// A rehearsal takes nothing away from anybody, however full the disk is.
#[tokio::test]
async fn a_rehearsal_takes_nothing_away() {
    let (context, transport) = no_room_with(&taking(32), "rehearsed");

    let report = household(&context.rehearsing(), None)
        .await
        .unwrap_or_default();

    assert!(report.available, "{report:?}");
    assert!(
        held_back(&transport).is_empty(),
        "a rehearsal stopped a household asking"
    );
}

/// Somebody linked while the disk is full is held back with everybody else, and let go
/// with exactly what was taken once there is room.
#[tokio::test]
async fn somebody_linked_on_a_full_disk_is_held_back_and_given_back_exactly_that() {
    let (context, transport) = no_room_with(&taking(32), "linked-full");
    let Ok(manifest) = context.stack.checked_manifest(context.today()) else {
        unreachable!("the shipped stack does not read");
    };
    let Some(access) = crate::app::targets::household_requests(&context, &manifest).await else {
        unreachable!("the request service could not be reached");
    };
    let requests = access.requests.as_ref();

    super::super::once_linked(&context, requests, &["a1".to_owned()]).await;

    assert_eq!(held_back(&transport), ["5"]);
    let kept = std::fs::read_to_string(record_of(&context)).unwrap_or_default();
    assert!(kept.contains(r#""5":32"#), "{kept}");

    let room = taking(0).transport();
    let context = context.with_http(room.clone());
    let Some(access) = crate::app::targets::household_requests(&context, &manifest).await else {
        unreachable!("the request service could not be reached");
    };
    let said = super::super::holding::as_the_disk_stands(
        &context,
        access.requests.as_ref(),
        &["5"],
        false,
        false,
    )
    .await;

    assert!(said.is_empty(), "{said:?}");
    assert_eq!(given_back(&room), [("5".to_owned(), 32)]);
    let kept = std::fs::read_to_string(record_of(&context)).unwrap_or_default();
    assert_eq!(kept, "{}");
}
