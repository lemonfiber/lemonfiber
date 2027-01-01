//! The record of a service that left the stack.

use super::*;

/// One removal recorded against the shipped stack, which declares the service it
/// names as a replacement.
///
/// Named for nothing that ever existed, on purpose. The stack is a submodule that
/// moves, and it is about to start recording removals of its own — an id borrowed
/// from a real one would collide with the stack's own entry the day its pin moves,
/// and these tests would report a duplicate that is nobody's mistake.
const DROPPED: &str = r#"
[[removed]]
id = "an-old-thing"
removed_in = "0.1.0"
reason = "Discontinued upstream in 2025; the project is archived and releases nothing."
replaced_by = "bindery"
"#;

/// The shipped stack with one removal appended to it.
fn with_removal(record: &str) -> String {
    format!("{SHIPPED}{record}")
}

/// A record that says what went, why, and what took its place is a record with
/// nothing wrong with it — which is the half every other assertion here rests on.
#[test]
fn a_removal_recorded_properly_is_no_fault_at_all() {
    assert_eq!(check(&with_removal(DROPPED)), Vec::new());
}

#[test]
fn a_removal_that_is_still_a_declared_service_is_caught() {
    let text = with_removal(&DROPPED.replace(r#"id = "an-old-thing""#, r#"id = "bindery""#));
    assert!(
        messages(&text)
            .iter()
            .any(|m| m.contains("is recorded as removed and is still declared as a service")),
        "a stack that goes on starting what it says it dropped must be named"
    );
}

/// Emptiness rather than presence: an empty reason passes a parse and records
/// nothing, which is the shape a table filled in to satisfy a rule takes.
#[test]
fn a_removal_with_an_empty_reason_is_caught() {
    let text = with_removal(&DROPPED.replacen("reason = ", "reason = \"\" # ", 1));
    assert!(
        messages(&text)
            .iter()
            .any(|m| m.contains("records no reason for going"))
    );
}

#[test]
fn a_replacement_this_stack_knows_nothing_about_is_caught() {
    let text =
        with_removal(&DROPPED.replace(r#"replaced_by = "bindery""#, r#"replaced_by = "ghost""#));
    assert!(
        messages(&text)
            .iter()
            .any(|m| m
                .contains("says ghost replaced it, and this stack neither declares nor records")),
        "a replacement pointing at nothing reads as an answer and is not one"
    );
}

/// Replacements chain. A stack that dropped the thing that replaced the thing it
/// dropped has recorded two true facts, and refusing the second would make the
/// record less honest the longer the stack lives.
#[test]
fn a_removal_replaced_by_another_removal_is_accepted() {
    let chained = format!(
        "{}{}",
        DROPPED.replace(
            r#"replaced_by = "bindery""#,
            r#"replaced_by = "an-older-thing""#
        ),
        r#"
[[removed]]
id = "an-older-thing"
removed_in = "0.1.0"
reason = "Unmaintained upstream; Audiobookshelf covers what it did."
replaced_by = "audiobookshelf"
"#
    );
    assert_eq!(check(&with_removal(&chained)), Vec::new());
}

/// Empty is not the same as absent, and the difference is the whole of what a
/// replacement field records. A removal that names nothing has said the service
/// went and nothing took over, which is a fact. One naming an empty string has
/// filled the box in to get past the rule, and an operator reading the record
/// afterwards is told there was a successor whose name nobody wrote down.
#[test]
fn a_replacement_named_as_an_empty_string_is_caught() {
    let text =
        with_removal(&DROPPED.replace(r#"replaced_by = "bindery""#, r#"replaced_by = "  ""#));
    assert!(
        messages(&text)
            .iter()
            .any(|m| m.contains("names an empty replacement rather than none at all")),
        "a blank successor reads as a successor and is not one"
    );
}

#[test]
fn a_removal_recorded_as_replacing_itself_is_caught() {
    let text = with_removal(&DROPPED.replace(
        r#"replaced_by = "bindery""#,
        r#"replaced_by = "an-old-thing""#,
    ));
    assert!(
        messages(&text)
            .iter()
            .any(|m| m.contains("is recorded as having replaced itself"))
    );
}

/// The version it went in is checked for holding something, the way the reason is:
/// a record that cannot be placed in the stack's own history answers *when* with
/// nothing at all.
#[test]
fn a_removal_with_no_stack_version_behind_it_is_caught() {
    let text = with_removal(&DROPPED.replacen("removed_in = ", "removed_in = \"\" # ", 1));
    assert!(
        messages(&text)
            .iter()
            .any(|m| m.contains("records no stack version it went in"))
    );
}

#[test]
fn a_duplicate_removal_id_is_caught() {
    let text = with_removal(&format!("{DROPPED}{DROPPED}"));
    assert!(
        messages(&text)
            .iter()
            .any(|m| m.contains("another removal already has this id"))
    );
}

/// The removals are walked in the same pass the services are, so a fork that got
/// both wrong hears about both — which is the whole reason this file reports
/// rather than returns at the first thing it finds.
#[test]
fn a_fault_in_a_removal_arrives_beside_a_fault_in_a_service() {
    let text = edited(r#"license = "GPL-3.0-only""#, r#"license = "Nonesuch-1.0""#);
    let both = messages(&format!(
        "{text}{}",
        DROPPED.replacen("reason = ", "reason = \"\" # ", 1)
    ));
    assert!(
        both.iter()
            .any(|m| m.contains("not a recognised OSI identifier")),
        "{both:?}"
    );
    assert!(
        both.iter()
            .any(|m| m.contains("records no reason for going")),
        "{both:?}"
    );
}

/// Every violation says where it is, and a removal's location names the removal
/// rather than the service it shares an id with — there is no such service, which
/// is the point.
#[test]
fn a_removal_s_fault_is_placed_by_the_removal_it_is_about() {
    let text = with_removal(&DROPPED.replacen("reason = ", "reason = \"\" # ", 1));
    assert!(
        check(&text)
            .iter()
            .any(|violation| violation.location == "removed an-old-thing")
    );
}
