//! A stack service declaring a schedule is written as an installed run-and-exit service
//! is: started by no `up`, brought back by nothing, run with its arguments.

use lemonfiber_manifest::schedule::Schedule;
use serde_norway::Value as Yaml;

use super::{carried, entry, project};

#[test]
fn a_scheduled_stack_service_is_written_run_to_completion_with_its_args_and_others_unchanged() {
    let stack = carried();
    let mut timed = carried();
    let Some(service) = timed
        .services
        .iter_mut()
        .find(|service| !service.host_managed && service.args.is_none())
    else {
        unreachable!("the embedded stack runs a service of its own");
    };
    let id = service.id.clone();
    service.args = Some(vec!["sync".to_owned(), "--quiet".to_owned()]);
    service.schedule = Some(Schedule {
        setting: format!("{id}:schedule"),
        default: "@daily".to_owned(),
    });
    let before = project(&stack, &[]);
    let after = project(&timed, &[]);
    let written = entry(&after, &id);

    assert_eq!(written.get("restart"), Some(&Yaml::from("no")));
    assert_eq!(written.get("scale"), Some(&Yaml::from(0)));
    assert_eq!(
        written.get("command"),
        Some(&Yaml::Sequence(vec![
            Yaml::from("sync"),
            Yaml::from("--quiet")
        ]))
    );
    let kept = entry(&before, &id);
    assert_eq!(kept.get("scale"), None);
    assert_eq!(kept.get("command"), None);
    assert_ne!(kept.get("restart"), Some(&Yaml::from("no")));
    for other in stack.services.iter().filter(|other| other.id != id) {
        assert_eq!(
            entry(&before, &other.id),
            entry(&after, &other.id),
            "{}",
            other.id
        );
    }
}
