use super::{listed, substituting, wiring, CANNOT_FILL, CHOICE_UNWRITABLE};
use crate::app::{Filling, Linking, Outcome};
use crate::error::codes::wire::{ALREADY_FILLS, NOTHING_ASKS, UNREASONABLE};
use crate::wiring::{Reaches, FILLS_KEY};

/// A scratch layout with somewhere to keep a setting and somewhere to keep a
/// journal, which is what a substitution needs and a listing does not.
fn dir(named: &str) -> lemonfiber_fixtures::scratch::Scratch {
    let at = lemonfiber_fixtures::scratch::Scratch::unmade(&format!("wiring-{named}"));
    let _ = std::fs::create_dir_all(at.join("config"));
    let _ = std::fs::create_dir_all(at.join("data"));
    at
}

/// A context over the stack this build pins, its guards moved onto their plugins,
/// keeping its settings in `named`, which it holds, and where that is.
fn ctx(named: &str) -> (crate::app::Ctx, std::path::PathBuf) {
    let scratch = dir(named);
    let at = scratch.to_path_buf();
    let settings = crate::config::Settings {
        env_file: Some(at.join("config").join(".env")),
        stack_dir: Some(at.join("data").join("stack")),
        ..crate::config::Settings::default()
    };
    (
        crate::test_support::guards::moved(
            crate::test_support::a_context()
                .holding(scratch)
                .settings(settings)
                .build(),
        ),
        at,
    )
}

/// What the stack wires to what, as `ctx` reads it.
fn listing(
    ctx: &crate::app::Ctx,
) -> Result<crate::model::WiringReport, Box<crate::error::Problem>> {
    listed(ctx).map(|(_, _, report)| report)
}

/// A choice of `service` for `capability`, with nothing said and no offer answered.
fn fill(capability: &str, service: &str) -> Filling {
    Filling {
        capability: capability.to_owned(),
        service: service.to_owned(),
        reason: None,
        agreement: None,
    }
}

/// The choice read, and then answered with the name its reading printed.
async fn agreed(
    ctx: &crate::app::Ctx,
    filling: Filling,
) -> Result<crate::model::SubstitutionReport, Box<crate::error::Problem>> {
    let reading = substituting(ctx, &filling).await?;
    substituting(
        ctx,
        &Filling {
            agreement: Some(reading.agreement),
            ..filling
        },
    )
    .await
}

/// What the settings file says the operator chose.
fn recorded(at: &std::path::Path) -> Option<String> {
    crate::config::store::read(&at.join("config").join(".env"))
        .ok()
        .and_then(|held| held.get(FILLS_KEY).map(str::to_owned))
}

/// What one asked-for capability reaches, as the listing answers it.
fn asked(report: &crate::model::WiringReport, by: &str, of: &str) -> Option<Vec<String>> {
    report.wired.iter().find_map(|link| match &link.reaches {
        Reaches::Asked {
            capability,
            services,
            ..
        } if link.by == by && capability == of => Some(services.clone()),
        _ => None,
    })
}

/// The listing answers over the stack this build pins, with nothing chosen.
#[test]
fn the_listing_answers_every_link_the_pinned_stack_declares() {
    let (ctx, _at) = ctx("listing");
    let report = listing(&ctx).ok();
    assert_eq!(
        report.as_ref().map(|report| report.wired.len() > 10),
        Some(true),
        "{report:?}"
    );
    assert_eq!(
        report.as_ref().map(|report| report.unfilled.clone()),
        Some(Vec::new())
    );
    assert_eq!(
        report
            .as_ref()
            .and_then(|report| asked(report, "decline", "identity.source")),
        Some(vec!["jellyfin".to_owned()])
    );
}

/// A rehearsal works the whole thing out and writes nothing, which is the answer
/// somebody wants before agreeing to it.
#[tokio::test]
async fn a_rehearsed_substitution_answers_in_full_and_writes_nothing() {
    let (ctx, at) = ctx("rehearsed");
    let rehearsing = ctx.rehearsing();
    let filling = fill("indexer.search", "nzbhydra2");

    let report = substituting(&rehearsing, &filling).await.ok();

    assert_eq!(report.as_ref().map(|report| report.applied), Some(false));
    assert_eq!(
        report
            .as_ref()
            .map(|report| report.substitution.was.clone()),
        Some(Some("prowlarr".to_owned()))
    );
    assert_eq!(
        report
            .as_ref()
            .map(|report| report.substitution.asked_by.clone()),
        Some(vec!["bindery".to_owned()])
    );
    assert_eq!(recorded(&at), None, "a rehearsal recorded a choice");
}

/// A real run records the choice, and the next listing reads it back.
#[tokio::test]
async fn a_substitution_is_recorded_and_read_back() {
    let (ctx, at) = ctx("recorded");
    let filling = fill("indexer.search", "nzbhydra2");

    let report = agreed(&ctx, filling).await.ok();

    assert_eq!(report.map(|report| report.applied), Some(true));
    assert_eq!(recorded(&at).as_deref(), Some("indexer.search=nzbhydra2"));

    let after = listing(&ctx).ok();
    assert_eq!(
        after.and_then(|after| asked(&after, "bindery", "indexer.search")),
        Some(vec!["nzbhydra2".to_owned()])
    );
}

/// While torrents run without a VPN, a choice of what fills the egress guard is refused
/// and names the setting that turns the VPN back on, and nothing is recorded.
#[tokio::test]
async fn filling_the_egress_guard_while_the_vpn_is_declined_is_refused_naming_the_setting() {
    let (mut ctx, at) = ctx("vpn-declined");
    ctx.settings.vpn_declined = true;
    let guard = lemonfiber_contract::capabilities::network::egress::CAPABILITY;

    let problem = substituting(&ctx, &fill(guard, "gluetun")).await.err();

    assert_eq!(
        problem.as_ref().map(|problem| problem.code),
        Some(crate::error::codes::wire::VPN_DECLINED)
    );
    assert!(crate::wiring::REFUSED.contains(&crate::error::codes::wire::VPN_DECLINED));
    assert!(problem.as_ref().is_some_and(|problem| problem.summary
        == "torrents run without a VPN; turn the VPN on first"
        && problem.meaning.contains(crate::config::VPN_KEY)));
    assert_eq!(recorded(&at), None);
}

/// Each refusal is its own mistake with its own next step, so each carries its
/// own code rather than one that did not work.
#[tokio::test]
async fn each_refusal_carries_the_code_that_says_which_mistake_it_was() {
    let (ctx, _at) = ctx("refused");
    let refused = async |capability: &str, service: &str| {
        let problem = substituting(&ctx, &fill(capability, service)).await.err();
        // Listed, so a client reading the list before it meets one can name it.
        if let Some(problem) = &problem {
            assert!(
                crate::wiring::REFUSED.contains(&problem.code),
                "{}",
                problem.code
            );
        }
        problem.map(|problem| problem.code)
    };

    assert_eq!(
        refused("indexer.search", "sabnzbd").await,
        Some(CANNOT_FILL)
    );
    assert_eq!(
        refused("dashboard.show", "homepage").await,
        Some(NOTHING_ASKS)
    );
    assert_eq!(
        refused("request.intake", "seerr").await,
        Some(ALREADY_FILLS)
    );
    assert_eq!(
        refused("identity.source", "jellyfin").await,
        Some(ALREADY_FILLS)
    );
    assert_eq!(
        refused("indexer.search", "plex")
            .await
            .map(lemonfiber_error::Code::as_str),
        Some("WIRE-1")
    );
}

/// Which service fills a capability is a setting, so a run with nowhere to keep
/// one cannot make the choice — and says so rather than reporting it made.
#[tokio::test]
async fn a_run_with_nowhere_to_record_the_choice_refuses_rather_than_pretending() {
    let ctx = crate::test_support::a_context().build();
    let refused = agreed(&ctx, fill("indexer.search", "nzbhydra2"))
        .await
        .err()
        .map(|problem| (problem.code, problem.status()));
    assert_eq!(refused, Some((CHOICE_UNWRITABLE, 500)));
}

/// A stack nothing can read answers neither question. Both halves read the
/// manifest first and neither can say anything useful without it — a listing of
/// nothing would read as a stack that wires nothing, and a substitution worked
/// out against nothing would be a choice recorded for a capability no wiring asks
/// for.
#[tokio::test]
async fn a_stack_that_cannot_be_read_refuses_both_the_listing_and_the_change() {
    let ctx = crate::test_support::a_context()
        .over(crate::test_support::nowhere())
        .build();

    assert!(
        listing(&ctx).is_err(),
        "a stack nothing could read was listed"
    );
    assert!(
        substituting(&ctx, &fill("indexer.search", "nzbhydra2"),)
            .await
            .is_err(),
        "a choice was worked out against a stack nothing could read"
    );
}

/// A settings file that cannot be written refuses, rather than reporting a change
/// it did not make.
///
/// The journal entry goes down first on purpose, so a run stopped between the two
/// leaves an entry for a setting that still holds its old value — which unwinds to
/// the value it already has. What must not happen is the opposite: the answer
/// saying the choice was recorded when the file says otherwise.
#[tokio::test]
async fn a_choice_the_settings_file_will_not_take_is_refused_rather_than_reported_made() {
    let at = dir("unwritable");
    // A directory where the settings file goes: the path exists, so there is
    // somewhere to record the choice, and writing to it cannot succeed.
    let _ = std::fs::create_dir_all(at.join("config").join(".env"));
    let settings = crate::config::Settings {
        env_file: Some(at.join("config").join(".env")),
        stack_dir: Some(at.join("data").join("stack")),
        ..crate::config::Settings::default()
    };
    let ctx = crate::test_support::a_context().settings(settings).build();

    let answered = agreed(&ctx, fill("indexer.search", "nzbhydra2"))
        .await
        .map(|report| report.applied)
        .map_err(|problem| problem.severity);

    assert_eq!(answered, Err(crate::error::Severity::Error));
}

/// The read and the verb arrive as one command and come back as two answers.
#[tokio::test]
async fn the_read_and_the_verb_answer_as_the_two_outcomes_they_are() {
    let (ctx, _at) = ctx("wiring");
    let rehearsing = ctx.rehearsing();
    assert!(matches!(
        wiring(&rehearsing, &Linking::Read).await,
        Ok(Outcome::Wiring(_))
    ));
    assert!(matches!(
        wiring(
            &rehearsing,
            &Linking::Fill(fill("indexer.search", "nzbhydra2"))
        )
        .await,
        Ok(Outcome::Substitution(_))
    ));
}

/// A choice whose record cannot be written is not made: the journal goes down first,
/// and a journal that will not take the entry stops the change it would have recorded.
#[tokio::test]
async fn a_choice_the_journal_will_not_take_is_not_made() {
    let (ctx, at) = ctx("unjournalled");
    assert!(
        std::fs::create_dir_all(at.join("config").join("journal.jsonl.writing").join("held"))
            .is_ok()
    );

    let answered = agreed(&ctx, fill("indexer.search", "nzbhydra2")).await;

    assert!(answered.is_err(), "a choice was made with no record of it");
    assert_eq!(recorded(&at), None, "and the settings file holds it anyway");
}

/// What the settings file holds under `key`.
fn held(at: &std::path::Path, key: &str) -> Option<String> {
    crate::config::store::read(&at.join("config").join(".env"))
        .ok()
        .and_then(|file| file.get(key).map(str::to_owned))
}

/// How the listing says one asked-for capability was settled.
fn settled(
    report: &crate::model::WiringReport,
    by: &str,
    of: &str,
) -> Option<crate::wiring::Settled> {
    report.wired.iter().find_map(|link| match &link.reaches {
        Reaches::Asked {
            capability,
            settled,
            ..
        } if link.by == by && capability == of => Some(settled.clone()),
        _ => None,
    })
}

/// Unanswered, a choice is the reading and nothing more: what it would come to and the
/// name it goes by, with nothing written.
#[tokio::test]
async fn an_unanswered_choice_is_its_reading_and_writes_nothing() {
    let (ctx, at) = ctx("unanswered");
    let report = substituting(&ctx, &fill("indexer.search", "nzbhydra2"))
        .await
        .ok();
    assert_eq!(report.as_ref().map(|report| report.applied), Some(false));
    assert_eq!(
        report.map(|report| report.agreement.split('-').count()),
        Some(super::OFFERED.len()),
        "named part by part"
    );
    assert_eq!(recorded(&at), None);
}

/// A rehearsal answering the offer checks it and still writes nothing.
#[tokio::test]
async fn a_rehearsal_answering_the_offer_writes_nothing() {
    let (ctx, at) = ctx("rehearsed-answer");
    let report = agreed(&ctx.rehearsing(), fill("indexer.search", "nzbhydra2"))
        .await
        .ok();
    assert_eq!(report.map(|report| report.applied), Some(false));
    assert_eq!(recorded(&at), None);
}

/// An answer naming a reading that has since moved is refused, naming what moved, and
/// changes nothing.
#[tokio::test]
async fn an_answer_to_a_moved_reading_is_refused_naming_what_moved() {
    let (ctx, at) = ctx("moved");
    let reading = substituting(&ctx, &fill("indexer.search", "nzbhydra2"))
        .await
        .ok();
    let mut stale: Vec<String> = reading
        .map(|report| report.agreement.split('-').map(str::to_owned).collect())
        .unwrap_or_default();
    if let Some(second) = stale.get_mut(1) {
        *second = "00000000".to_owned();
    }
    let refused = substituting(
        &ctx,
        &Filling {
            agreement: Some(stale.join("-")),
            ..fill("indexer.search", "nzbhydra2")
        },
    )
    .await
    .err();
    assert_eq!(
        refused.as_ref().map(|problem| problem.code),
        Some(super::WIRING_MOVED)
    );
    assert_eq!(refused.as_ref().map(|problem| problem.status()), Some(400));
    assert!(
        refused.is_some_and(|problem| problem.meaning.contains("what fills it now")
            && !problem.meaning.contains("what asks for it")
            && !problem.meaning.contains("the choice itself")),
        "only the part that moved is named"
    );
    assert_eq!(recorded(&at), None);
}

/// A reason given is recorded with the choice and read back as the choice's own.
#[tokio::test]
async fn a_reason_is_recorded_with_the_choice_and_read_back_beside_it() {
    let (ctx, at) = ctx("reasoned");
    let said = "hydra searches the private trackers prowlarr cannot";
    let report = agreed(
        &ctx,
        Filling {
            reason: Some(said.to_owned()),
            ..fill("indexer.search", "nzbhydra2")
        },
    )
    .await
    .ok();
    assert_eq!(
        report.map(|report| report.substitution.why),
        Some(Some(said.to_owned()))
    );
    assert!(held(&at, crate::wiring::FILLS_WHY_KEY).is_some());
    let listed = listing(&ctx).ok();
    assert!(
        matches!(
            listed.as_ref().and_then(|report| settled(report, "bindery", "indexer.search")),
            Some(crate::wiring::Settled::Chosen { whose: crate::wiring::Whose::Operator, why: Some(why), .. })
                if why == said
        ),
        "{listed:?}"
    );
}

/// A choice made with nothing said, over choices that had nothing said either, writes
/// no reasons setting at all.
#[tokio::test]
async fn a_choice_with_nothing_said_writes_no_reasons() {
    let (ctx, at) = ctx("unreasoned");
    assert!(agreed(&ctx, fill("indexer.search", "nzbhydra2"))
        .await
        .is_ok());
    assert_eq!(held(&at, crate::wiring::FILLS_WHY_KEY), None);
}

/// A reason too long to read beside the choice, or running over more than one line,
/// is refused before anything is read or written.
#[tokio::test]
async fn a_reason_that_cannot_be_recorded_is_refused() {
    let (ctx, at) = ctx("unreasonable");
    for said in [
        "x".repeat(crate::wiring::REASON_MOST + 1),
        "one line\nand another".to_owned(),
        "a \u{1b}[2Jcleared screen".to_owned(),
    ] {
        let refused = substituting(
            &ctx,
            &Filling {
                reason: Some(said),
                ..fill("indexer.search", "nzbhydra2")
            },
        )
        .await
        .err();
        assert_eq!(
            refused.as_ref().map(|problem| problem.code),
            Some(UNREASONABLE)
        );
        assert_eq!(refused.map(|problem| problem.status()), Some(400));
    }
    let longest = "x".repeat(crate::wiring::REASON_MOST);
    assert!(substituting(
        &ctx,
        &Filling {
            reason: Some(longest),
            ..fill("indexer.search", "nzbhydra2")
        },
    )
    .await
    .is_ok());
    assert_eq!(recorded(&at), None);
}

/// Each part of the offer of `one` that the offer of `other` differs in.
fn moved(
    one: &crate::wiring::Substitution,
    other: &crate::wiring::Substitution,
) -> Vec<&'static str> {
    let [one, other] = [one, other].map(|one| super::offer(one, (None, None)));
    crate::agreement::differs(&one, &other, &super::OFFERED)
}

/// An answer carried over to another service, or to a choice that stops or starts something
/// else, is not an answer to this reading.
#[test]
fn an_answer_to_another_service_or_to_what_else_stops_names_what_moved() {
    let one = crate::wiring::Substitution {
        capability: "indexer.search".to_owned(),
        was: Some("prowlarr".to_owned()),
        now: "nzbhydra2".to_owned(),
        asked_by: vec!["bindery".to_owned()],
        along: Vec::new(),
        leaves_unfilled: Vec::new(),
        leaves_behind: Vec::new(),
        stops: Vec::new(),
        starts: Vec::new(),
        stops_called: Vec::new(),
        starts_called: Vec::new(),
        setting: "indexer.search=nzbhydra2".to_owned(),
        why: None,
    };
    let other = crate::wiring::Substitution {
        now: "jackett".to_owned(),
        ..one.clone()
    };
    assert_eq!(moved(&one, &other), vec!["the choice itself"]);

    let stopping = |part: &str| crate::wiring::Substitution {
        stops: vec![part.to_owned()],
        ..one.clone()
    };
    let starting = crate::wiring::Substitution {
        starts: vec!["jellyfin".to_owned()],
        ..one.clone()
    };
    for other in [one.clone(), stopping("emby"), starting] {
        assert_eq!(
            moved(&stopping("jellyfin"), &other),
            vec!["what it stops and starts"]
        );
    }
}

/// A record of what is installed that cannot be read refuses the choice, because a
/// plugin's service may be the very claimant being chosen between.
#[tokio::test]
async fn a_choice_over_a_record_that_will_not_read_is_refused() {
    let (ctx, at) = ctx("record-unread");
    assert!(std::fs::write(at.join("config").join("plugins.json"), "{ not json").is_ok());
    let refused = substituting(&ctx, &fill("indexer.search", "nzbhydra2"))
        .await
        .err()
        .map(|problem| problem.code.as_str().to_owned());
    assert_eq!(refused.as_deref(), Some("PLUGIN-4"));
}

#[test]
fn the_listing_carries_an_installed_plugins_ask_after_the_stacks_with_its_origin() {
    let (ctx, at) = ctx("plugin-asks");
    let mut asker = crate::test_support::a_placed("subfinder", &[], None);
    asker.asks = vec![crate::plugin::Asking {
        native: None,
        capability: "media.serve".to_owned(),
        each: false,
        files: None,
        media_types: Vec::new(),
    }];
    let mut register = crate::plugin::Register::empty();
    assert!(register
        .record(crate::test_support::an_installed("subs", vec![asker]))
        .is_ok());
    let written = register.to_json().unwrap_or_default();
    assert!(std::fs::write(at.join("config").join("plugins.json"), written).is_ok());

    let wired = listing(&ctx).map(|report| report.wired).unwrap_or_default();
    let theirs = wired
        .iter()
        .position(|one| one.by == "subfinder")
        .unwrap_or_else(|| unreachable!("the plugin's ask is not listed"));
    assert!(wired.get(theirs).is_some_and(|one| one.origin
        == crate::origin::Origin::Plugin {
            named: "subs".to_owned()
        }));
    assert!(wired
        .iter()
        .take(theirs)
        .all(|one| one.origin == crate::origin::Origin::Bundled));
    assert!(theirs > 0);
}

mod parting;
mod regenerating;
mod signing;
mod unserved;

/// A curator another files some of its media beside is refused under its own code, naming
/// the other curator and both sets of media, and saying nothing was changed.
#[test]
fn a_curator_sharing_media_with_another_is_refused_naming_both_sets() {
    let (ctx, _) = ctx("shares-media");
    let manifest = ctx
        .stack
        .manifest()
        .unwrap_or_else(|why| unreachable!("the stack a test stands on reads: {why:?}"));
    let refused = crate::wiring::Refused::SharesMedia {
        service: "series-adapter".to_owned(),
        other: "both-adapter".to_owned(),
        both: vec!["tv".to_owned()],
        only: vec!["movies".to_owned()],
    };

    let problem = super::problem(&ctx, &refused, (&manifest, &[]));

    assert!(crate::wiring::REFUSED.contains(&problem.code));
    assert_eq!(problem.code.as_str(), "WIRE-9");
    assert_eq!(
        problem.summary,
        "both-adapter files tv as series-adapter does, and movies besides"
    );
    assert!(problem.meaning.starts_with("Nothing was changed."));
}
