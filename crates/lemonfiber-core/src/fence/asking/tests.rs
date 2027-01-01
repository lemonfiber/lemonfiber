use std::sync::Arc;

use lemonfiber_fixtures::proving::Proving;

use super::{Engine, GATEWAY, Gateway, Unshown, gateway};
use crate::ports::program::Joined;

const IMAGE: &str = "ghcr.io/lemonfiber/fence@sha256:9e1d";

/// What the engine `program` stands in for answers about where a container reaches it.
async fn asked(program: &Arc<Proving>) -> Result<Gateway, Unshown> {
    let engine = Engine {
        program: program.as_ref(),
        fetching: None,
    };
    gateway(engine, Some(IMAGE)).await
}

/// The address is read, and the run is on no network with no capability, given only the name
/// a container knows the host by.
#[tokio::test]
async fn where_a_container_reaches_the_host_is_read_from_its_hosts_file() {
    let program = Proving::exiting(0, "172.17.0.1\n");
    assert_eq!(
        asked(&program).await,
        Ok(Gateway {
            address: [172, 17, 0, 1].into(),
            closed: None,
        })
    );
    let runs = program.asked();
    let run = runs.first();
    assert_eq!(
        run.map(|run| run.args.clone()),
        Some(vec![GATEWAY.to_owned()])
    );
    assert_eq!(
        run.map(|run| run.network.clone()),
        Some(Joined::HostNamed("host.docker.internal".to_owned()))
    );
    assert_eq!(run.map(|run| run.cap_add.clone()), Some(Vec::new()));
    assert_eq!(run.map(|run| run.read_only), Some(true));
}

/// An address a fence stays closed to is read with why.
#[tokio::test]
async fn an_address_a_fence_stays_closed_to_is_read_with_why() {
    let program = Proving::exiting(0, "203.0.113.9\nno network gives itself that\n");
    assert_eq!(
        asked(&program).await,
        Ok(Gateway {
            address: [203, 0, 113, 9].into(),
            closed: Some("no network gives itself that".to_owned()),
        })
    );
}

/// An engine giving no one address, answering what is not one, or not asked is never read as
/// giving one.
#[tokio::test]
async fn an_answer_that_is_not_one_address_is_said_and_never_read_as_one() {
    let two = asked(&Proving::exiting(1, "it is given two\n")).await;
    assert_eq!(two, Err(Unshown::Cannot("it is given two".to_owned())));
    for said in [
        "",
        "fd00::1\n",
        "172.17.0.1\nwhy\nmore\n",
        "172.17.0.1:80\n",
    ] {
        let read = asked(&Proving::exiting(0, said)).await;
        assert!(
            matches!(&read, Err(Unshown::Unasked(why)) if why.contains("rather than an address")),
            "{said:?}: {read:?}"
        );
    }
    assert!(asked(&Proving::exiting(3, "")).await.is_err());
    assert!(asked(&Proving::overrunning("172.17.0.1\n")).await.is_err());
    assert!(asked(&Proving::unreachable()).await.is_err());
    let answering = Proving::exiting(0, "172.17.0.1\n");
    let engine = Engine {
        program: answering.as_ref(),
        fetching: None,
    };
    assert!(gateway(engine, None).await.is_err());
}
