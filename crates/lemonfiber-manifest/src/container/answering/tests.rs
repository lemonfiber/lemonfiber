use std::collections::BTreeMap;

use super::{at_port, is_anywhere, strays, written};
use crate::container::tests::{plain, wrong};
use crate::container::{Constant, Container, Reached, RecordedWith, Setting, Value};

/// The addresses a service answers at, `default` where the operator names none.
fn marked(default: &str) -> Setting {
    Setting {
        setting: "jellyfin:allowed-hosts".to_owned(),
        default: Constant::Text(default.to_owned()),
        recorded_with: None,
        was: None,
        needs: crate::container::choices::Needs::new(),
        one_of: None,
        description: None,
        reached_at: true,
    }
}

/// An environment holding each of `settings`, named in order.
fn env(settings: Vec<Setting>) -> BTreeMap<String, Value> {
    ["A", "B"]
        .into_iter()
        .map(str::to_owned)
        .zip(settings.into_iter().map(Value::Setting))
        .collect()
}

#[test]
fn a_host_name_or_an_ip_address_is_an_address_with_or_without_a_port() {
    for entry in [
        "home.example.org",
        "my-mac.local:3000",
        "192.0.2.7",
        "192.0.2.7:3000",
        "2001:db8::7",
        "[2001:db8::7]",
        "[2001:db8::7]:3000",
        "",
        " a , b:1 ",
    ] {
        assert_eq!(strays(entry), Vec::<String>::new(), "{entry}");
    }
}

#[test]
fn anything_else_is_named() {
    for entry in [
        "http://home.example.org",
        "home.example.org/",
        "*.example.org",
        "a b",
        "home:port",
        "home:",
        "home:0",
        "home:+80",
        "home:70000",
        "-home",
        "home-",
        "home..org",
        "[192.0.2.7]:80",
        "[2001:db8::7",
        "[2001:db8::7]3000",
        "[2001:db8::7]:",
    ] {
        assert_eq!(strays(entry), [entry], "{entry}");
    }
    assert_eq!(strays("a,*,b/"), ["*", "b/"]);
}

#[test]
fn only_a_star_alone_is_any_address() {
    assert!(is_anywhere(" * "));
    assert!(!is_anywhere("*,home"));
    assert_eq!(strays("*"), Vec::<String>::new());
}

#[test]
fn each_address_is_written_once_and_as_a_browser_asks_for_it() {
    let reached = ["localhost:3000".to_owned(), "My-Mac.local:3000".to_owned()];
    assert_eq!(
        written(&reached, "Home.example.org, my-mac.local:3000,b/"),
        "localhost:3000,my-mac.local:3000,home.example.org"
    );
    assert_eq!(written(&reached, ""), "localhost:3000,my-mac.local:3000");
    assert_eq!(written(&reached, " * "), "*");
}

#[test]
fn a_star_among_the_addresses_reached_is_never_written() {
    assert_eq!(written(&["*".to_owned()], "a"), "a");
}

#[test]
fn an_ipv6_address_stands_in_brackets_before_a_port() {
    assert_eq!(at_port("2001:db8::7", 80), "[2001:db8::7]:80");
    assert_eq!(at_port("192.0.2.7", 80), "192.0.2.7:80");
    assert_eq!(at_port("home", 80), "home:80");
}

#[test]
fn a_service_the_household_reaches_may_mark_one_variable() {
    let env = env(vec![marked("home.example.org,192.0.2.7:3000")]);
    assert_eq!(wrong(&plain(&env)), Vec::<String>::new());
}

#[test]
fn a_manifest_may_not_have_its_service_answer_at_any_address() {
    for (default, named) in [("*", "*"), ("home,*", "*"), ("http://home", "http://home")] {
        let env = env(vec![marked(default)]);
        assert_eq!(
            wrong(&plain(&env)),
            [format!(
                "service jellyfin.env.A: defaults to {named}, and a manifest may name only host \
                 names and IP addresses, each with or without a port"
            )]
        );
    }
}

#[test]
fn a_service_the_household_does_not_reach_marks_none() {
    let env = env(vec![marked("")]);
    let said = [
        "service jellyfin.env.A: holds the addresses the service answers at, and the household \
         does not reach the service",
    ];
    assert_eq!(
        wrong(&Container {
            port: None,
            ..plain(&env)
        }),
        said
    );
    assert_eq!(
        wrong(&Container {
            reached: Reached {
                loopback: true,
                ..Reached::default()
            },
            ..plain(&env)
        }),
        said
    );
}

#[test]
fn a_second_marked_variable_is_refused() {
    let env = env(vec![marked(""), marked("")]);
    assert_eq!(
        wrong(&plain(&env)),
        [
            "service jellyfin.env.B: holds the addresses the service answers at, which another of \
          its variables holds"
        ]
    );
}

#[test]
fn a_marked_setting_declares_no_choice_need_or_stand_in() {
    let mut chosen = marked("");
    chosen.one_of = Some(vec![crate::container::choices::Choice::Always(
        Constant::Text(String::new()),
    )]);
    let mut stood_in = marked("");
    stood_in.recorded_with = Some(RecordedWith::Constant(Constant::Text("home".to_owned())));
    for setting in [chosen, stood_in] {
        let env = env(vec![setting]);
        assert!(
            wrong(&plain(&env)).iter().any(|said| said
                == "service jellyfin.env.A: holds the addresses the service answers at, and may \
                    declare no one_of, needs or recorded_with beside reached_at"),
            "{:?}",
            wrong(&plain(&env))
        );
    }
}

#[test]
fn the_mark_is_written_true_or_not_at_all() {
    let read = |mark: &str| {
        serde_json::from_str::<Setting>(&format!(
            r#"{{"setting":"jellyfin:allowed-hosts","default":""{mark}}}"#
        ))
    };
    assert!(read(r#","reached_at":true"#).is_ok_and(|setting| setting.reached_at));
    assert!(read("").is_ok_and(|setting| !setting.reached_at));
    assert!(read(r#","reached_at":false"#).is_err_and(|refused| {
        refused
            .to_string()
            .contains("reached_at takes no value but true")
    }));
    assert!(read(r#","reached_at":"yes""#).is_err());
}
