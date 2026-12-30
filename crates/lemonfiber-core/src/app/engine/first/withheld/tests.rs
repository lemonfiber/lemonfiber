use super::{first_start, held as held_by, longest_first, text, unquoted, wiring};
use crate::model::{FirstStart, Unchecked, Unclaimed, Unstopped};
use crate::plugin::{FailingAsDeclared, Proving, Verdict};
use crate::seed::{Severity, State, Wiring};
use crate::test_support::Holds as _;

/// A value the store holds, and a longer one that begins with it.
fn held() -> Vec<String> {
    let short = ["kept", "for", "the"].concat();
    let long = format!("{short}-claim-and-more");
    longest_first(vec![short, long, "abc".to_owned()])
}

#[test]
fn a_held_value_inside_a_longer_one_leaves_nothing_of_the_longer_one() {
    let held = held();
    let long = held.first().cloned().unwrap_or_default();
    assert_eq!(held.len(), 2, "{held:?}");
    assert!(long.ends_with("-claim-and-more"));

    let said = text(
        Some(&held),
        &format!("signed in as {long}, then as keptforthe"),
    );

    assert_eq!(said, "signed in as <withheld>, then as <withheld>");
}

#[test]
fn every_word_of_a_wiring_has_each_held_value_withheld() {
    let held = held();
    let long = held.first().cloned().unwrap_or_default();
    let mut claimed = Wiring::settled(
        format!("{long} claimed"),
        State::Failed {
            detail: format!("refused {long}"),
        },
    );
    claimed.escalate(format!("open to {long}"), format!("reset {long}"));

    let said = wiring(Some(&held), claimed);

    let words = serde_json::to_string(&said).unwrap_or_default();
    assert!(!words.is_empty());
    assert!(
        !words.contains("keptforthe"),
        "a held value was left in a wiring"
    );
    assert_eq!(said.connection, "<withheld> claimed");
    assert_eq!(
        said.state,
        State::Failed {
            detail: "refused <withheld>".to_owned()
        }
    );
    assert_eq!(
        said.severity,
        Severity::Warning {
            breakage: "open to <withheld>".to_owned(),
            remediation: "reset <withheld>".to_owned(),
        }
    );
}

#[test]
fn where_nothing_says_what_is_held_every_word_an_adapter_wrote_is_withheld_whole() {
    let mut claimed = Wiring::settled(
        "Trackarr claimed".to_owned(),
        State::Refused {
            reason: "an echo of anything".to_owned(),
        },
    );
    claimed.escalate("open to anything".to_owned(), "reset anything".to_owned());

    let said = wiring(None, claimed);

    assert_eq!(text(None, "an echo of anything"), "<withheld>");
    assert_eq!(said.connection, "Trackarr claimed");
    assert_eq!(
        said.state,
        State::Refused {
            reason: "<withheld>".to_owned()
        }
    );
    assert_eq!(
        said.severity,
        Severity::Warning {
            breakage: "<withheld>".to_owned(),
            remediation: "<withheld>".to_owned(),
        }
    );
}

#[test]
fn every_word_an_adapter_may_have_written_has_each_held_value_withheld() {
    let held = held();
    let long = held.first().cloned().unwrap_or_default();
    let states = [
        State::Failed {
            detail: format!("refused {long}"),
        },
        State::Refused {
            reason: format!("refused {long}"),
        },
        State::Skipped {
            reason: format!("refused {long}"),
        },
        State::Unmatched {
            reason: format!("refused {long}"),
        },
        State::LeftOff {
            reason: format!("refused {long}"),
        },
        State::Observed {
            reason: format!("refused {long}"),
        },
        State::Kept {
            path: format!("refused {long}"),
        },
        State::Conflicted {
            yours: Some(format!("refused {long}")),
            ours: format!("refused {long}"),
        },
        State::WouldWire {
            yours: Some(format!("refused {long}")),
            ours: None,
        },
        State::NotGranted {
            credential: format!("refused {long}"),
            cure: format!("refused {long}"),
        },
        State::Restarted {
            service: "answering".to_owned(),
            left: Some(format!("refused {long}")),
        },
        State::Wired,
    ];
    assert_eq!(states.len(), 12);

    let said: Vec<String> = states
        .into_iter()
        .map(|state| {
            wiring(
                Some(&held),
                Wiring::settled("Answering claimed".to_owned(), state),
            )
        })
        .map(|wiring| serde_json::to_string(&wiring).unwrap_or_default())
        .collect();

    assert_eq!(said.len(), 12);
    assert!(
        said.iter()
            .all(|one| !one.is_empty() && !one.contains("keptforthe")),
        "{said:?}"
    );
    assert_eq!(
        said.iter()
            .filter(|one| one.contains("refused <withheld>"))
            .count(),
        11
    );
}

#[test]
fn a_state_with_no_words_of_its_own_is_left_as_it_is() {
    let states = [
        State::Wired,
        State::Restarted {
            service: "keptforthe".to_owned(),
            left: None,
        },
        State::AlreadyWired,
        State::Drifted,
        State::Stale,
        State::Adopted,
        State::Unmanaged,
        State::WouldAdopt,
        State::TakenBack,
        State::WouldTakeBack,
    ];
    assert_eq!(states.len(), 10);

    let said: Vec<State> = states
        .iter()
        .cloned()
        .map(|state| {
            wiring(
                Some(&held()),
                Wiring::settled("Answering claimed".to_owned(), state),
            )
            .state
        })
        .collect();

    assert_eq!(said, states);
}

/// What a first start came to, with `long` in every word an adapter, an upstream or the
/// engine may have written into it.
fn written_into(long: &str) -> FirstStart {
    let proving = |came_to: Verdict| Proving {
        proof: "answering-speaks".to_owned(),
        establishes: "it speaks".to_owned(),
        of: Some("answering".to_owned()),
        asks: "GET /about".to_owned(),
        why: "it says so".to_owned(),
        came_to: Some(came_to),
    };
    let declared = |place: Option<String>| FailingAsDeclared {
        fixture: "recorded".to_owned(),
        constraint: lemonfiber_plugin::vocabulary::Constraint::Status,
        place,
        held: format!("body {long}"),
        reason: "declared".to_owned(),
    };
    FirstStart {
        claimed: vec![Wiring::settled(
            "Answering claimed".to_owned(),
            State::Failed {
                detail: format!("refused {long}"),
            },
        )],
        unclaimed: vec![Unclaimed {
            service: "answering".to_owned(),
            adapter: Some("answering-adapter".to_owned()),
            why: format!("refused {long}"),
        }],
        unchecked: vec![Unchecked {
            service: "answering".to_owned(),
            adapter: "answering-adapter".to_owned(),
            why: format!("it said {long}"),
        }],
        proved: vec![
            proving(Verdict::Failed {
                faults: vec![format!("body {long}")],
            }),
            proving(Verdict::Unproven {
                why: format!("body {long}"),
            }),
            proving(Verdict::Open {
                why: format!("body {long}"),
            }),
            proving(Verdict::FailingAsDeclared {
                declared: vec![declared(Some(format!("at {long}"))), declared(None)],
            }),
            proving(Verdict::Passed),
        ],
        stopped: vec!["answering".to_owned()],
        unstopped: vec![Unstopped {
            service: "answering".to_owned(),
            because: format!("it said {long}"),
        }],
        unasked: Some(format!("it said {long}")),
    }
}

#[test]
fn every_word_of_a_first_start_has_each_held_value_withheld() {
    let held = held();
    let long = held.first().cloned().unwrap_or_default();

    let said = first_start(Some(&held), written_into(&long));

    let words = serde_json::to_string(&said).unwrap_or_default();
    assert!(words.contains("<withheld>"), "{words}");
    assert!(
        !words.contains("keptforthe"),
        "a held value was left in a first start"
    );
    assert_eq!(said.proved.len(), 5);
    assert_eq!(said.stopped, ["answering"]);
}

#[test]
fn a_first_start_over_a_store_that_cannot_be_read_has_every_word_written_into_it_withheld_whole() {
    let dir = lemonfiber_fixtures::scratch::Scratch::new("withheld-unreadable");
    let env = dir.join(".env");
    assert!(std::fs::create_dir_all(dir.join(crate::config::paths::SECRETS)).is_ok());
    let ctx = crate::test_support::a_context()
        .settings(crate::config::Settings {
            env_file: Some(env),
            ..crate::config::Settings::default()
        })
        .build();

    let held = held_by(&ctx);
    let said = first_start(held.as_deref(), written_into("anything"));

    assert!(held.is_none());
    let words = serde_json::to_string(&said).unwrap_or_default();
    assert!(!words.contains("anything"), "{words}");
    assert_eq!(said.unasked.as_deref(), Some("<withheld>"));
    assert_eq!(
        said.unclaimed.first().map(|one| one.why.as_str()),
        Some("<withheld>")
    );
}

#[test]
fn held_values_of_one_length_are_each_kept_in_one_order_and_a_short_one_is_not() {
    let values = ["bbbb", "aaaa", "cc", "dddddd", "aaaa"]
        .map(str::to_owned)
        .to_vec();

    assert_eq!(longest_first(values), ["dddddd", "aaaa", "bbbb"]);
}

/// A machine whose store holds each of `held` for the plugin `aggregating`, one of whose
/// adapters signs in to its upstream with the secrets `admin-username` and `admin-password`;
/// installed where `installed`.
fn signing_in(name: &str, held: &[(&str, &str)], installed: bool) -> crate::app::Ctx {
    let env = crate::test_support::env_without_password(name);
    let names: Vec<String> = held
        .iter()
        .map(|(secret, _)| crate::settings::named("aggregating", secret))
        .collect();
    let keeping: Vec<crate::settings::Keeping<'_>> = names
        .iter()
        .zip(held)
        .map(|(name, (_, value))| crate::settings::Keeping {
            name,
            value,
            from: crate::settings::Source::Minted,
            at: 1,
        })
        .collect();
    assert!(crate::settings::kept(
        &env.with_file_name(crate::config::paths::SECRETS),
        &keeping,
        &lemonfiber_fixtures::ports::Chance::cycling(),
        &|_| Ok(()),
    )
    .is_ok());
    let mut ctx = crate::test_support::a_context().build();
    ctx.settings.env_file = Some(env.to_path_buf());
    let mut placed = crate::test_support::a_placed("aggregating-adapter", &[], None);
    placed.upstream = [
        ("username", "admin-username"),
        ("password", "admin-password"),
    ]
    .map(|(field, secret)| (field.to_owned(), secret.to_owned()))
    .into();
    let mut register = crate::plugin::Register::empty();
    if installed {
        assert!(register
            .record(crate::test_support::an_installed(
                "aggregating",
                vec![placed]
            ))
            .is_ok());
    }
    let kept = crate::app::plugins::kept_at(&ctx).unwrap_or_default();
    assert!(std::fs::write(kept, register.to_json().unwrap_or_default()).is_ok());
    ctx.holding(env)
}

const SENTENCE: &str = "Jellyfin's administrator password";

#[test]
fn the_name_of_an_account_lemonfiber_sets_up_cuts_no_word_and_a_glued_secret_is_withheld() {
    let secret = ["0f1e2d3c", "4b5a6978"].concat();
    let ctx = signing_in(
        "withheld-account-name",
        &[
            ("admin-username", crate::config::TORRENT_USER),
            ("admin-password", &secret),
        ],
        true,
    );

    let held = held_by(&ctx);

    assert_eq!(text(held.as_deref(), SENTENCE), SENTENCE);
    assert_eq!(
        text(
            held.as_deref(),
            &format!("GET http://admin:{secret}@host/api?apikey={secret}&x=ab{secret}cd")
        ),
        "GET http://admin:<withheld>@host/api?apikey=<withheld>&x=ab<withheld>cd"
    );
}

#[test]
fn a_username_lemonfiber_made_at_random_is_withheld() {
    let made = ["a1b2c3d4", "e5f60718"].concat();
    let ctx = signing_in("withheld-made-name", &[("admin-username", &made)], true);

    assert_eq!(held_by(&ctx), Some(vec![made]));
}

#[test]
fn an_account_s_name_held_as_a_password_or_by_nothing_installed_is_withheld() {
    let name = crate::config::TORRENT_USER;
    let password = signing_in("withheld-password", &[("admin-password", name)], true);
    let unknown = signing_in("withheld-unknown", &[("admin-username", name)], false);

    for ctx in [password, unknown] {
        assert_eq!(held_by(&ctx), Some(vec![name.to_owned()]));
    }
}

/// **No word of a first start hands a key a line a service wrote**, and what came before the
/// line stays.
#[test]
fn a_first_start_without_its_quotes_keeps_every_word_before_them() {
    let line = "a line it wrote";
    let quoting = format!("not healthy{}{line}", crate::error::QUOTED);

    let told = unquoted(written_into(&quoting));

    let words = serde_json::to_string(&told).unwrap_or_default();
    assert!(!words.contains(line), "{words}");
    assert_eq!(
        told.unclaimed.first().map(|one| one.why.as_str()),
        Some("refused not healthy")
    );
    assert_eq!(
        told.unchecked.first().map(|one| one.why.as_str()),
        Some("it said not healthy")
    );
    assert_eq!(unquoted(written_into("nothing")), written_into("nothing"));
}
