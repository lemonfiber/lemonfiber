use std::path::Path;
use std::sync::Arc;

use lemonfiber_fixtures::proving::Proving;
use lemonfiber_fixtures::serving::Serves;
use lemonfiber_fixtures::support::FixedRandom;

use super::super::tests::asking::{answering, sonarr, source, SERVED};
use super::super::tests::FENCE_IMAGE;
use super::super::{record, Failed, Recorded, Recorder, Took};
use crate::ports::http::Http;
use crate::ports::program::{Program, Unran};
use crate::ports::serving::{Network, Standing};

/// The answers every test's service gives.
const WANTED: &str = "{\"page\": 1, \"records\": [], \"totalRecords\": 0}";

/// The plugin at `at` recorded on `serving`, its fence the one `fence` names run on
/// `program`.
async fn taken(
    at: &Path,
    serving: &Serves,
    program: &dyn Program,
    fence: Option<&str>,
) -> Option<Recorded> {
    let http = answering(WANTED);
    let shared = || -> Arc<dyn Http> { Arc::clone(&http) as Arc<dyn Http> };
    record(
        at,
        Recorder {
            program,
            serving,
            transport: &shared,
            random: &FixedRandom(Some(vec![7; 32])),
            taking: &crate::plugin::Retaking::default(),
            confined: &lemonfiber_adapters::Disk,
            patience: std::time::Duration::from_secs(2),
            fence,
            pull: false,
        },
    )
    .await
    .ok()
}

/// [`SERVED`] recorded on `serving`, as an engine whose containers hold a fence's rules
/// answers its probes.
async fn fenced(name: &str, serving: &Serves) -> Option<Recorded> {
    let at = source(name, SERVED);
    taken(&at, serving, Proving::fencing().as_ref(), Some(FENCE_IMAGE)).await
}

/// The one service that failed, with the step and why.
fn failed(read: Option<&Recorded>) -> Option<(String, String)> {
    read.and_then(|read| read.failed.first())
        .map(|Failed { step, why, .. }| (step.clone(), why.clone()))
}

#[tokio::test]
async fn every_container_runs_inside_a_fence_on_the_run_s_network_handed_what_it_holds_to() {
    let at = source("fenced-held", SERVED);
    let serving = sonarr();
    let program = Proving::fencing();
    let read = taken(&at, &serving, program.as_ref(), Some(FENCE_IMAGE)).await;
    assert!(
        read.as_ref().is_some_and(|read| read.failed.is_empty()),
        "{read:?}"
    );

    let fences = serving.fences();
    assert_eq!(fences.len(), 1, "{fences:?}");
    let Some(fence) = fences.first() else {
        return;
    };
    assert_eq!(fence.image, FENCE_IMAGE);
    assert_eq!(fence.command, ["stack"]);
    assert_eq!(fence.cap_add, ["NET_ADMIN"]);
    assert_eq!(fence.cap_drop, ["ALL"]);
    assert_eq!(fence.security_opt, ["no-new-privileges:true"]);
    assert_eq!(fence.user, None);
    assert!(fence.read_only);
    assert_eq!(fence.pids_limit, 1024);
    assert_eq!(fence.memory, Some(32 * 1024 * 1024));
    assert!(fence.binds.is_empty() && fence.devices.is_empty());
    assert_eq!(fence.dns_search, ["."]);
    assert_eq!(fence.alias, "sonarr");
    assert_eq!(fence.holds, [8989]);
    assert_eq!(
        fence.env,
        [
            "LEMONFIBER_FENCE_HOST_ADDRESSES=192.168.65.254",
            "LEMONFIBER_FENCE_NETWORKS=172.18.0.0/16=172.18.0.1",
            "LEMONFIBER_FENCE_NAMES=sonarr",
            "LEMONFIBER_FENCE_REPORTED=refusals",
        ]
    );

    let served = serving.asked();
    assert_eq!(served.len(), 1);
    assert!(served.iter().all(|one| one.inside));
    assert_eq!(serving.removed().len(), 1);
    assert_eq!(serving.unfenced().len(), 1, "its fence goes with it");
    assert_eq!(serving.networks_removed().len(), 1, "and then the network");

    let probed: Vec<Vec<String>> = program.asked().iter().map(|run| run.args.clone()).collect();
    assert_eq!(probed, [vec!["nftables", "reported"], vec!["addresses"]]);
    assert!(program
        .asked()
        .iter()
        .all(|run| run.image == FENCE_IMAGE && !run.pull));
}

#[tokio::test]
async fn what_a_fence_refused_fails_the_service_at_the_request_naming_each_host_once() {
    let serving = sonarr().fences_logging(&[
        "",
        "fence: refused question api.sonarr.tv\n\
         fence: refused question api.sonarr.tv\n\
         fence: refused connection 104.16.1.2 443\n\
         fence: refused connection 192.0.2.1 51820\n",
    ]);
    let at = source("fenced-refused", SERVED);
    let read = taken(
        &at,
        &serving,
        Proving::fencing().as_ref(),
        Some(FENCE_IMAGE),
    )
    .await;
    assert_eq!(
        failed(read.as_ref()),
        Some((
            "asking proof sonarr.guarded".to_owned(),
            "proof sonarr.guarded made sonarr reach api.sonarr.tv and 104.16.1.2, outside the \
             recording, and a recorded run reaches nothing outside it"
                .to_owned()
        ))
    );
    assert!(read.is_some_and(|read| read
        .recordings
        .iter()
        .all(|one| matches!(one.took, Took::Unrecorded { .. }))));
    assert!(!at.join("recordings").exists(), "nothing is written");
    assert_eq!(serving.unfenced().len(), 1);
}

#[tokio::test]
async fn a_refusal_while_the_service_comes_up_fails_it_at_its_health() {
    let serving = sonarr().fences_logging(&["fence: refused question services.sonarr.tv\n"]);
    let read = fenced("fenced-at-health", &serving).await;
    assert_eq!(
        failed(read.as_ref()),
        Some((
            "health".to_owned(),
            "waiting on its health made sonarr reach services.sonarr.tv, outside the recording, \
             and a recorded run reaches nothing outside it"
                .to_owned()
        ))
    );
}

#[tokio::test]
async fn a_fence_that_exits_while_its_service_runs_fails_it_naming_its_last_line() {
    let serving = sonarr()
        .fences_standing(vec![Ok(Standing::Healthy), Ok(Standing::Exited(1))])
        .fences_logging(&["fence: the refusal log stopped: the kernel lost 3 messages\n"]);
    let read = fenced("fenced-exited", &serving).await;
    assert_eq!(
        failed(read.as_ref()),
        Some((
            "health".to_owned(),
            "waiting on its health ended with the fence sonarr runs inside exiting 1, last \
             writing fence: the refusal log stopped: the kernel lost 3 messages"
                .to_owned()
        ))
    );
}

#[tokio::test]
async fn a_fence_whose_rules_are_taken_away_while_its_service_runs_fails_it() {
    let serving = sonarr()
        .fences_standing(vec![Ok(Standing::Healthy), Ok(Standing::Unhealthy)])
        .fences_logging(&["fence: the table lemonfiber_fence is not in force\n"]);
    let read = fenced("fenced-unheld-later", &serving).await;
    assert_eq!(
        failed(read.as_ref()),
        Some((
            "health".to_owned(),
            "waiting on its health ended with the fence sonarr runs inside no longer holding \
             its rules, last writing fence: the table lemonfiber_fence is not in force"
                .to_owned()
        ))
    );
    assert_eq!(serving.unfenced().len(), 1);
}

#[tokio::test]
async fn a_fence_the_engine_will_not_describe_fails_its_service() {
    let serving = sonarr().fences_standing(vec![
        Ok(Standing::Healthy),
        Err(Unran::Unreachable {
            reason: "the engine went away".to_owned(),
        }),
    ]);
    let read = fenced("fenced-undescribed", &serving).await;
    assert!(
        failed(read.as_ref()).is_some_and(|(step, why)| step == "health"
            && why.contains("unable to say whether the fence sonarr runs inside holds its rules")
            && why.contains("the engine went away")),
        "{read:?}"
    );
}

#[tokio::test]
async fn a_service_starts_only_once_its_fence_says_it_holds_its_rules() {
    let serving = sonarr()
        .fences_standing(vec![Ok(Standing::Running)])
        .fences_logging(&["fence: LEMONFIBER_FENCE_NAMES names nothing\n"]);
    let read = fenced("fenced-unheld", &serving).await;
    assert!(
        failed(read.as_ref()).is_some_and(|(step, why)| step == "container"
            && why.starts_with("its fence did not say it holds its rules within 2 seconds")
            && why.ends_with("last writing fence: LEMONFIBER_FENCE_NAMES names nothing")),
        "{read:?}"
    );
    assert!(serving.asked().is_empty(), "the service is never started");
    assert_eq!(serving.unfenced().len(), 1);
    assert_eq!(serving.networks_removed().len(), 1);
    let unseen = sonarr().fences_standing(vec![Err(Unran::Unreachable {
        reason: "the engine went away".to_owned(),
    })]);
    let read = fenced("fenced-unseen", &unseen).await;
    assert!(
        failed(read.as_ref()).is_some_and(|(step, why)| step == "container"
            && why.starts_with("its fence was not seen to hold its rules: ")
            && why.contains("the engine went away")),
        "{read:?}"
    );
    assert!(unseen.asked().is_empty());
}

#[tokio::test]
async fn nothing_is_served_where_no_fence_can_hold_the_recording() {
    let at = source("fenced-unpinned", SERVED);
    let serving = sonarr();
    let program = Proving::fencing();
    let read = taken(&at, &serving, program.as_ref(), None).await;
    assert!(
        failed(read.as_ref())
            .is_some_and(|(step, why)| step == "fence" && why.contains("pins no fence image")),
        "{read:?}"
    );
    assert!(program.asked().is_empty());

    for (named, program, said) in [
        (
            "fenced-unheld-rules",
            Proving::commanded(
                vec![(
                    "nftables",
                    Proving::exited(1, "nft: Operation not permitted"),
                )],
                Proving::exited(0, ""),
            ),
            "cannot hold the nftables rules a fence installs: nft: Operation not permitted",
        ),
        (
            "fenced-old-image",
            Proving::commanded(
                vec![("nftables", Proving::exited(2, ""))],
                Proving::exited(0, ""),
            ),
            "exited 2 rather than answering",
        ),
        (
            "fenced-unaddressed",
            Proving::commanded(
                vec![
                    ("nftables", Proving::exited(0, "held\n")),
                    ("addresses", Proving::exited(0, "")),
                ],
                Proving::exited(0, ""),
            ),
            "answered no address that can be read",
        ),
    ] {
        let at = source(named, SERVED);
        let read = taken(&at, &serving, program.as_ref(), Some(FENCE_IMAGE)).await;
        assert!(
            failed(read.as_ref()).is_some_and(|(step, why)| step == "fence" && why.contains(said)),
            "{named}: {read:?}"
        );
    }
    assert!(serving.fences().is_empty() && serving.asked().is_empty());
    assert!(serving.networks_removed().is_empty(), "no network was made");
}

#[tokio::test]
async fn a_network_the_engine_will_not_make_or_describe_serves_nothing() {
    let refused = sonarr().networking(Err(Unran::Refused {
        reason: "address pools exhausted".to_owned(),
    }));
    let read = fenced("fenced-no-network", &refused).await;
    assert!(
        failed(read.as_ref()).is_some_and(
            |(step, why)| step == "network" && why.contains("address pools exhausted")
        ),
        "{read:?}"
    );

    let unread = sonarr().networking(Ok(Network {
        name: "lemonfiber-record-1-1-0".to_owned(),
        subnet: "172.18.0.1/16".to_owned(),
        gateway: "172.18.0.1".to_owned(),
        machine: Vec::new(),
    }));
    let read = fenced("fenced-unread-network", &unread).await;
    assert!(
        failed(read.as_ref()).is_some_and(|(step, why)| step == "fence"
            && why.contains("subnet 172.18.0.1/16 and gateway 172.18.0.1")),
        "{read:?}"
    );
    assert_eq!(unread.networks_removed().len(), 1);
    assert!(unread.fences().is_empty());
}

#[test]
fn several_are_named_in_a_sentence() {
    assert_eq!(super::and(&["a"]), "a");
    assert_eq!(super::and(&["a", "b"]), "a and b");
    assert_eq!(super::and(&["a", "b", "c"]), "a, b and c");
    assert_eq!(super::and::<&str>(&[]), "");
}
