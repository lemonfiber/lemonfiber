use std::cell::RefCell;

use lemonfiber_core::app::{offline, Command, Ctx, InstallOffered, InstallsAgreed};

use super::{agreed, answered, approving, asking_to_approve, is_yes, Agreed, ASK_TO_INSTALL};

/// Only an explicit yes installs; a no, a stray return and any other word start nothing.
#[test]
fn only_an_explicit_yes_installs() {
    for yes in ["y", "Y", "yes", " Yes \n"] {
        assert!(is_yes(yes), "{yes:?}");
    }
    for no in ["", "n", "no", "sure", "\n"] {
        assert!(!is_yes(no), "{no:?}");
    }
    assert!(ASK_TO_INSTALL.ends_with("[y/N]"), "{ASK_TO_INSTALL}");
}

/// The form these tests start, which holds parts this build installs.
fn library() -> Vec<String> {
    vec!["library".to_owned()]
}

/// A machine with lemonfiber's own files set up beneath `name` that has never run a part,
/// so a start of the library form offers to install each one.
fn never_ran(name: &str) -> Ctx {
    let dir_scratch = lemonfiber_fixtures::scratch::Scratch::named(name);
    let dir = dir_scratch.to_path_buf();
    let _ = std::fs::remove_dir_all(&dir);
    lemonfiber_testing::a_context()
        .holding(dir_scratch)
        .settings(lemonfiber_core::config::Settings {
            env_file: Some(dir.join("config").join(".env")),
            stack_dir: Some(dir.join("data").join("stack")),
            ..lemonfiber_core::config::Settings::default()
        })
        .build()
}

/// What `agreed` came to over the library form, answered with `says`, and every question
/// it put.
async fn asked(ctx: &Ctx, interactive: bool, says: &str) -> (Option<Agreed>, Vec<String>) {
    let put = RefCell::new(Vec::new());
    let ask = |question: &str| {
        put.borrow_mut().push(question.to_owned());
        says.to_owned()
    };
    let start = Command::Up {
        forms: library(),
        offer: None,
    };
    let agreed = agreed(ctx, &library(), &start, interactive, &ask)
        .await
        .ok();
    (agreed, put.into_inner())
}

/// Something on offer with nobody to ask is not agreed to, and nothing is asked.
#[tokio::test]
async fn an_install_on_offer_with_nobody_to_ask_is_not_agreed() {
    let ctx = never_ran("installing-unasked");

    let (agreed, put) = asked(&ctx, false, "y").await;

    assert_eq!(agreed, Some(Agreed::No));
    assert!(put.is_empty(), "{put:?}");
}

/// An install on offer is put to the operator, and a yes answers the offer standing now
/// while a no answers none.
#[tokio::test]
async fn an_install_on_offer_is_asked_and_a_yes_answers_its_offer() {
    let ctx = never_ran("installing-asked");
    let standing = offline(&ctx, &library())
        .await
        .ok()
        .flatten()
        .and_then(|offline| {
            let approved = offline
                .installs
                .iter()
                .flat_map(|one| one.approvals.clone())
                .collect();
            offline
                .offer
                .map(|offer| InstallsAgreed { offer, approved })
        });
    assert!(standing.is_some());

    let (yes, put) = asked(&ctx, true, "y").await;
    let (no, _) = asked(&ctx, true, "n").await;

    assert_eq!(yes, standing.clone().map(Agreed::Yes));
    let approving_each = standing
        .iter()
        .flat_map(|agreed| &agreed.approved)
        .map(|approval| asking_to_approve(approval));
    assert_eq!(
        put,
        std::iter::once(ASK_TO_INSTALL.to_owned())
            .chain(approving_each)
            .collect::<Vec<_>>()
    );
    assert_eq!(no, Some(Agreed::No));
    assert_eq!(
        answered(&ctx, &library(), true, &|_| "yes".to_owned()).await,
        standing
    );
    assert_eq!(
        answered(&ctx, &library(), true, &|_| String::new()).await,
        None
    );
}

/// Forms that do not resolve answer no offer, so the start refuses them in its own
/// pre-flight.
#[tokio::test]
async fn forms_that_do_not_resolve_answer_no_offer() {
    let ctx = never_ran("installing-unresolved");

    let offer = answered(&ctx, &["no-such-form".to_owned()], true, &|_| {
        "y".to_owned()
    })
    .await;

    assert_eq!(offer, None);
}

/// An install that could not be read is not put to the operator: no yes can take it.
#[tokio::test]
async fn an_install_that_could_not_be_read_is_not_asked() {
    let ctx = never_ran("installing-unread");
    let data = ctx
        .settings
        .stack_dir
        .as_ref()
        .and_then(|stack| stack.parent())
        .map(std::path::Path::to_path_buf);
    let _ = data.map(|data| {
        let _ = std::fs::create_dir_all(&data);
        std::fs::write(data.join("checkouts"), "in the way")
    });

    let (agreed, put) = asked(&ctx, true, "y").await;

    assert_eq!(agreed, Some(Agreed::No));
    assert!(put.is_empty(), "{put:?}");
}

/// An install whose reading could not be made says why, and the offer names the command
/// that answers it.
#[test]
fn an_install_that_could_not_be_read_says_why() {
    let said = crate::render::moving::installing(
        &[InstallOffered {
            taking: Vec::new(),
            reaching: Vec::new(),
            approvals: Vec::new(),
            plugin: "jellyfin".to_owned(),
            offer: None,
            why: Some("its tree could not be written".to_owned()),
        }],
        Some(("up", "the-offer")),
    )
    .text();

    assert!(
        said.contains("runs jellyfin as a plugin, and its install could not be read: its tree could not be written"),
        "{said}"
    );
    assert!(
        said.contains(
            "Run the same `lemonfiber up` with `--offer the-offer` to install and start."
        ),
        "{said}"
    );
}

/// Each approval an install on offer lists is put to the operator apart from the offer,
/// and a no to any of them approves none.
#[test]
fn each_approval_on_offer_is_asked_and_a_no_to_one_approves_none() {
    let installs = [InstallOffered {
        plugin: "jellyfin".to_owned(),
        offer: Some("its-install".to_owned()),
        why: None,
        taking: Vec::new(),
        reaching: Vec::new(),
        approvals: vec!["render@jellyfin".to_owned()],
    }];
    let put = RefCell::new(Vec::new());
    let yes = |asked: &str| {
        put.borrow_mut().push(asked.to_owned());
        "y".to_owned()
    };

    assert_eq!(
        approving(installs.iter().flat_map(|one| &one.approvals), &yes),
        Some(vec!["render@jellyfin".to_owned()])
    );
    assert_eq!(
        put.into_inner(),
        ["Approve render@jellyfin, apart from the offer? [y/N]"]
    );
    assert_eq!(approving(&installs[0].approvals, &|_| "n".to_owned()), None);
}
