//! Replacing the password of the administrator a part was claimed for.

use super::*;
use crate::app::putting_back::{undo, Agreed};
use crate::credential::{Rotation, Settled};
use crate::journal::Kind;

/// The administrator's password, as the credential a message names it by.
const PASSWORD: &str = "komga:admin-password";

/// The claiming manifest, its adapter handed the minted password of its administrator.
fn administered() -> String {
    claiming().replace(
        r#"fronts      = "komga""#,
        "fronts      = \"komga\"\nupstream    = { password = { secret = \"admin-password\" } }",
    ) + "\n[[secret]]\nid     = \"admin-password\"\nof     = \"komga\"\nminted = true\nwhy    = \
         \"The password of the administrator Komga is claimed for\"\n"
}

/// A context the plugin of `manifest` is installed into, its part claimed, with `starting`
/// among the files it ships for its upstream where it is given.
async fn installed(name: &str, manifest: &str, starting: Option<&str>) -> Ctx {
    let ctx = claimed_over(name, &answering_claims(&["", "ours"], "ours", 200));
    let at = source(name, manifest);
    if let Some(starting) = starting {
        let _ = std::fs::create_dir_all(at.join("config/komga"));
        let _ = std::fs::write(at.join("config/komga/application.yml"), starting);
    }
    let outcome = installing(&ctx, &at).await;
    assert!(outcome.is_ok(), "{outcome:?}");
    assert_eq!(counted(reading(&ctx).await), Some(1));
    ctx
}

/// Whether `one` is `other`, so that an assertion of it prints neither.
fn same<T: PartialEq>(one: &T, other: &T) -> bool {
    one == other
}

/// `ctx` with Komga and its adapter running, the adapter answering `owner` in turn to who
/// holds the part.
fn answering(ctx: &mut Ctx, owner: &[&str]) {
    ctx.seams.clock = lemonfiber_fixtures::ports::Stopped::into_today(60);
    ctx.seams.http = answering_claims(owner, "ours", 200) as Arc<dyn Http>;
    ctx.seams.engine = Arc::new(
        Reporting::holding(
            &["komga", "komga-adapter"],
            Lifecycle::Running,
            Health::Healthy,
        )
        .publishing(&[("komga-adapter", "127.0.0.1", 8080)]),
    );
}

/// The password the store holds.
fn held(ctx: &Ctx) -> Option<String> {
    crate::settings::secrets_at(ctx)
        .and_then(|at| crate::settings::Secrets::at(&at).ok())
        .and_then(|held| held.value(PASSWORD).map(str::to_owned))
}

/// What the adapter signs in with.
fn upstream(ctx: &Ctx) -> String {
    read(&stack_of(ctx).join("config/komga-adapter/upstream.json"))
}

/// What replacing the password comes to.
async fn rotating(ctx: &Ctx) -> Option<Rotation> {
    crate::app::credentials::credentials(
        ctx,
        crate::app::command::Asking::Rotate {
            credential: PASSWORD.to_owned(),
            agreement: None,
        },
    )
    .await
    .ok()
    .and_then(|inventory| inventory.rotated)
}

/// Whether `rotation` was stopped saying that only Komga's own data holds the password, and
/// how a new one is come by.
fn stopped(rotation: Option<&Rotation>) -> bool {
    rotation.is_some_and(|one| {
        matches!(&one.settled, Settled::Elsewhere { detail }
            if detail.contains("komga keeps this one in its own data")
                && detail.contains("Nothing was replaced")
                && detail.contains("lemonfiber plugin remove komga"))
    })
}

#[tokio::test]
async fn a_password_only_the_service_holds_is_not_replaced_and_the_adapter_keeps_its_own() {
    let ctx = installed("claimed-unreplaced", &administered(), None).await;
    let (before, handed) = (held(&ctx), upstream(&ctx));
    let changes = journalled(&ctx).len();
    assert!(before.as_ref().is_some_and(|one| handed.contains(one)));

    let rotated = rotating(&ctx).await;

    assert!(stopped(rotated.as_ref()), "{rotated:?}");
    assert!(same(&held(&ctx), &before));
    assert!(same(&upstream(&ctx), &handed));
    assert_eq!(journalled(&ctx).len(), changes);
}

#[tokio::test]
async fn a_rehearsal_says_a_password_only_the_service_holds_is_not_replaced() {
    let mut ctx = installed("claimed-unreplaced-rehearsed", &administered(), None).await;
    ctx.dry_run = true;

    let rehearsed = rotating(&ctx).await;

    assert!(stopped(rehearsed.as_ref()), "{rehearsed:?}");
}

#[tokio::test]
async fn a_password_only_the_adapter_reads_is_not_set_on_the_service_and_not_replaced() {
    let manifest = administered().replacen(
        r#"fronts      = "komga""#,
        "fronts      = \"komga\"\nenv         = { KOMGA_PASSWORD = { secret = \"admin-password\" } }",
        1,
    );
    let ctx = installed("claimed-unreplaced-beside", &manifest, None).await;
    let (before, handed) = (held(&ctx), upstream(&ctx));

    let rotated = rotating(&ctx).await;

    assert!(stopped(rotated.as_ref()), "{rotated:?}");
    assert!(same(&held(&ctx), &before));
    assert!(same(&upstream(&ctx), &handed));
}

#[tokio::test]
async fn a_password_whose_starting_files_cannot_be_read_is_refused_saying_so() {
    let mut ctx = installed("claimed-unreplaced-unread", &administered(), None).await;
    let before = held(&ctx);
    let kept = crate::app::plugins::kept::root(&ctx, "komga").unwrap_or_default();
    assert!(std::fs::remove_dir_all(kept).is_ok());

    let rotated = rotating(&ctx).await;

    assert!(
        rotated.as_ref().is_some_and(|one| matches!(
            &one.settled,
            Settled::Refused { detail } if detail.why().contains("could not be read")
                && detail.why().contains("lemonfiber plugin update komga")
                && !detail.why().contains("in its own data")
        )),
        "{rotated:?}"
    );
    assert!(same(&held(&ctx), &before));

    let again = source("claimed-unreplaced-unread-again", &administered());
    ctx.seams.http = answering_claims(&["ours", "", "ours"], "ours", 200) as Arc<dyn Http>;
    let updated = update(updating(&ctx, &again).await);
    assert!(
        updated.as_ref().is_some_and(|one| one.install.recorded),
        "{updated:?}"
    );
    assert!(
        stopped(rotating(&ctx).await.as_ref()),
        "they are kept again"
    );
}

#[tokio::test(start_paused = true)]
async fn a_password_a_starting_file_sets_on_the_claimed_service_is_replaced() {
    let starting = "komga:\n  password: {{secret:admin-password}}\n";
    let mut ctx = installed("claimed-replaced-file", &administered(), Some(starting)).await;
    answering(&mut ctx, &["ours"]);
    let before = held(&ctx);

    let rotated = rotating(&ctx).await;

    let after = held(&ctx).unwrap_or_default();
    assert!(
        rotated
            .as_ref()
            .is_some_and(|one| matches!(one.settled, Settled::Replaced { .. })),
        "{rotated:?}"
    );
    assert!(!same(&Some(&after), &before.as_ref()));
    assert!(upstream(&ctx).contains(&after));
}

#[tokio::test(start_paused = true)]
async fn a_password_the_claimed_service_reads_from_its_environment_is_replaced() {
    let manifest = administered().replacen(
        "config_path = \"/app/data\"\n",
        "config_path = \"/app/data\"\n\n[service.env]\nKOMGA_PASSWORD = { secret = \"admin-password\" }\n",
        1,
    );
    let mut ctx = installed("claimed-replaced-environment", &manifest, None).await;
    answering(&mut ctx, &["ours"]);
    let before = held(&ctx);

    let rotated = rotating(&ctx).await;

    assert!(
        rotated
            .as_ref()
            .is_some_and(|one| matches!(one.settled, Settled::Replaced { .. })),
        "{rotated:?}"
    );
    assert!(!same(&held(&ctx), &before));
}

/// Another password held in place of the one Komga was claimed with, journalled as a run of
/// its own and handed to the adapter, with nothing set on Komga: what replacing it came to
/// before it was refused. The moment of that run.
fn replaced_before(ctx: &Ctx, value: &str) -> crate::instant::Instant {
    let at = ctx.stamp();
    let store = crate::settings::secrets_at(ctx).unwrap_or_default();
    let journal = crate::app::targets::layout(ctx).map(|paths| paths.journal());
    let kept = crate::settings::kept(
        &store,
        &[crate::settings::Keeping {
            name: PASSWORD,
            value,
            from: crate::settings::Source::Minted,
            at: ctx.seconds(),
        }],
        ctx.seams.random.as_ref(),
        &|replaced| {
            let changes: Vec<Change> = replaced
                .iter()
                .map(|one| Change {
                    at,
                    operation: crate::plugin::owner("komga"),
                    target: one.name.clone(),
                    kind: Kind::Secret {
                        name: one.name.clone(),
                        from: crate::settings::Source::Minted.as_str().to_owned(),
                        previous: one.previous.clone(),
                        current: one.current.clone(),
                        filed: None,
                    },
                })
                .collect();
            crate::app::recover::journalled(&journal.clone().unwrap_or_default(), &changes)
        },
    );
    assert!(kept.is_ok());
    let at_adapter = stack_of(ctx).join("config/komga-adapter/upstream.json");
    let written = std::fs::write(&at_adapter, format!(r#"{{"password":"{value}"}}"#));
    assert!(written.is_ok());
    at
}

#[tokio::test]
async fn a_password_an_earlier_release_replaced_comes_back_by_undoing_that_run() {
    let mut ctx = installed("claimed-replaced-before", &administered(), None).await;
    let (before, handed) = (held(&ctx), upstream(&ctx));
    ctx.seams.clock = lemonfiber_fixtures::ports::Stopped::into_today(60);
    let run = replaced_before(&ctx, &lemonfiber_fixtures::passwords::a_password());
    assert!(!same(&held(&ctx), &before));
    assert!(!same(&upstream(&ctx), &handed));

    let undone = undo(&ctx, Some(run), &Agreed::Unasked).await;

    assert!(undone.is_ok(), "{undone:?}");
    assert!(same(&held(&ctx), &before));
    assert!(same(&upstream(&ctx), &handed));
}

mod taken;
