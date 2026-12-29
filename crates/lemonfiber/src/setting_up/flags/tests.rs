use std::path::{Path, PathBuf};

use lemonfiber_core::app::setup::Asking;
use lemonfiber_core::model::StorageFinding;

use crate::setting_up::{CredentialChoice, Prompt, ProviderEntry};
use lemonfiber_core::config::Protocols;

use lemonfiber_core::error::Problem;
use lemonfiber_core::ports::service::IndexerProtocol;
use lemonfiber_core::prerequisites::PrerequisiteMap;
use lemonfiber_core::validate::{refused, Credential, Validation};
use lemonfiber_core::wizard::{Library, Step};

use lemonfiber_core::platform::Environment;
use lemonfiber_core::wizard::Wizard;

use super::{parse_ids, Flags, RawSetup, SetupFlags};

/// A fresh wizard, as a first run on a Mac begins one.
fn wizard() -> Wizard {
    Wizard::new(Environment::MacOs)
}

/// The refusal of an indexer key whose test came to `outcome`.
fn refusal(outcome: &Validation) -> Problem {
    let indexer = Credential::Indexer {
        url: "http://indexer.test".to_owned(),
        key: "the-key".to_owned(),
    };
    let Some(refusal) = refused(&indexer, outcome) else {
        unreachable!("a test that did not prove the key refuses it")
    };
    refusal
}

/// Raw flags with nothing set, for a test to fill only what it means to.
fn raw() -> RawSetup {
    RawSetup::default()
}

/// A fully-flagged, workable run.
fn workable() -> RawSetup {
    RawSetup {
        yes: true,
        protocols: Some("both".to_owned()),
        data_location: Some("/srv/media".into()),
        library: Some("docker".to_owned()),
        household: Some(true),
        autostart: Some(false),
        ..raw()
    }
}

#[test]
fn a_flag_run_answers_from_what_it_was_given() {
    // The very same walk drives this as drives the terminal, so a flag run and
    // an interactive one cannot answer differently.
    // Everything a non-interactive run can be told, so each answer comes from
    // a flag rather than from a default.
    let given = RawSetup {
        indexer_url: Some("http://indexer.test".to_owned()),
        indexer_key: Some("the-key".to_owned()),
        indexer_protocol: Some("Torrents".to_owned()),
        usenet_host: Some("news.test".to_owned()),
        usenet_user: Some("me".to_owned()),
        usenet_pass: Some("secret".to_owned()),
        service_user: Some("1000:1000".to_owned()),
        autostart: Some(true),
        watch: Some(true),
        ..workable()
    };
    let flags = SetupFlags::parse(given).unwrap_or(SetupFlags::none());
    let prompt = Flags::new(flags, PathBuf::from("/elsewhere"));
    assert_eq!(
        prompt.protocols(),
        Protocols {
            usenet: true,
            torrent: true
        }
    );
    // Named, so the flag wins over the default this was built with.
    assert_eq!(prompt.data_location(), PathBuf::from("/srv/media"));
    assert_eq!(
        prompt.credential(),
        Some(("http://indexer.test".to_owned(), "the-key".to_owned()))
    );
    assert_eq!(prompt.indexer_protocol(), Some(IndexerProtocol::Torrent));
    assert!(prompt.usenet_provider().is_some());
    assert_eq!(prompt.service_user(), Some((1000, 1000)));
    assert!(matches!(prompt.library(), Library::Docker));
    assert!(prompt.household());
    assert!(prompt.autostart());
    assert!(prompt.watch());
    // Consent given up front is what stands in for a person confirming.
    assert!(prompt.confirm(&[]));
    assert!(prompt.storage_warning(
        Path::new("/data"),
        &StorageFinding::CopyOnly { limitation: None }
    ));
    assert!(matches!(
        prompt.credential_refused(&refusal(&Validation::Rejected {
            detail: "401".to_owned()
        })),
        CredentialChoice::Stop
    ));
    // The interactive courtesies are nothing at all without a person.
    prompt.prerequisites(&PrerequisiteMap::of(Protocols::both()));
    prompt.hardlinks(Path::new("/data"), None);
    prompt.credential_valid("Prowlarr");
    prompt.credential_limited("rate-limited");
}

#[test]
fn a_flag_run_without_consent_keeps_nothing_it_could_not_prove() {
    let prompt = Flags::new(SetupFlags::none(), PathBuf::from("/srv/media"));
    assert!(matches!(
        prompt.credential_refused(&refusal(&Validation::Unreachable {
            detail: "no answer".to_owned()
        })),
        CredentialChoice::Stop
    ));
    assert!(!prompt.storage_warning(
        Path::new("/srv/media"),
        &StorageFinding::Untested {
            reason: "absent".to_owned()
        }
    ));
    assert!(!prompt.confirm(&[]));
    // What was not given falls back to the same defaults the terminal offers.
    assert_eq!(prompt.data_location(), PathBuf::from("/srv/media"));
    assert_eq!(prompt.credential(), None);
    assert_eq!(prompt.usenet_provider(), None);
    assert_eq!(prompt.service_user(), None);
    assert!(!prompt.household());
    assert!(!prompt.autostart());
    assert!(!prompt.watch());
    assert!(matches!(prompt.library(), Library::Docker));
    assert_eq!(
        prompt.protocols(),
        Protocols {
            usenet: true,
            torrent: true
        }
    );
}

#[test]
fn each_library_choice_can_be_named_on_the_command_line() {
    for (given, expected) in [
        ("docker", Library::Docker),
        ("native", Library::Native),
        ("NONE", Library::None),
    ] {
        let flags = SetupFlags::parse(RawSetup {
            library: Some(given.to_owned()),
            ..raw()
        });
        let chosen = flags.ok().and_then(|flags| flags.library);
        assert_eq!(
            format!("{chosen:?}"),
            format!("{:?}", Some(expected)),
            "--library {given}"
        );
    }
}

#[test]
fn each_way_of_fetching_content_can_be_named_on_the_command_line() {
    for (given, usenet, torrent) in [
        ("both", true, true),
        ("usenet", true, false),
        ("torrent", false, true),
        ("TORRENTS", false, true),
        ("none", false, false),
        ("neither", false, false),
    ] {
        let flags = SetupFlags::parse(RawSetup {
            protocols: Some(given.to_owned()),
            ..raw()
        });
        assert_eq!(
            flags.ok().and_then(|flags| flags.protocols),
            Some(Protocols { usenet, torrent }),
            "--protocols {given}"
        );
    }
}

#[test]
fn a_choice_the_command_line_does_not_offer_names_what_it_expected() {
    // The message has to say what would have worked, or the operator is left
    // guessing at a vocabulary nothing shows them.
    let protocols = SetupFlags::parse(RawSetup {
        protocols: Some("carrier pigeon".to_owned()),
        ..raw()
    });
    assert!(protocols
        .err()
        .is_some_and(|message| message.contains("both, usenet, torrent or none")));
    let library = SetupFlags::parse(RawSetup {
        library: Some("plex".to_owned()),
        ..raw()
    });
    assert!(library
        .err()
        .is_some_and(|message| message.contains("docker, native or none")));
    let indexer = SetupFlags::parse(RawSetup {
        indexer_protocol: Some("newznab".to_owned()),
        ..raw()
    });
    assert!(indexer
        .err()
        .is_some_and(|message| message.contains("usenet or torrent, not `newznab`")));
}

#[test]
fn an_indexer_on_a_run_over_both_needs_the_protocol_it_serves_named() {
    assert_eq!(
        SetupFlags::none().flag_for(Step::IndexerProtocol),
        Some("--indexer-protocol <usenet|torrent>")
    );
    let named = SetupFlags::parse(RawSetup {
        indexer_protocol: Some("usenet".to_owned()),
        ..raw()
    })
    .unwrap_or(SetupFlags::none());
    assert_eq!(named.flag_for(Step::IndexerProtocol), None);
}

#[test]
fn a_container_user_that_is_not_a_pair_names_what_was_expected() {
    let flags = SetupFlags::parse(RawSetup {
        service_user: Some("me".to_owned()),
        ..raw()
    });
    assert!(flags
        .err()
        .is_some_and(|message| message.contains("must be UID:GID")));
}

#[test]
fn a_step_that_is_no_question_asks_for_no_flag() {
    // Only a question can be answered by a flag; the rest of the walk is work,
    // and naming a flag for it would be nonsense.
    assert_eq!(SetupFlags::none().flag_for(Step::Welcome), None);
}

#[test]
fn a_container_user_is_read_as_a_pair_and_nothing_else() {
    assert_eq!(parse_ids("1000:1000"), Some((1000, 1000)));
    assert_eq!(parse_ids("1000"), None);
    assert_eq!(parse_ids("x:y"), None);
}

#[test]
fn a_fresh_non_interactive_run_names_every_flag_it_needs() {
    let missing = SetupFlags::none().missing(&wizard().unanswered());
    for expected in [
        "--protocols",
        "--data-location",
        "--library",
        "--household",
        "--yes",
    ] {
        assert!(
            missing.iter().any(|flag| flag.contains(expected)),
            "{expected} should be named as needed, got {missing:?}"
        );
    }
}

#[test]
fn a_fully_flagged_run_needs_nothing_more() {
    let flags = SetupFlags::parse(workable())
        .ok()
        .unwrap_or_else(SetupFlags::none);
    assert!(
        flags.missing(&wizard().unanswered()).is_empty(),
        "every required flag is present, so none is named"
    );
}

#[test]
fn an_indexer_and_container_user_are_optional_not_required() {
    // Neither an indexer nor a container user is named as missing: an unset
    // indexer is a supported end, and the container user falls to the image
    // default, so a run without them is complete.
    let flags = SetupFlags::parse(workable())
        .ok()
        .unwrap_or(SetupFlags::none());
    // Compared whole rather than searched: a workable run is missing nothing at
    // all, and a search over an empty list proves nothing about either one.
    assert_eq!(flags.missing(&wizard().unanswered()), Vec::<&str>::new());
}

#[test]
fn malformed_flag_values_are_rejected_with_a_named_reason() {
    let bad_protocol = RawSetup {
        protocols: Some("bogus".to_owned()),
        ..raw()
    };
    assert!(SetupFlags::parse(bad_protocol).is_err());

    // Half an indexer is refused: both parts or neither.
    let half_indexer = RawSetup {
        indexer_url: Some("http://idx".to_owned()),
        ..raw()
    };
    assert!(SetupFlags::parse(half_indexer).is_err());

    // Half a provider is refused too: host with no login.
    let half_provider = RawSetup {
        usenet_host: Some("news.test".to_owned()),
        ..raw()
    };
    assert!(SetupFlags::parse(half_provider).is_err());
}

#[test]
fn a_complete_provider_flag_set_is_offered_to_the_wizard() {
    let complete = RawSetup {
        usenet_host: Some("news.test".to_owned()),
        usenet_user: Some("person".to_owned()),
        usenet_pass: Some("secret".to_owned()),
        ..raw()
    };
    let flags = SetupFlags::parse(complete)
        .ok()
        .unwrap_or_else(SetupFlags::none);
    // The flag run answers the provider question from the flags, defaulting the
    // port to the TLS standard and TLS to on.
    let entry = Flags::new(flags, PathBuf::from("/tmp")).usenet_provider();
    assert!(matches!(
        entry,
        Some(ProviderEntry { host, port, tls, .. }) if host == "news.test" && port == 563 && tls
    ));
}

#[test]
fn each_notification_appetite_can_be_named_on_the_command_line() {
    use lemonfiber_core::alert::Appetite;
    for (given, expected) in [
        ("problems", Appetite::ProblemsOnly),
        ("completions", Appetite::WithCompletions),
        ("EVERYTHING", Appetite::Everything),
    ] {
        // Through the parse an operator's command line actually takes, so the
        // flag is proven wired and not merely parseable.
        let raw = RawSetup {
            notifications: Some(given.to_owned()),
            ..raw()
        };
        let prompt = SetupFlags::parse(raw).map(|flags| Flags::new(flags, PathBuf::new()));
        assert_eq!(
            prompt.map(|prompt| prompt.notifications()),
            Ok(expected),
            "{given}"
        );
    }
    // And a word that is none of them says which ones it expected, rather than
    // quietly falling back to a preset the operator did not ask for.
    let bad = RawSetup {
        notifications: Some("loudly".to_owned()),
        ..raw()
    };
    let refused = SetupFlags::parse(bad).err().unwrap_or_default();
    assert!(
        refused.contains("problems, completions or everything"),
        "{refused}"
    );
}

#[test]
fn the_guards_questions_are_answered_from_the_vpn_flags_alone() {
    let flags = SetupFlags::parse(RawSetup {
        vpn_settings: vec!["guard:vpn-type=openvpn".to_owned()],
        vpn_secrets: vec!["guard:openvpn-user=someone".to_owned()],
        ..raw()
    });
    let Ok(flags) = flags else {
        unreachable!("the flags parse");
    };
    let prompt = Flags::new(flags, PathBuf::from("/srv"));

    let asked = |asking: &Asking<'_>| prompt.guard(asking);

    assert_eq!(
        asked(&Asking::Choice {
            setting: "guard:vpn-type",
            offered: Vec::new(),
            default: None,
            description: None,
            meanings: Vec::new(),
        }),
        Some("openvpn".to_owned())
    );
    assert_eq!(
        asked(&Asking::Value {
            setting: "guard:account",
            description: None,
        }),
        None
    );
    assert_eq!(
        asked(&Asking::Secret {
            secret: "guard:openvpn-user",
            why: "Signs in",
        }),
        Some("someone".to_owned())
    );
}

#[test]
fn a_vpn_flag_that_is_not_name_equals_value_is_refused_without_saying_a_secret() {
    let setting = SetupFlags::parse(RawSetup {
        vpn_settings: vec!["guard:vpn-type".to_owned()],
        ..raw()
    });
    let secret = SetupFlags::parse(RawSetup {
        vpn_secrets: vec!["=a-key-nobody-reads".to_owned()],
        ..raw()
    });

    assert!(setting.is_err_and(|why| why.contains("guard:vpn-type")));
    assert!(secret.is_err_and(|why| why.contains("--vpn-secret") && !why.contains("a-key")));
}

#[test]
fn the_house_s_locale_is_the_flag_s_or_the_proposal_and_its_zone_the_proposal() {
    let proposed = lemonfiber_core::wizard::House {
        zone: lemonfiber_core::zone::Zone::proposed(Some("Asia/Tokyo")),
        locale: lemonfiber_core::locale::Locale::proposed(Some("ja_JP.UTF-8")),
    };
    let unflagged = Flags::new(
        SetupFlags::parse(workable()).unwrap_or(SetupFlags::none()),
        PathBuf::from("/elsewhere"),
    );
    assert_eq!(unflagged.house(&proposed), proposed);
    let flagged = Flags::new(
        SetupFlags::parse(RawSetup {
            locale: Some("nl-NL".to_owned()),
            ..workable()
        })
        .unwrap_or(SetupFlags::none()),
        PathBuf::from("/elsewhere"),
    );
    let house = flagged.house(&proposed);
    assert_eq!(house.locale.as_str(), "nl-NL");
    assert_eq!(house.zone, proposed.zone);
    assert!(SetupFlags::parse(RawSetup {
        locale: Some("nl_NL".to_owned()),
        ..workable()
    })
    .err()
    .is_some_and(|why| why.starts_with("--locale: LEMONFIBER_LOCALE is the house's language")));
}

/// A flag for what this machine is asked to keep running is never required: one not given
/// reads as a no, and is said to where its question was still open.
#[test]
fn what_this_machine_keeps_running_is_a_no_where_no_flag_says_otherwise() {
    let both = [Step::Autostart, Step::Watch];
    assert!(SetupFlags::none()
        .missing(&both)
        .iter()
        .all(|flag| *flag == "--yes"));
    assert_eq!(
        SetupFlags::none().read_as_no(&both),
        ["--autostart", "--watch"]
    );
    assert_eq!(
        SetupFlags::none().read_as_no(&[Step::Watch]),
        ["--watch"],
        "an answer given before is not taken back"
    );
    let given = SetupFlags::parse(RawSetup {
        watch: Some(false),
        ..raw()
    })
    .unwrap_or(SetupFlags::none());
    assert_eq!(given.read_as_no(&both), ["--autostart"]);
}
