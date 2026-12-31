use lemonfiber_bundled::PINNED;

use super::{answer, quoted, shortfalls, unheld, uninstalled, InstallOffered, Offline};
use crate::doctor::{Category, Finding, Verdict};
use crate::error::{Problem, Remedy};
use crate::plugin::{Changed, Proving, Verdict as ProofVerdict, Verification};

fn proof(id: &str, came_to: Option<ProofVerdict>) -> Proving {
    Proving {
        proof: id.to_owned(),
        establishes: String::new(),
        of: None,
        asks: "GET /status".to_owned(),
        why: String::new(),
        came_to,
        said: Vec::new(),
    }
}

fn broke(check: &str, verdict: Verdict) -> Changed {
    Changed {
        now: Finding::in_category(Category::Services, check, "it answers", verdict),
        before: None,
    }
}

#[test]
fn what_held_an_install_back_is_every_proof_that_did_not_hold_and_every_check_it_broke() {
    let proofs = [
        proof("abs.passes", Some(ProofVerdict::Passed)),
        proof(
            "abs.fails",
            Some(ProofVerdict::Failed {
                faults: vec!["status 502".to_owned(), "app is missing".to_owned()],
            }),
        ),
        proof(
            "abs.unrun",
            Some(ProofVerdict::Unproven {
                why: "nothing answered".to_owned(),
            }),
        ),
        proof("abs.unasked", None),
    ];
    let failing = Problem::new(
        crate::error::codes::life::OFFLINE_INSTALL_UNHELD,
        "Jellyfin stopped answering",
        "",
        Remedy::new("Start it"),
    );
    let verified = Verification {
        broke: vec![
            broke("credentials.jellyfin", Verdict::Fail(failing)),
            broke("service.door", Verdict::Pass { note: None }),
        ],
        unsettled: Vec::new(),
    };

    assert_eq!(
        shortfalls(&proofs, Some(&verified)),
        [
            "abs.fails: status 502, app is missing",
            "abs.unrun: nothing answered",
            "Jellyfin stopped answering (credentials.jellyfin)",
            "it answers (service.door)",
        ]
    );
    let said = shortfalls(&proofs, Some(&verified)).join("; ");
    assert_eq!(crate::config::store::withheld_text(&said), said);
}

#[test]
fn an_install_that_did_not_hold_says_why_where_it_knows_and_nothing_where_it_does_not() {
    let mut unrun = proof("abs.unrun", None);
    unrun.said = vec!["bound to nothing".to_owned()];
    let refused = unheld(
        "audiobookshelf",
        &["abs.unrun: nothing answered".to_owned()],
    )
    .quoting(quoted(&[unrun]));
    assert_eq!(
        refused.detail_to_the_operator().as_deref(),
        Some("abs.unrun: nothing answered\nabs.unrun: bound to nothing")
    );
    assert_eq!(
        refused.for_a_key().detail_to_the_operator().as_deref(),
        Some("abs.unrun: nothing answered")
    );
    assert_eq!(unheld("audiobookshelf", &[]).detail, None);
    assert_eq!(
        unheld("audiobookshelf", &["abs.fails: status 502".to_owned()]).detail,
        Some("abs.fails: status 502".to_owned())
    );
    assert!(shortfalls(&[proof("abs.passes", Some(ProofVerdict::Passed))], None).is_empty());
}

/// The part the bundle installs as `plugin`.
fn part(plugin: &str) -> Option<&'static lemonfiber_bundled::Pinned> {
    lemonfiber_bundled::PINNED
        .iter()
        .find(|one| one.first_party.plugin == plugin)
}

/// The plugins `parts` name, in their order.
fn named(parts: &[&lemonfiber_bundled::Pinned]) -> Vec<&'static str> {
    parts.iter().map(|one| one.first_party.plugin).collect()
}

#[test]
fn a_part_is_installed_after_the_parts_providing_what_it_asks_for_and_otherwise_in_turn() {
    let given: Vec<_> = ["audiobookshelf", "door", "flaresolverr", "jellyfin"]
        .into_iter()
        .filter_map(part)
        .collect();
    assert_eq!(given.len(), 4);

    let ordered = super::in_order(given);

    assert_eq!(
        named(&ordered),
        ["audiobookshelf", "flaresolverr", "jellyfin", "door"]
    );
}

/// Installs on offer over gluetun, whose reading lists its egress guard to approve.
fn guarding() -> Offline {
    Offline {
        installs: vec![InstallOffered {
            plugin: "gluetun".to_owned(),
            offer: Some("gluetun-offer".to_owned()),
            why: None,
            taking: Vec::new(),
            reaching: Vec::new(),
            approvals: vec!["egress-guard@gluetun".to_owned()],
        }],
        offer: Some("the-offer".to_owned()),
        coming: Vec::new(),
        restarts: Vec::new(),
    }
}

/// What answering `offer` with each of `approved` comes to over that install, with the stack
/// held.
async fn answering(
    ctx: &crate::app::Ctx,
    offer: Option<&str>,
    approved: &[String],
) -> Result<super::Answered, Box<Problem>> {
    let claim = crate::app::engine::claimed(ctx, "up").await?;
    answer(ctx, &claim, guarding(), offer, approved).await
}

#[tokio::test]
async fn a_start_answering_the_offer_without_a_shape_its_install_takes_is_refused_before_it_installs(
) {
    let ctx = crate::test_support::a_context().build();

    let said = answering(&ctx, Some("the-offer"), &[]).await;

    let Err(problem) = said else {
        unreachable!("an install whose shape was not approved is refused")
    };
    assert_eq!(problem.code, lemonfiber_error::codes::plugin::UNAPPROVED);
    assert!(
        problem
            .remedies
            .iter()
            .any(|remedy| remedy.detail.as_deref() == Some("egress-guard@gluetun")),
        "{problem:?}"
    );
}

#[tokio::test]
async fn a_start_approving_a_shape_no_install_on_offer_takes_is_refused_before_it_installs() {
    let ctx = crate::test_support::a_context().build();
    let given = [
        "egress-guard@gluetun".to_owned(),
        "render@jellyfin".to_owned(),
    ];

    let said = answering(&ctx, Some("the-offer"), &given).await;

    let Err(problem) = said else {
        unreachable!("an approval naming nothing on offer is refused")
    };
    assert_eq!(problem.code, lemonfiber_error::codes::plugin::UNAPPROVED);
    assert!(
        problem
            .summary
            .starts_with("render@jellyfin is not something gluetun"),
        "{problem:?}"
    );
}

#[tokio::test]
async fn a_start_answering_no_offer_leaves_the_installs_on_offer_whatever_it_approves() {
    let ctx = crate::test_support::a_context().build();

    let said = answering(&ctx, None, &[]).await;

    let Ok(super::Answered::Unanswered(offline)) = said else {
        unreachable!("a start answering no offer leaves the installs on offer")
    };
    assert_eq!(offline, guarding());
}

/// How each fence of the project is created while every part of `parts` is installed in turn,
/// each step on an engine whose host took another address, and by the start after them: each
/// entry it is written with once its part is installed. Each step knows every part to come
/// where `knowing`, and every step makes its networks on the one engine, which refuses two
/// on one subnet.
async fn created(
    parts: &[crate::plugin::Installed],
    knowing: bool,
) -> std::collections::BTreeMap<String, std::collections::BTreeSet<Vec<String>>> {
    let scratch =
        lemonfiber_fixtures::scratch::Scratch::new(&format!("installing-fences-{knowing}"));
    let ctx = crate::test_support::a_context()
        .settings(crate::config::Settings {
            stack_dir: Some(scratch.to_path_buf()),
            ..crate::config::Settings::default()
        })
        .holding(scratch)
        .build();
    let Ok(manifest) = ctx.stack.manifest() else {
        unreachable!("the stack a test stands on reads");
    };
    let directory = crate::app::project::directory(&ctx).unwrap_or_default();
    let write = |name: &str, text: &str| {
        assert!(std::fs::write(directory.join(name), text).is_ok());
    };
    write(crate::fence::NFTABLES_HELD, crate::fence::HOLDS);
    let expecting = ctx.clone().expecting(parts.to_vec());
    let steps = (1..=parts.len())
        .map(|installed| (installed, if knowing { &expecting } else { &ctx }))
        .chain(std::iter::once((parts.len(), &ctx)));
    let mut created: std::collections::BTreeMap<_, std::collections::BTreeSet<_>> =
        std::collections::BTreeMap::new();
    for (step, (installed, ctx)) in steps.enumerate() {
        let installed: Vec<_> = parts.iter().take(installed).cloned().collect();
        let topology = crate::app::project::placed_on(ctx, &manifest, &installed);
        let made = crate::app::project::networks_ensured(ctx, &topology).await;
        assert!(made.is_ok(), "step {step}: {:?}", made.err());
        write(
            crate::fence::HELD,
            &format!("203.0.113.7\nfe80::{:x}\n", step + 1),
        );
        let project = crate::app::project::current(ctx, &manifest, &installed);
        let written = crate::project::document::written(&project.text, &[], "lemonfiber");
        let services: Vec<String> = installed
            .iter()
            .flat_map(|one| &one.services)
            .filter(|placed| {
                placed
                    .fields
                    .network
                    .as_ref()
                    .is_none_or(|network| !network.fenced)
            })
            .map(|placed| placed.service.clone())
            .collect();
        for fence in project.fences_of(&services) {
            let entries = written
                .get(&fence)
                .map(|one| one.entries.clone())
                .unwrap_or_default();
            created.entry(fence).or_default().insert(entries);
        }
    }
    created
}

/// A first start handing each fence the networks it ends on creates each once, however many
/// parts are installed after it; one that does not know them creates the proxy's adapter's
/// again.
#[tokio::test]
async fn a_first_start_installing_every_part_creates_each_fence_once() {
    let ordered = super::in_order(uninstalled(PINNED, &[]));
    let every = crate::test_support::adapted::installed_parts();
    let parts: Vec<crate::plugin::Installed> = ordered
        .iter()
        .filter_map(|one| {
            every
                .iter()
                .find(|part| part.plugin == one.first_party.plugin)
        })
        .cloned()
        .collect();
    assert!(parts.len() > 1);
    let times = async |knowing: bool| -> std::collections::BTreeMap<String, usize> {
        created(&parts, knowing)
            .await
            .into_iter()
            .map(|(fence, entries)| (fence, entries.len()))
            .collect()
    };

    let once = times(true).await;

    for fence in ["caddy-adapter-fence", "door-fence", "request-gate-fence"] {
        assert!(once.contains_key(fence), "{fence}: {once:?}");
    }
    assert!(once.values().all(|times| *times == 1), "{once:?}");
    assert!(
        times(false)
            .await
            .get("caddy-adapter-fence")
            .is_some_and(|times| *times > 1),
        "each install puts it on another network"
    );
}
