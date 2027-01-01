use std::path::Path;
use std::sync::Arc;

use lemonfiber_fixtures::proving::Proving;
use lemonfiber_fixtures::serving::Serves;
use lemonfiber_fixtures::support::FixedRandom;

use super::super::discovering::discovered;
use super::super::tests::FENCE_IMAGE;
use super::super::tests::asking::{SERVED, answering, sonarr, source};
use super::super::{Failed, Recorded, Recorder, Took, record};
use super::Fences;
use crate::ports::http::Http;
use crate::ports::program::{Program, Unran};
use crate::ports::serving::{Network, Serve, Served, Standing};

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
            fetching: None,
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
    assert!(
        program
            .asked()
            .iter()
            .all(|run| run.image == FENCE_IMAGE && !run.pull)
    );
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
    assert!(read.is_some_and(|read| {
        read.recordings
            .iter()
            .all(|one| matches!(one.took, Took::Unrecorded { .. }))
    }));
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

/// A service for `alias` listening on 8989, inside another's network namespace where
/// `inside`.
fn serve(alias: &str, inside: bool) -> Serve {
    Serve {
        reaching: Vec::new(),
        holds: Vec::new(),
        inside,
        dns_search: Vec::new(),
        checked: None,
        image: "lscr.io/linuxserver/sonarr@sha256:dffc".to_owned(),
        env: Vec::new(),
        command: Vec::new(),
        user: None,
        security_opt: Vec::new(),
        cap_drop: Vec::new(),
        cap_add: Vec::new(),
        pids_limit: 1024,
        read_only: false,
        memory: None,
        binds: Vec::new(),
        tmpfs: Vec::new(),
        listens: (!inside).then_some(8989),
        contract: None,
        alias: alias.to_owned(),
        devices: Vec::new(),
    }
}

#[tokio::test]
async fn a_fence_the_engine_will_not_start_fails_its_service_and_starts_nothing_inside_it() {
    let serving = sonarr().unfencing(Unran::Refused {
        reason: "no room".to_owned(),
    });
    let read = fenced("fenced-unstarted", &serving).await;
    assert!(
        failed(read.as_ref()).is_some_and(|(_, why)| why
            .contains("its fence was not started: the container engine refused the run: no room")),
        "{read:?}"
    );
    assert!(serving.fences().is_empty());
    assert!(serving.asked().is_empty(), "nothing starts unfenced");
}

#[tokio::test]
async fn a_container_inside_another_runs_inside_its_fence_which_goes_once_both_have() {
    let adapter = Served {
        container: "adapter".to_owned(),
        network: "lemonfiber-record-1-1-0".to_owned(),
        hostname: "adapter".to_owned(),
        addresses: Vec::new(),
        machine: Vec::new(),
        port: None,
        contract: None,
    };
    let serving = sonarr().besides(Ok(adapter));
    let program = Proving::fencing();
    let http = answering(WANTED);
    let shared = || -> Arc<dyn Http> { Arc::clone(&http) as Arc<dyn Http> };
    let recorder = Recorder {
        program: program.as_ref(),
        serving: &serving,
        transport: &shared,
        random: &FixedRandom(Some(vec![7; 32])),
        taking: &crate::plugin::Retaking::default(),
        confined: &lemonfiber_adapters::Disk,
        patience: std::time::Duration::from_secs(2),
        fence: Some(FENCE_IMAGE),
        fetching: None,
    };
    let fences = Fences::readied(recorder, &["sonarr", "adapter"], &[], (&[], &[])).await;
    assert!(fences.is_ok());
    let Ok(fences) = fences else {
        return;
    };
    let upstream = fences.started(&serve("sonarr", false), None).await;
    assert!(upstream.is_ok(), "{upstream:?}");
    let Ok(upstream) = upstream else {
        return;
    };
    let inside = fences
        .started(&serve("adapter", true), Some(&upstream))
        .await;
    assert_eq!(inside.map(|one| one.container), Ok("adapter".to_owned()));
    assert_eq!(
        serving.fences().len(),
        1,
        "the adapter runs inside sonarr's fence"
    );

    fences.removed(&upstream).await;
    assert!(
        serving.unfenced().is_empty(),
        "the adapter still runs inside it"
    );
    fences.ended().await;
    assert_eq!(serving.unfenced().len(), 1);
    assert_eq!(serving.networks_removed().len(), 1);
}

#[tokio::test]
async fn a_container_handed_a_directory_outside_the_copies_or_refused_inside_another_starts_nothing()
 {
    let serving = sonarr().besides(Err(Unran::Refused {
        reason: "no namespace".to_owned(),
    }));
    let program = Proving::fencing();
    let http = answering(WANTED);
    let shared = || -> Arc<dyn Http> { Arc::clone(&http) as Arc<dyn Http> };
    let recorder = Recorder {
        program: program.as_ref(),
        serving: &serving,
        transport: &shared,
        random: &FixedRandom(Some(vec![7; 32])),
        taking: &crate::plugin::Retaking::default(),
        confined: &lemonfiber_adapters::Disk,
        patience: std::time::Duration::from_secs(2),
        fence: Some(FENCE_IMAGE),
        fetching: None,
    };
    let Ok(fences) = Fences::readied(recorder, &["sonarr", "adapter"], &[], (&[], &[])).await
    else {
        unreachable!("the fences are readied");
    };
    let mut handed = serve("sonarr", false);
    handed.binds.push(crate::ports::serving::Bound {
        source: "/".into(),
        target: "/config".to_owned(),
        read_only: false,
    });
    let outside = fences.started(&handed, None).await;
    assert!(
        outside
            .as_ref()
            .is_err_and(|why| why.contains("does not lie where")),
        "{outside:?}"
    );
    let Ok(upstream) = fences.started(&serve("sonarr", false), None).await else {
        unreachable!("sonarr starts inside its fence");
    };
    let inside = fences
        .started(&serve("adapter", true), Some(&upstream))
        .await;
    assert!(
        inside
            .as_ref()
            .is_err_and(|why| why.contains("no namespace")),
        "{inside:?}"
    );
    fences.ended().await;
}

#[test]
fn several_are_named_in_a_sentence() {
    assert_eq!(super::and(&["a"]), "a");
    assert_eq!(super::and(&["a", "b"]), "a and b");
    assert_eq!(super::and(&["a", "b", "c"]), "a, b and c");
    assert_eq!(super::and::<&str>(&[]), "");
}

#[tokio::test]
async fn only_the_fence_of_a_service_declaring_discovery_is_handed_it() {
    let serving = sonarr();
    let program = Proving::fencing();
    let http = answering(WANTED);
    let shared = || -> Arc<dyn Http> { Arc::clone(&http) as Arc<dyn Http> };
    let recorder = Recorder {
        program: program.as_ref(),
        serving: &serving,
        transport: &shared,
        random: &FixedRandom(Some(vec![7; 32])),
        taking: &crate::plugin::Retaking::default(),
        confined: &lemonfiber_adapters::Disk,
        patience: std::time::Duration::from_secs(2),
        fence: Some(FENCE_IMAGE),
        fetching: None,
    };
    let declaring = lemonfiber_plugin::Manifest::from_toml(&SERVED.replace(
        "media_types = [\"tv\"]\n",
        "media_types = [\"tv\"]\ndiscovery = { udp = [\"239.255.255.250:1900\"], igmp = \
         [\"224.0.0.22\"] }\n",
    ))
    .map(|manifest| discovered(&manifest))
    .unwrap_or_default();
    assert_eq!(declaring.len(), 1, "{declaring:?}");
    let Ok(fences) =
        Fences::readied(recorder, &["sonarr", "adapter"], &[], (&[], &declaring)).await
    else {
        unreachable!("the fences are readied");
    };
    assert!(fences.started(&serve("sonarr", false), None).await.is_ok());
    assert!(fences.started(&serve("adapter", false), None).await.is_ok());
    let handed: Vec<Vec<String>> = serving
        .fences()
        .iter()
        .map(|fence| {
            fence
                .env
                .iter()
                .filter(|one| one.starts_with(crate::fence::DISCOVERY))
                .cloned()
                .collect()
        })
        .collect();
    assert_eq!(
        handed,
        [
            vec!["LEMONFIBER_FENCE_DISCOVERY=igmp:224.0.0.22,udp:239.255.255.250:1900".to_owned()],
            Vec::new(),
        ]
    );
    fences.ended().await;
}
