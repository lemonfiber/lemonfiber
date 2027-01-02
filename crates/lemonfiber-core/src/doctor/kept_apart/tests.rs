use lemonfiber_fixtures::support::Reporting;
use lemonfiber_fixtures::volumed::Volumed;
use lemonfiber_ports::docker::{Health, Lifecycle};
use std::sync::Arc;

use super::{CHECK, KeptApartCheck};
use crate::app::Ctx;
use crate::doctor::{Category, Check, Finding, Verdict};

/// A project whose service declares nothing at the path its container has a volume at.
const PROJECT: &str = "services:\n  books:\n    image: books:1\n";

/// The operator's overlay, which mounts a directory of theirs there.
const OVERLAY: &str = "services:\n  books:\n    volumes:\n      - /srv/books:/library\n";

/// A machine whose service kept a book in a volume nobody named, and what holds that volume.
fn machine(name: &str) -> (Ctx, Arc<Volumed>) {
    let env = crate::test_support::env_without_password(name);
    let stack = env.with_file_name("data").join("stack");
    assert!(std::fs::create_dir_all(&stack).is_ok());
    assert!(std::fs::write(stack.join(crate::project::FILE), PROJECT).is_ok());
    let overlay = env.with_file_name("overlay.yml");
    assert!(std::fs::write(&overlay, OVERLAY).is_ok());
    let volumes = Volumed::holding(&[(Volumed::given(1).as_str(), &[("Author/a.epub", "a book")])]);
    volumes.had("id-books", &Volumed::given(1), "/library");
    let mut ctx = crate::test_support::a_context()
        .engine(Arc::new(Reporting::holding(
            &["books"],
            Lifecycle::Exited,
            Health::None,
        )))
        .engine_volumes(volumes.clone())
        .build();
    ctx.settings.env_file = Some(env.to_path_buf());
    ctx.settings.stack_dir = Some(stack);
    ctx.stack = crate::test_support::embedded();
    ctx.settings.overlays = vec![overlay];
    (crate::test_support::Holds::holding(ctx, env), volumes)
}

/// What a check of `ctx` finds.
async fn found(ctx: &Ctx) -> Vec<Finding> {
    let check = KeptApartCheck::new(ctx.clone());
    assert_eq!(check.category(), Category::Storage);
    check.run().await
}

#[tokio::test]
async fn a_volume_under_a_mount_of_the_operators_is_said_once_and_noted_until_it_is_gone() {
    let (ctx, volumes) = machine("kept-apart");
    assert!(found(&ctx).await.is_empty(), "nothing was told yet");

    let started = crate::app::project::renewed(&ctx, &[], &[], |gone| gone).await;
    assert!(started.is_ok(), "{started:?}");
    let over = ctx.carrying.taken();
    let named: Vec<(&str, &str)> = over
        .outside
        .iter()
        .map(|one| (one.volume.as_str(), one.to.as_str()))
        .collect();
    assert_eq!(named, [(Volumed::given(1).as_str(), "/srv/books")]);
    assert!(
        over.carried.is_empty() && over.uncarried.is_empty(),
        "{over:?}"
    );
    assert!(volumes.handed_over().is_empty() || !std::path::Path::new("/srv/books").exists());

    let again = crate::app::project::renewed(&ctx, &[], &[], |gone| gone).await;
    assert!(again.is_ok(), "{again:?}");
    assert!(ctx.carrying.taken().outside.is_empty(), "it is said once");

    let noted = found(&ctx).await;
    let note = match noted.as_slice() {
        [
            Finding {
                check,
                verdict: Verdict::Pass { note },
                ..
            },
        ] if check == CHECK => note.clone().unwrap_or_default(),
        other => format!("not one note: {other:?}"),
    };
    for part in [
        "that books used",
        "when lemonfiber looked on",
        "/srv/books",
        "To copy out",
    ] {
        assert!(note.contains(part), "{part}: {note}");
    }

    assert!(!note.contains("volume rm"), "{note}");

    volumes.lost(&Volumed::given(1));
    assert!(found(&ctx).await.is_empty(), "the volume is gone");
    let _ = crate::app::project::renewed(&ctx, &[], &[], |gone| gone).await;
    let record = std::fs::read_to_string(
        crate::app::targets::beside_env(&ctx, "nameless-volumes.json").unwrap_or_default(),
    );
    assert!(
        record.is_ok_and(|record| !record.contains("/srv/books")),
        "the record goes with it"
    );
}

/// Its container was taken away by hand, and nothing mounts what it had: the record still leads
/// to the files, and the doctor says so.
#[tokio::test]
async fn a_volume_on_record_whose_container_is_gone_is_named_with_how_to_get_its_files_out() {
    let (mut ctx, volumes) = machine("kept-apart-gone");
    ctx.settings.overlays = Vec::new();
    let _ = crate::app::project::carried_over(&ctx, (&["books".to_owned()], &[]), &|_| Vec::new())
        .await;
    assert!(found(&ctx).await.is_empty(), "its container still has it");

    volumes.replaced("id-books", "/library", &Volumed::given(2));

    let noted = format!("{:?}", found(&ctx).await);
    for part in [
        &*Volumed::given(1),
        "books kept at /library",
        "container is gone",
        "docker run",
    ] {
        assert!(noted.contains(part), "{part}: {noted}");
    }
    assert!(!noted.contains("volume rm"), "{noted}");
}
