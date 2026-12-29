use lemonfiber_core::plugin::{Mark, MarkedProof, Stands, Verdict};

fn proof(came_to: Verdict) -> MarkedProof {
    MarkedProof {
        proof: "tunnel-speaks".to_owned(),
        establishes: "tunnel answers the contracts it speaks".to_owned(),
        of: "tunnel".to_owned(),
        came_to,
    }
}

#[test]
fn each_mark_names_its_service_where_it_was_left_and_every_proof_with_what_it_came_to() {
    let marks = [
        Mark {
            service: "tunnel".to_owned(),
            stands: Stands::Running {
                because: Some("the container engine would not stop it: busy".to_owned()),
            },
            proofs: Some(vec![proof(Verdict::Failed {
                faults: vec!["answered 401".to_owned()],
            })]),
        },
        Mark {
            service: "torrents".to_owned(),
            stands: Stands::Stopped,
            proofs: Some(vec![proof(Verdict::Unproven {
                why: "it did not answer".to_owned(),
            })]),
        },
    ];
    assert_eq!(
        super::marked(&marks).text(),
        "\nMarked because a proof owed them did not hold:\n\
         \x20 tunnel is still running: it could not be stopped again: the container engine \
         would not stop it: busy\n\
         \x20   stop it with lemonfiber down --service tunnel\n\
         \x20   proof tunnel-speaks (tunnel answers the contracts it speaks) — did not hold: \
         answered 401\n\
         \x20 torrents was stopped again\n\
         \x20   proof tunnel-speaks (tunnel answers the contracts it speaks) — established \
         nothing: it did not answer\n\
         A mark clears once its proofs are asked again and hold: give what a service waits \
         for with lemonfiber settings secret, or change what it reads with lemonfiber settings \
         set."
    );
}

#[test]
fn nothing_marked_says_nothing() {
    assert!(super::marked(&[]).text().is_empty());
}

#[test]
fn a_mark_read_without_its_detail_says_how_the_service_stands_and_nothing_more() {
    let marks = lemonfiber_core::plugin::undetailed(vec![Mark {
        service: "tunnel".to_owned(),
        stands: Stands::Running {
            because: Some("busy".to_owned()),
        },
        proofs: Some(vec![proof(Verdict::Failed {
            faults: vec!["answered 401".to_owned()],
        })]),
    }]);
    assert_eq!(
        super::marked(&marks).text(),
        "\nMarked because a proof owed them did not hold:\n\
         \x20 tunnel is still running: it could not be stopped again\n\
         \x20   stop it with lemonfiber down --service tunnel\n\
         A mark clears once its proofs are asked again and hold: give what a service waits \
         for with lemonfiber settings secret, or change what it reads with lemonfiber settings \
         set."
    );
}

/// A service's id comes from a manifest, so it is one word of the command that stops it.
#[test]
fn a_services_id_is_one_word_of_the_command_that_stops_it() {
    let said = super::marked(&[Mark {
        service: "it's $(id)".to_owned(),
        stands: Stands::Running { because: None },
        proofs: None,
    }])
    .text();
    let typed =
        lemonfiber_platform::shell::here(&["lemonfiber", "down", "--service", "it's $(id)"]);
    assert!(said.contains(&format!("stop it with {typed}")), "{said}");
}
