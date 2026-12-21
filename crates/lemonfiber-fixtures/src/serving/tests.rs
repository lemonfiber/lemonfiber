use lemonfiber_ports::serving::{Host, Hosts, Serving as _, StandIn};

use super::{Serves, CHOSEN};

fn on(port: u16) -> StandIn {
    StandIn {
        port,
        tls: None,
        hosts: Hosts::Any(Host::default()),
    }
}

/// A stand-in asked for on a port answers on it, and each asked for on a port the
/// machine chooses answers on the next one chosen, every one kept as asked.
#[tokio::test]
async fn a_stand_in_answers_on_its_port_or_on_the_next_one_chosen() {
    let serving = Serves::on(49153);
    let mut answered = Vec::new();
    for port in [8080, 0, 0] {
        if let Ok(answering) = serving.stand_in(&on(port)).await {
            answered.push(answering.port());
        }
    }
    assert_eq!(answered, vec![8080, CHOSEN, CHOSEN + 1]);
    assert_eq!(serving.stood_in(), vec![on(8080), on(0), on(0)]);
}
