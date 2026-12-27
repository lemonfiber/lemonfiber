use lemonfiber_fixtures::support::Reporting;

use super::outside;
use crate::ports::docker::{Container, Health, Lifecycle};

/// The containers of `services`, each in the network of its fence where that is one of them.
fn containers(services: &[&str], lifecycle: Lifecycle) -> Vec<Container> {
    Reporting::holding(services, lifecycle, Health::Healthy).containers
}

fn fenced() -> Vec<String> {
    vec!["solver".to_owned()]
}

#[test]
fn a_service_in_the_network_of_its_running_fence_is_not_outside_it() {
    let up = containers(&["solver", "solver-fence"], Lifecycle::Running);

    assert!(outside(&up, &fenced()).is_empty());
}

#[test]
fn a_service_with_no_fence_or_in_another_network_than_its_fences_is_outside_it() {
    let alone = containers(&["solver"], Lifecycle::Running);
    let mut beside = containers(&["solver", "solver-fence"], Lifecycle::Running);
    for container in &mut beside {
        container.inside = None;
    }

    assert_eq!(outside(&alone, &fenced()), fenced());
    assert_eq!(outside(&beside, &fenced()), fenced());
}

#[test]
fn a_service_left_running_by_a_fence_that_stopped_is_outside_it_and_a_stopped_one_is_not() {
    let mut fallen = containers(&["solver", "solver-fence"], Lifecycle::Running);
    for container in &mut fallen {
        if container.service == "solver-fence" {
            container.lifecycle = Lifecycle::Exited;
        }
    }
    let stopped = containers(&["solver"], Lifecycle::Exited);

    assert_eq!(outside(&fallen, &fenced()), fenced());
    assert!(outside(&stopped, &fenced()).is_empty());
}
