use std::net::IpAddr;
use std::sync::Arc;

use lemonfiber_fixtures::proving::Proving;
use lemonfiber_fixtures::support::Reporting;

use super::resolvers;
use crate::app::Ctx;
use crate::ports::program::{Joined, Program};
use crate::test_support::egress::sheltering;

/// This machine's own addresses: one on the home network, one of the engine's, loopback.
const HERE: [&str; 3] = ["192.168.1.5", "172.17.0.1", "127.0.0.1"];

/// A machine at each of `addresses`, whose engine runs images as `program` does.
fn machine(name: &str, addresses: &[&str], program: &Arc<Proving>) -> Ctx {
    let ctx =
        sheltering(name, Reporting::absent()).with_program(Arc::clone(program) as Arc<dyn Program>);
    let directory = crate::app::project::directory(&ctx).unwrap_or_default();
    let addresses: Vec<IpAddr> = addresses
        .iter()
        .filter_map(|one| one.parse().ok())
        .collect();
    assert!(std::fs::create_dir_all(&directory).is_ok());
    let held = crate::fence::addresses(&addresses);
    assert!(std::fs::write(directory.join(crate::fence::HELD), held).is_ok());
    ctx
}

#[tokio::test]
async fn each_address_of_this_machine_a_resolver_answers_at_is_told_and_no_other() {
    let program = Proving::exiting(0, "192.168.1.5\n203.0.113.9\n");
    let ctx = machine("overheard", &HERE, &program);

    let answering = resolvers(&ctx).await;

    assert_eq!(answering, Ok("192.168.1.5".parse().into_iter().collect()));
    let asked = program.asked();
    assert!(
        matches!(asked.as_slice(), [run] if run.network == Joined::Host
            && run.cap_add.is_empty()
            && run.read_only
            && run.args.ends_with(&["192.168.1.5".to_owned(), "172.17.0.1".to_owned()])),
        "{asked:?}"
    );
}

#[tokio::test]
async fn what_is_not_asked_or_not_answered_is_not_read_as_no_resolver() {
    let program = Proving::exiting(0, "");
    let ctx = machine("overheard-nowhere", &["127.0.0.1"], &program);
    assert!(resolvers(&ctx)
        .await
        .is_err_and(|why| why.contains("first start")));
    assert!(program.asked().is_empty());

    for (index, program) in [Proving::exiting(127, ""), Proving::unreachable()]
        .into_iter()
        .enumerate()
    {
        let ctx = machine(&format!("overheard-unasked-{index}"), &HERE, &program);
        assert!(resolvers(&ctx).await.is_err());
    }
}
