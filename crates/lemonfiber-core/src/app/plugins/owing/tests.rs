use std::collections::BTreeSet;
use std::sync::Arc;

use lemonfiber_fixtures::support::{spoke, Recording};

use super::super::tests::{answering, ctx, proving, record_of, stack_of};
use super::{asked, came_to, due, untold};
use crate::app::Ctx;
use crate::plugin::{Installed, Proving, RequestProof, RunProof, Verdict};
use crate::test_support::{a_placed, an_installed};

/// A plugin with an adapter speaking a contract and its upstream, owing `owed`.
fn owing(owed: &[&str]) -> Installed {
    let mut adapter = a_placed("tunnel-adapter", &["network.egress-guard"], Some(8080));
    adapter.speaks = vec!["network.egress-guard@1".to_owned()];
    let mut one = an_installed("tunnelled", vec![a_placed("tunnel", &[], None), adapter]);
    one.owed = owed.iter().map(|id| (*id).to_owned()).collect();
    one
}

/// The ids of what `one` owes the services `started`.
fn ids(one: &Installed, started: &[&str]) -> Vec<String> {
    let started: Vec<String> = started.iter().map(|one| (*one).to_owned()).collect();
    due(one, &started)
        .into_iter()
        .map(|proof| proof.proof)
        .collect()
}

#[test]
fn a_proof_is_due_only_where_it_is_owed_and_its_service_was_started() {
    let one = owing(&["tunnel-adapter-speaks"]);
    assert_eq!(
        ids(&one, &["tunnel-adapter"]),
        vec!["tunnel-adapter-speaks"]
    );
    assert!(ids(&one, &["tunnel"]).is_empty());
    assert!(ids(&owing(&[]), &["tunnel-adapter"]).is_empty());
}

/// [`owing`], keeping a proof `kept` that runs the tunnel's own program and one `asked`
/// that asks the tunnel at `/health`.
fn keeping(kept: &str, asked: &str) -> Option<Installed> {
    let mut one = owing(&[]);
    one.run_proofs = vec![RunProof {
        proof: kept.to_owned(),
        title: "it runs".to_owned(),
        why: "a tunnel that does not run carries nothing".to_owned(),
        service: "tunnel".to_owned(),
        run: serde_json::from_str(r#"{ "args": ["--version"] }"#).ok()?,
        expect: lemonfiber_plugin::Expect::default(),
    }];
    one.request_proofs = vec![RequestProof {
        proof: asked.to_owned(),
        title: "it answers".to_owned(),
        why: "a tunnel that does not answer carries nothing".to_owned(),
        service: "tunnel".to_owned(),
        request: serde_json::from_str(r#"{ "method": "GET", "path": "/health" }"#).ok()?,
        expect: lemonfiber_plugin::Expect {
            status: Some(200),
            ..lemonfiber_plugin::Expect::default()
        },
    }];
    Some(one)
}

/// A proof `proof` asked of `of`, not yet asked.
fn named(proof: &str, of: &str) -> Proving {
    Proving {
        proof: proof.to_owned(),
        establishes: String::new(),
        of: Some(of.to_owned()),
        asks: String::new(),
        why: String::new(),
        came_to: None,
    }
}

/// A context over a runner whose every call answers and a transport answering 200, with
/// no time to wait for anything.
fn quick(name: &str) -> Ctx {
    proving(
        name,
        Arc::new(Recording::answering(Ok(spoke("")))),
        answering(200),
    )
}

#[tokio::test]
async fn an_owed_proof_is_asked_the_way_its_kind_is_asked() {
    let ctx = quick("owing-kinds");
    let nothing = BTreeSet::new();
    let stack = stack_of(&ctx);
    let deadline = ctx.seams.clock.now();
    let one = keeping("runs", "answers");
    assert!(one.is_some());
    let Some(one) = one else {
        return;
    };
    let (Some(tunnel), Some(adapter)) = (one.services.first(), one.services.get(1)) else {
        return;
    };

    let speaks = crate::plugin::speaking("tunnel-adapter");
    assert_eq!(
        came_to(&ctx, &stack, (&one, &nothing), &speaks, deadline).await,
        super::proving::spoken(&ctx, &stack, &one, adapter, deadline).await
    );
    let ran = one.run_proofs.first();
    assert!(ran.is_some());
    if let Some(run) = ran {
        assert_eq!(
            came_to(
                &ctx,
                &stack,
                (&one, &nothing),
                &named("runs", "tunnel"),
                deadline
            )
            .await,
            super::reproving::rerun(&ctx, &one, run).await
        );
    }
    let request = one.request_proofs.first();
    assert!(request.is_some());
    if let Some(request) = request {
        assert_eq!(
            came_to(
                &ctx,
                &stack,
                (&one, &nothing),
                &named("answers", "tunnel"),
                deadline
            )
            .await,
            super::proving::asked_inside(
                &ctx,
                tunnel,
                (&request.request, &request.expect),
                deadline
            )
            .await
        );
    }
}

#[tokio::test]
async fn an_owed_proof_its_record_does_not_hold_is_unproven_with_why() {
    let ctx = quick("owing-unheld");
    let nothing = BTreeSet::new();
    let stack = stack_of(&ctx);
    let deadline = ctx.seams.clock.now();
    let one = owing(&[]);

    assert_eq!(
        came_to(
            &ctx,
            &stack,
            (&one, &nothing),
            &named("answers", "gone"),
            deadline
        )
        .await,
        Verdict::Unproven {
            why: "its service is not in the record of what is installed".to_owned()
        }
    );
    assert_eq!(
        came_to(
            &ctx,
            &stack,
            (&one, &nothing),
            &named("answers", "tunnel"),
            deadline
        )
        .await,
        Verdict::Unproven {
            why: "it is not among the proofs the record of what is installed keeps".to_owned()
        }
    );
}

#[tokio::test]
async fn owed_proofs_over_a_record_that_cannot_be_read_are_said_unasked_with_why() {
    let ctx = ctx("owing-unread");
    let record = record_of(&ctx);
    assert!(record
        .parent()
        .is_some_and(|at| std::fs::create_dir_all(at).is_ok()));
    assert!(std::fs::write(&record, "not a record").is_ok());

    let owing = asked(&ctx, &["tunnel".to_owned()]).await;

    assert!(
        owing.unasked.as_deref().is_some_and(
            |why| why.starts_with("the record of what is installed could not be read: ")
        ),
        "{owing:?}"
    );
    assert!(owing.proved.is_empty());
}

#[tokio::test]
async fn owed_proofs_on_a_machine_with_no_stack_directory_are_said_unasked_with_why() {
    let mut ctx = ctx("owing-stackless");
    ctx.stack = crate::test_support::unguarded_embedded();
    ctx.settings.stack_dir = None;

    let owing = asked(&ctx, &["tunnel".to_owned()]).await;

    assert_eq!(
        owing.unasked.as_deref(),
        Some("this machine has no stack directory to ask them in")
    );
    assert!(owing.proved.is_empty());
}

#[test]
fn proofs_that_held_where_the_project_cannot_be_written_are_said_unsettled_with_why() {
    let mut ctx = ctx("owing-unwritten");
    ctx.stack = crate::test_support::unguarded_embedded();
    let blocked = record_of(&ctx).with_file_name("stack-is-a-file");
    assert!(blocked
        .parent()
        .is_some_and(|at| std::fs::create_dir_all(at).is_ok()));
    assert!(std::fs::write(&blocked, "not a directory").is_ok());
    ctx.settings.stack_dir = Some(blocked);

    let paid = super::paid(&ctx, &crate::plugin::Register::empty());

    assert!(
        paid.as_ref().is_err_and(
            |why| why.starts_with("the proofs held, and the project could not be written: ")
        ),
        "{paid:?}"
    );
}

#[tokio::test]
async fn a_guard_is_secured_before_a_proof_owed_beside_it_unless_it_is_declared_unmanaged() {
    use crate::test_support::egress::{self, GUARD};
    for (name, unmanaged, secured) in [
        ("owing-guard", Vec::new(), 1),
        (
            "owing-guard-unmanaged",
            vec![(GUARD.to_owned(), "mine to run".to_owned())],
            0,
        ),
    ] {
        let mut beside = a_placed("beside-the-guard", &[], None);
        beside.speaks = vec!["status.watch@1".to_owned()];
        let proof = crate::plugin::speaking(&beside.service);
        let started = [beside.service.clone()];
        let mut guard = egress::guard();
        guard.services.push(beside);
        guard.owed = vec![proof.proof];
        let http = egress::answering(lemonfiber_fixtures::http::Answer::reply(204, ""));
        let mut ctx = egress::recorded(name, guard, GUARD, http.clone(), egress::ran(), true)
            .with_patience(std::time::Duration::ZERO);
        ctx.settings.unmanaged = unmanaged;

        let owing = asked(&ctx, &started).await;

        assert_eq!(owing.proved.len(), 1, "{name}: {owing:?}");
        assert_eq!(egress::asked(&http), secured, "{name}");
    }
}

/// That a part is closed is said where it could not be written down, and nothing where it was.
#[test]
fn a_closing_that_could_not_be_written_down_names_its_part() {
    let parts = ["audiobookshelf".to_owned()];
    let said = untold(&parts, Err(crate::config::store::Failure::Nowhere));
    assert!(said.is_some_and(|said| said.starts_with("that audiobookshelf is closed could not")));
    assert_eq!(untold(&parts, Ok(())), None);
}
