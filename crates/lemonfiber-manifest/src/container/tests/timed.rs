//! A run-and-exit service, held to naming a time, a setting of its own namespace, and
//! nothing that reaches it.

use crate::schedule::Schedule;

use super::*;

fn schedule(setting: &str, default: &str) -> Schedule {
    Schedule {
        setting: setting.to_owned(),
        default: default.to_owned(),
    }
}

fn timed_wrong(timed: &Schedule) -> Vec<String> {
    let none = NONE;
    let mut one = plain(&none);
    one.port = None;
    one.schedule = Some(timed);
    wrong(&one)
}

#[test]
fn a_service_nothing_reaches_runs_at_the_times_a_setting_of_its_own_names() {
    for default in ["15 3 * * *", "@daily", "*/30 * * * 1-5"] {
        let timed = schedule("jellyfin:sweep-at", default);
        assert_eq!(timed_wrong(&timed), Vec::<String>::new(), "{default}");
    }
}

#[test]
fn a_default_that_names_no_time_is_refused_naming_the_service() {
    for default in ["", "@reboot", "every night", "61 * * * *", "* * * *"] {
        let timed = schedule("jellyfin:sweep-at", default);
        assert_eq!(
            timed_wrong(&timed),
            [format!(
                "service jellyfin.schedule.default: {default} is no time jellyfin runs at: a \
                 five-field cron expression or one of @hourly, @daily, @weekly and @monthly"
            )]
        );
    }
}

#[test]
fn a_setting_outside_the_services_namespace_is_refused() {
    for setting in ["sweep-at", "sonarr:sweep-at", "jellyfin:"] {
        let timed = schedule(setting, "@daily");
        assert_eq!(
            timed_wrong(&timed),
            [format!(
                "service jellyfin.schedule.setting: {setting} is not a setting of jellyfin's, \
                 written jellyfin:<name>, so the times jellyfin runs at would be read from a \
                 setting something else holds"
            )]
        );
    }
}

#[test]
fn a_scheduled_service_something_reaches_is_refused_naming_why() {
    let none = NONE;
    let timed = schedule("jellyfin:sweep-at", "@daily");
    let provided = ["media.library".to_owned()];
    let further = [Publish {
        port: 8920,
        listens: None,
    }];
    let quiet = || {
        let mut one = plain(&none);
        one.port = None;
        one.schedule = Some(&timed);
        one
    };
    let mut speaking = quiet();
    speaking.reached.speaks = true;
    let mut bound = quiet();
    bound.reached.binds = true;
    let mut ported = quiet();
    ported.port = Some(8096);
    let mut publishing = quiet();
    publishing.publish = &further;
    let mut providing = quiet();
    providing.provides = &provided;
    for (one, why) in [
        (speaking, "speaks a contract"),
        (bound, "declares bind"),
        (ported, "publishes a port"),
        (publishing, "publishes a port"),
        (providing, "provides a capability an ask is filled by"),
    ] {
        let said = wrong(&one);
        assert!(
            said.contains(&format!(
                "service jellyfin.schedule: jellyfin {why}, and a service that runs only at the \
                 times its schedule names is not there to be reached the rest of the time"
            )),
            "{why}: {said:?}"
        );
    }
}
