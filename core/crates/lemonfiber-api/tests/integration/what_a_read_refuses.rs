//! What a read refuses, asked for through the router a request meets.
//!
//! The other half of the same seam. What a read *answers* is next door; this is
//! every way of asking that is not answered — a name the stack does not declare, a
//! parameter a read does not take, a count past what it will gather — and the
//! refusal each one earns.
//!
//! Apart because they are two questions, and together they outgrew what one file
//! is held to: three reads landing at once put the pair past the cap, and no one
//! of them crossed it alone.

use crate::reading;
use lemonfiber_api::refusal::Refusal;
use reading::*;
#[tokio::test]
async fn a_form_this_stack_does_not_declare_is_refused_as_missing() {
    // The same reading arrived at from a stack rather than from a compiled-in
    // table: the form named is the whole of what was asked for, and there is no
    // such form.
    let seen = asked(world(running(), stack()), "/api/forms?form=nonsense").await;
    assert!(
        seen.is_some_and(|(status, body)| status == StatusCode::NOT_FOUND
            && body.starts_with(r#"{"api_version":1,"kind":"error","data":{"code":"FORM-2""#)),
        "a form the stack does not declare is missing, not a failure of this machine"
    );
}

#[tokio::test]
async fn narrowing_the_services_to_a_form_that_is_not_one_is_refused_as_missing() {
    // Two reads take the same parameter, and a name that names nothing names
    // nothing in both of them.
    let seen = asked(world(running(), stack()), "/api/services?form=nonsense").await;
    assert!(
        seen.is_some_and(
            |(status, body)| status == StatusCode::NOT_FOUND && body.contains(r#""code":"FORM-2""#)
        ),
        "the reading does not turn on which endpoint asked"
    );
}

#[tokio::test]
async fn a_command_that_could_not_be_carried_out_answers_with_the_failure() {
    // The envelope a failure gets under `--json`, because a caller that asked for
    // something it could parse asked about the failures most of all.
    //
    // Nothing about the request was wrong here, so it keeps the status that says
    // so: a stack this machine cannot read is this machine's to fix.
    let seen = asked(world(running(), nowhere()), "/api/status").await;
    assert!(
        seen.is_some_and(|(status, body)| status == StatusCode::INTERNAL_SERVER_ERROR
            && body.starts_with(r#"{"api_version":1,"kind":"error","data":{"code":"#)),
        "a failure is an envelope too"
    );
}

#[tokio::test]
async fn a_log_read_that_could_not_be_opened_answers_with_the_failure() {
    let seen = asked(world(Reporting::absent(), stack()), "/api/logs").await;
    assert!(
        seen.is_some_and(|(status, body)| status == StatusCode::INTERNAL_SERVER_ERROR
            && body.starts_with(r#"{"api_version":1,"kind":"error""#)),
        "an engine that is not there is said in the same envelope"
    );
}

#[tokio::test]
async fn a_request_carrying_no_token_never_reaches_a_read() {
    assert_eq!(
        answered(
            world(running(), stack()),
            "/api/status",
            &[("host", "127.0.0.1:8471")]
        )
        .await,
        refused(
            Refusal::NotAdmitted,
            "This request carried no token, session or key this run admits."
        )
    );
}

#[tokio::test]
async fn a_path_this_surface_does_not_serve_is_refused_before_it_is_looked_for() {
    // The guard wraps the whole tree, so which paths exist is not something an
    // unauthenticated caller can map by watching the status change.
    let turned_away = answered(
        world(running(), stack()),
        "/api/secrets",
        &[("host", "127.0.0.1:8471")],
    )
    .await;
    assert!(
        turned_away.is_some_and(|(status, _)| status == StatusCode::FORBIDDEN),
        "an unknown path with no token is refused, not reported missing"
    );

    let carrying = asked(world(running(), stack()), "/api/secrets").await;
    assert!(
        carrying.is_some_and(|(status, _)| status == StatusCode::NOT_FOUND),
        "carrying the token, it is simply not there"
    );
}

#[tokio::test]
async fn an_answer_that_could_not_be_rendered_is_not_invented() {
    // Reachable only by being called: these payloads are plain data, so no command
    // can produce one. Answering with an empty document would be worse than saying
    // plainly that there is no answer.
    let response = enveloped(StatusCode::OK, None);
    assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);

    let body = to_bytes(response.into_body(), usize::MAX).await;
    let read: serde_json::Value = body
        .ok()
        .and_then(|body| serde_json::from_slice(&body).ok())
        .unwrap_or_default();
    assert_eq!(
        read.pointer("/data/summary")
            .and_then(serde_json::Value::as_str),
        Some("This answer could not be rendered.")
    );
    assert_eq!(
        read.pointer("/data/code")
            .and_then(serde_json::Value::as_str),
        Some(Refusal::Unrenderable.code().as_str())
    );
}

#[test]
fn a_read_no_name_reaches_is_refused_rather_than_invented() {
    // Reachable only by being called: the router serves a fixed set of paths, so no
    // request arrives here under a name this surface does not answer. What reaches
    // it is another surface asking by name, and a name that reaches no read has to
    // be told so rather than quietly answered with something else.
    assert_eq!(
        table::named("/api/secrets", table::Wanted::default()),
        Err(Refusal::NoSuchRead)
    );
}

/// Whether `body` is the refusal of a read that does not exist, or no refusal at all.
fn unserved(body: &str) -> bool {
    let code = serde_json::from_str::<serde_json::Value>(body)
        .ok()
        .and_then(|read| {
            read.pointer("/data/code")
                .and_then(serde_json::Value::as_str)
                .map(str::to_owned)
        });
    code.is_none_or(|code| code == Refusal::NoSuchRead.code().as_str())
}

#[tokio::test]
async fn every_read_this_surface_offers_by_name_is_one_it_serves() {
    // The converse of the table being reachable by name: a name offered to another
    // surface and served by nothing here would be a read only that surface could
    // make. Asked for rather than read out of the source, so what is proven is that
    // the path answers and not that somebody wrote it down twice. A read of something
    // this stack does not run answers `404` under a code of its own, so only the code
    // a read that does not exist answers with counts as missing.
    let mut missing: Vec<&str> = Vec::new();
    for read in table::OFFERED {
        let answered = asked(world(running(), stack()), read).await;
        if answered.is_none_or(|(status, body)| status == StatusCode::NOT_FOUND && unserved(&body))
        {
            missing.push(read);
        }
    }

    assert!(missing.is_empty(), "{missing:?}");
}

#[tokio::test]
async fn a_setting_asked_for_under_a_name_this_read_does_not_take_is_refused() {
    // The defect, in the spelling it was found in. `keys` is one letter from `key`,
    // and the answer to it was every setting this stack has: the values are withheld
    // and the names are not, so a mistyped request handed over the map.
    let seen = asked(
        configured("misspelled", &kept()),
        "/api/config?keys=LEMONFIBER_USENET",
    )
    .await;

    assert_eq!(
        seen.as_ref().map(|(status, _)| *status),
        Some(StatusCode::BAD_REQUEST),
        "a parameter this read does not take is refused"
    );
    assert!(
        seen.as_ref()
            .is_some_and(|(_, body)| body.contains(r#""code":"READ-1""#)),
        "and refused under the code that says which mistake it was: {seen:?}"
    );
    assert!(
        seen.is_some_and(|(_, body)| !body.contains("PROXY_TOKEN")),
        "and nothing about the settings is answered on the way past"
    );
}

#[tokio::test]
async fn the_refusal_names_what_the_read_does_take() {
    // A caller here has misspelled something, and what the read takes is short
    // enough to be the answer rather than a pointer at one.
    let seen = asked(world(running(), stack()), "/api/config?keys=x").await;
    assert!(
        seen.is_some_and(|(_, body)| body.contains("It takes key.")),
        "the way forward is the name that was meant"
    );
}

#[tokio::test]
async fn a_read_that_takes_nothing_refuses_a_parameter_all_the_same() {
    // The reads a check written per handler would never have covered: they took no
    // query string, so there was nowhere to write one.
    let seen = asked(world(running(), stack()), "/api/status?nonsense=1").await;
    assert!(
        seen.is_some_and(|(status, body)| status == StatusCode::BAD_REQUEST
            && body.contains(r#""code":"READ-1""#)
            && body.contains("takes no parameters at all")),
        "a read with nothing to narrow by is still a read that was asked wrongly"
    );
}

#[tokio::test]
async fn the_glossary_refuses_a_misspelled_word_rather_than_listing_every_word() {
    let seen = asked(world(running(), stack()), "/api/explain?words=indexer").await;
    assert!(
        seen.is_some_and(|(status, body)| status == StatusCode::BAD_REQUEST
            && body.contains(r#""code":"READ-1""#)
            && !body.contains(r#""word":"hardlink""#)),
        "the whole vocabulary is not the answer to a question about one word"
    );
}

#[tokio::test]
async fn the_checks_refuse_a_misspelled_narrowing_rather_than_running_the_suite() {
    // A narrowing with two letters swapped, which ran every check there is —
    // including the ones that reach the services — for a request about the disk.
    let seen = asked(world(running(), stack()), "/api/checks?onyl=storage").await;
    assert!(
        seen.is_some_and(|(status, body)| status == StatusCode::BAD_REQUEST
            && body.contains(r#""code":"READ-1""#)
            && !body.contains(r#""kind":"doctor""#)),
        "a narrowing that was misspelled is not a request for everything"
    );
}

#[tokio::test]
async fn a_removal_this_build_does_not_know_is_refused_rather_than_read_as_the_safest() {
    // Naming a removal that is none of the four is a spelling to correct, not a
    // request for whichever one this shape happened to default to. On this subject
    // the default that would hurt is the one that takes the library, so the refusal
    // is the whole point: a word nobody recognises reaches no removal at all.
    let seen = asked(world(running(), stack()), "/api/uninstall?tier=everything").await;
    assert!(
        seen.is_some_and(|(status, body)| status == StatusCode::BAD_REQUEST
            && !body.contains(r#""kind":"uninstall""#)),
        "a removal that was misspelled reached one anyway"
    );
}

#[tokio::test]
async fn the_checks_refuse_the_widening_that_would_stop_them_being_a_read() {
    // The disturbing checks are reachable from a browser and not from here. This
    // endpoint answers a `GET`, and a run that took the tunnel away to prove the
    // killswitch would be a `GET` that stopped somebody's downloads — so the word is
    // refused at this door rather than honoured, and the action beside it is where
    // asking for it means asking for it.
    let seen = asked(world(running(), stack()), "/api/checks?disruptive=1").await;
    assert!(
        seen.is_some_and(|(status, body)| status == StatusCode::BAD_REQUEST
            && body.contains(r#""code":"READ-1""#)
            && body.contains("It takes only.")
            && !body.contains(r#""kind":"doctor""#)),
        "a read that disturbed something would not be a read"
    );
}

#[tokio::test]
async fn a_log_read_refuses_a_parameter_it_does_not_take() {
    // The one read that reaches no command still arrives at the same door.
    let seen = asked(world(running(), stack()), "/api/logs?lines=10").await;
    assert!(
        seen.is_some_and(|(status, body)| status == StatusCode::BAD_REQUEST
            && body.contains(r#""code":"READ-1""#)),
        "a read with no command behind it is not a read exempt from this"
    );
}

#[tokio::test]
async fn what_to_follow_given_twice_is_refused_rather_than_answered_for_the_first() {
    // Two titles named and one traced, with nothing said about the other: the
    // request was answered, about something it did not ask.
    let seen = asked(
        world(running(), stack()),
        "/api/trace?term=the+expanse&term=dune",
    )
    .await;
    assert!(
        seen.is_some_and(|(status, body)| status == StatusCode::BAD_REQUEST
            && body.contains(r#""code":"READ-2""#)
            && !body.contains("expanse")),
        "which of the two was meant is not something this can work out"
    );
}

#[tokio::test]
async fn a_form_may_be_named_more_than_once_because_it_names_one_of_several() {
    // The other half of the rule: two parameters carry lists, and naming a second
    // form is a wider request that was asked for.
    let seen = asked(
        world(running(), stack()),
        "/api/services?form=library&form=library",
    )
    .await;
    assert!(
        seen.is_some_and(|(status, _)| status == StatusCode::OK),
        "a repeat is refused only where one value was asked for"
    );
}

#[tokio::test]
async fn every_read_this_surface_serves_refuses_a_parameter_no_read_takes() {
    // The guard the sweep is finished by. Written against the whole list rather than
    // the reads that were known to be wrong, so the next read added arrives holding
    // this or fails here.
    let mut accepted: Vec<&str> = Vec::new();
    for read in table::OFFERED
        .iter()
        .copied()
        .chain(std::iter::once(table::LOGS))
    {
        let path = format!("{read}?nonsense=1");
        let seen = asked(world(running(), stack()), &path).await;
        let refused = seen.is_some_and(|(status, body)| {
            status == StatusCode::BAD_REQUEST && body.contains(r#""code":"READ-1""#)
        });
        if !refused {
            accepted.push(read);
        }
    }

    assert!(accepted.is_empty(), "{accepted:?}");
}

#[test]
fn a_name_that_reaches_no_read_takes_no_parameter_either() {
    // Asked of the table rather than through the router, because no path serves a
    // name like this — and a read added without a row must refuse everything rather
    // than accept everything, which is the direction this settles.
    let refused = table::wanted("/api/secrets", Some("key=LEMONFIBER_USENET"));
    let code = refused.err().map(|problem| problem.code.as_str());

    assert_eq!(code, Some("READ-1"));
}

#[tokio::test]
async fn a_line_count_past_what_this_read_will_gather_is_refused() {
    // The scrollback is gathered whole before any of it is answered, so the number
    // asked for here is the number of lines this machine holds at once.
    assert_eq!(
        asked(world(running(), stack()), "/api/logs?tail=4294967295").await,
        refused(
            Refusal::NotALineCount,
            "How many lines to begin with must be a number, and no more than 10000."
        )
    );
}

#[tokio::test]
async fn a_line_count_at_the_ceiling_is_still_asked_for() {
    // The ceiling is a ceiling and not a fence one short of it.
    let seen = asked(world(running(), stack()), "/api/logs?tail=10000").await;
    assert_eq!(seen.map(|(status, _)| status), Some(StatusCode::OK));
}

#[tokio::test]
async fn accounting_for_the_line_takes_nothing_and_refuses_a_parameter() {
    // A read never declares a limit. Something that named one here would be a read
    // that changes what everybody in the house experiences, so it is refused by
    // name rather than quietly ignored — and the action beside it is where a
    // declaration goes.
    let refused = table::wanted(table::BANDWIDTH, Some("down=50%"));

    assert_eq!(
        refused.err().map(|problem| problem.code.as_str()),
        Some("READ-1")
    );
}

#[tokio::test]
async fn accounting_for_the_disk_takes_nothing_and_refuses_a_parameter() {
    // There is no argument choosing what to reclaim, because that choice is never a
    // caller's — so there is nothing to narrow this by, and a name that reads as a
    // narrowing is refused rather than ignored.
    let refused = table::wanted(table::SPACE, Some("reclaim=seeding"));

    assert_eq!(
        refused.err().map(|problem| problem.code.as_str()),
        Some("READ-1")
    );
}

#[tokio::test]
async fn the_enumeration_takes_nothing_and_refuses_a_parameter() {
    // An enumeration a caller could narrow is one an operator could be shown half
    // of, and half of everything that leaves this machine reads as the whole of it.
    let refused = table::wanted(table::OUTBOUND, Some("reach=registry"));

    assert_eq!(
        refused.err().map(|problem| problem.code.as_str()),
        Some("READ-1")
    );
}

#[tokio::test]
async fn a_run_that_cannot_say_where_its_files_are_refuses_to_list_them() {
    // Not a guess at the usual place. A machine whose configuration home could not
    // be resolved is one whose files are somewhere this run cannot name, and
    // answering with the ordinary path would point a browser at a directory that may
    // be somebody else's.
    let seen = asked(world(running(), stack()), table::STORED).await;

    assert!(
        seen.is_some_and(|(status, body)| status == StatusCode::INTERNAL_SERVER_ERROR
            && body.contains(r#""code":"KEPT-1""#)),
        "a run with nowhere to look answered anyway"
    );
}

#[tokio::test]
async fn asking_where_this_copy_stands_about_two_versions_at_once_is_refused() {
    // One version to move to, and naming two is a request with two answers.
    // Answering about one of them would drop the other without saying so.
    let refused = table::wanted(table::UPDATE, Some("to=0.9.0&to=0.10.0"));

    assert_eq!(
        refused.err().map(|problem| problem.code.as_str()),
        Some("READ-2")
    );
}

/// Naming nobody is not a whole-household shelf, because there is no such thing: the
/// media server answers what is watchable per account, applying that account's age
/// limit and library access first. A read that fell back to everybody would be
/// answering a question with somebody else's answer.
#[tokio::test]
async fn a_shelf_asked_for_with_nobody_whose_it_is_is_refused() {
    assert_eq!(
        asked(world(running(), stack()), "/api/held").await,
        refused(
            Refusal::NoShelfWithoutAMember,
            "Whose shelf to read must be named."
        )
    );
}

#[tokio::test]
async fn a_shelf_asked_for_by_nobody_at_all_is_refused_the_same_way() {
    assert_eq!(
        asked(world(running(), stack()), "/api/held?member=").await,
        refused(
            Refusal::NoShelfWithoutAMember,
            "Whose shelf to read must be named."
        )
    );
}

#[tokio::test]
async fn a_count_of_holdings_that_is_not_a_number_is_refused() {
    assert_eq!(
        asked(world(running(), stack()), "/api/held?member=ada&most=lots").await,
        refused(
            Refusal::NotACount,
            "How many holdings to answer with must be a whole number."
        )
    );
}

/// Nought holdings is a request for an answer that says nothing, and it is refused
/// rather than served: an empty shelf is a fact about a household, and one produced by
/// the count asked for would be that fact said about somebody it is not true of.
#[tokio::test]
async fn a_shelf_of_no_holdings_at_all_is_refused_rather_than_answered_empty() {
    assert_eq!(
        asked(world(running(), stack()), "/api/held?member=ada&most=0").await,
        refused(
            Refusal::NotACount,
            "How many holdings to answer with must be a whole number."
        )
    );
}

/// **Refused rather than cut down to the ceiling.** A caller handed five hundred after
/// asking for five thousand has been told that is the shelf, and a narrower answer
/// wearing the shape of the answer is the same defect as a wider one.
#[tokio::test]
async fn more_holdings_than_one_read_answers_with_is_refused_not_quietly_cut_down() {
    assert_eq!(
        asked(world(running(), stack()), "/api/held?member=ada&most=5000").await,
        refused(
            Refusal::TooManyAtOnce,
            "That is more holdings than one read answers with."
        )
    );
}

/// Naming no count is answered, at the length one screen holds.
///
/// The only one of the four counts that is not a refusal, and it is here beside them
/// because it is the same boundary read from the other side: the arm that answers is
/// what says the other three are refusing something rather than refusing everything.
#[test]
fn a_shelf_asked_for_with_no_count_is_read_to_what_one_screen_holds() {
    let named = table::wanted(table::HELD, Some("member=ada"))
        .ok()
        .and_then(|given| table::named(table::HELD, given).ok());

    assert_eq!(
        named,
        Some(Command::Held(lemonfiber_core::app::Shelf {
            member: lemonfiber_core::app::Whom::Named("ada".to_owned()),
            most: table::A_SHELF,
        }))
    );
}

#[tokio::test]
async fn a_shelf_at_the_ceiling_is_still_asked_for() {
    let seen = asked(world(running(), stack()), "/api/held?member=ada&most=500").await;
    assert!(
        seen.as_ref()
            .is_some_and(|(status, _)| *status != StatusCode::BAD_REQUEST),
        "the ceiling is the last count this answers, not the first it refuses: {seen:?}"
    );
}

/// What a read names, from a query string, or nothing where it is refused.
fn reached(read: &str, query: &str) -> Option<Command> {
    table::wanted(read, Some(query))
        .ok()
        .and_then(|given| table::named(read, given).ok())
}

/// Both household reads answer as the household's defaults where asked to, and as
/// the member named, or everybody, where asked not to.
#[test]
fn both_household_reads_answer_as_the_defaults_where_asked() {
    use lemonfiber_core::app::Whom;
    assert_eq!(
        reached(table::HELD, "defaults=true"),
        Some(Command::Held(lemonfiber_core::app::Shelf {
            member: Whom::Defaults,
            most: table::A_SHELF,
        }))
    );
    assert_eq!(
        reached(table::REQUESTS, "defaults=true"),
        Some(Command::Household {
            member: Some(Whom::Defaults)
        })
    );
    assert_eq!(
        reached(table::HELD, "member=ada&defaults=false"),
        Some(Command::Held(lemonfiber_core::app::Shelf {
            member: Whom::Named("ada".to_owned()),
            most: table::A_SHELF,
        }))
    );
    assert_eq!(
        reached(table::REQUESTS, "defaults=false"),
        Some(Command::Household { member: None })
    );
}

/// A release's score is asked with the release and its media type, or neither: one
/// without the other, an empty release, or a media type neither tv nor movies is refused.
#[tokio::test]
async fn a_release_question_without_both_halves_is_refused() {
    for path in [
        "/api/quality?release=Show.S01E01",
        "/api/quality?media_type=tv",
        "/api/quality?release=&media_type=tv",
        "/api/quality?release=Album&media_type=music",
    ] {
        assert_eq!(
            asked(world(running(), stack()), path).await,
            refused(
                Refusal::NoReleaseToExplain,
                "A release's score is asked with the release and its media type, tv or movies."
            ),
            "{path}"
        );
    }
}

/// A member and the defaults together are two answers asked for at once, refused
/// rather than either dropped — and on the shelf as on the household.
#[tokio::test]
async fn a_member_and_the_defaults_together_are_refused() {
    for path in [
        "/api/held?member=ada&defaults=true",
        "/api/requests?member=ada&defaults=true",
    ] {
        assert_eq!(
            asked(world(running(), stack()), path).await,
            refused(
                Refusal::MemberAndDefaults,
                "Name a member or ask for the household's defaults, not both."
            ),
            "{path}"
        );
    }
}

/// Whether to answer as the defaults is a yes or a no, and a word that is neither is
/// corrected rather than read as one of them.
#[tokio::test]
async fn the_defaults_asked_for_with_neither_yes_nor_no_are_refused() {
    assert_eq!(
        asked(world(running(), stack()), "/api/requests?defaults=yes").await,
        refused(
            Refusal::NotAChoice,
            "A parameter that takes a yes or a no must be true or false."
        )
    );
}

#[tokio::test]
async fn a_read_asked_with_a_method_it_does_not_answer_is_refused_by_its_code() {
    // A path this surface answers, asked the wrong way, used to come back empty; it is
    // a refusal like any other and carries the code a client branches on.
    let carried = written().unwrap_or_default();
    assert_eq!(
        sent(
            world(running(), stack()),
            "POST",
            "/api/status",
            &[("host", "127.0.0.1:8471"), (TOKEN_HEADER, &carried)],
        )
        .await,
        refused(Refusal::WrongMethod, Refusal::WrongMethod.said())
    );
}

/// What is playing takes one member to narrow to, or none for the whole house, and
/// refuses an empty name rather than reading it as having named nobody.
#[test]
fn what_is_playing_takes_a_member_or_nobody() {
    assert_eq!(
        reached(table::PLAYING, ""),
        Some(Command::Playing { member: None })
    );
    assert_eq!(
        reached(table::PLAYING, "member=ada"),
        Some(Command::Playing {
            member: Some("ada".to_owned())
        })
    );
    assert_eq!(reached(table::PLAYING, "member="), None);
    assert_eq!(reached(table::PLAYING, "member=ada&member=bo"), None);
    assert_eq!(reached(table::PLAYING, "most=5"), None);
}
