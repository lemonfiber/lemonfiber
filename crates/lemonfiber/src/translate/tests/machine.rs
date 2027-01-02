//! Diagnoses, removals, credentials and what is already here, as commands.

use super::*;
use crate::translate::forgetting;
use lemonfiber_core::app::Diagnosing;

/// The start a login makes is asked for by the same word as the other two, and
/// takes no forms.
///
/// It is the third thing this machine can be asked to keep, and the one where the
/// asking *is* the answer to the autostart question — so an operator who types it
/// and gets a guard, or gets nothing, has had a decision about every login taken
/// for them by a translation. Which forms come back is the boot record's business
/// and never the command line's: a start pinned here would be pinned at install
/// time and stale by the next form the operator ran.
#[test]
fn the_start_that_runs_at_a_login_is_asked_for_by_name_and_takes_no_forms() {
    assert_eq!(
        hosting(Some(HostingCommand::Install {
            what: Kept::Boot,
            forms: Vec::new(),
        })),
        Command::Hosting(Keeping::Install {
            what: Hostable::Boot,
            forms: Vec::new(),
        })
    );
    assert_eq!(
        hosting(Some(HostingCommand::Remove {
            what: Taken::Kept(Kept::Boot)
        })),
        Command::Hosting(Keeping::Remove {
            what: Hostable::Boot
        })
    );
}

/// Naming no category at all asks for the whole suite rather than for nothing.
#[test]
fn naming_no_category_asks_for_the_whole_suite() {
    assert_eq!(narrowed(None), Ok(Narrowing::Suite));
}

/// A check inside a category is narrowed to that check, under the name given.
#[test]
fn a_check_inside_a_category_is_narrowed_to_that_check() {
    assert_eq!(
        narrowed(Some("storage.space")),
        Ok(Narrowing::Check("storage.space".to_owned()))
    );
}

/// A name that is neither a category nor a check inside one is a usage error, so
/// that a mistyped narrowing is corrected rather than quietly running everything.
#[test]
fn a_name_that_is_neither_a_category_nor_a_check_is_a_usage_error() {
    assert_eq!(narrowed(Some("nonsense")), Err(USAGE));
}

/// A preset this build offers reaches the command; one it does not is a usage
/// error naming the ones there are, rather than a quiet fall back to the default
/// that would leave the operator believing they had changed something.
#[test]
fn a_notification_preset_is_taken_by_name_and_refused_by_name() {
    assert_eq!(
        alerts(AlertCommand::Show),
        Ok(Command::Alerts(AlertAction::Show))
    );
    assert_eq!(
        alerts(AlertCommand::Set {
            preset: "everything".to_owned(),
        }),
        Ok(Command::Alerts(AlertAction::Set(Appetite::Everything)))
    );
    assert_eq!(
        alerts(AlertCommand::Set {
            preset: "with-completions".to_owned(),
        }),
        Ok(Command::Alerts(AlertAction::Set(Appetite::WithCompletions)))
    );
    assert_eq!(
        alerts(AlertCommand::Set {
            preset: "loud".to_owned(),
        }),
        Err(USAGE)
    );
}

/// What a diagnosis was narrowed to reaches the command alongside what it was
/// asked to accept and whether it may disrupt.
#[test]
fn a_diagnosis_carries_what_it_was_narrowed_to() {
    assert_eq!(
        diagnosing(Some("storage.space"), true, Some("STORAGE-1".to_owned())),
        Ok(Command::Doctor(Diagnosing {
            narrowing: Narrowing::Check("storage.space".to_owned()),
            disruptive: true,
            by_hand: true,
            accept: Some("STORAGE-1".to_owned()),
        }))
    );
}

/// A removal as the command line accepted it.
fn removing_asked(
    tier: lemonfiber::cli::RawRemoval,
    agreed: Option<&str>,
    wait: bool,
) -> lemonfiber::cli::RawRemoving {
    lemonfiber::cli::RawRemoving {
        tier,
        confirm: true,
        agreed: agreed.map(str::to_owned),
        wait,
        leave_volumes: false,
    }
}

/// Each of the four words reaches the removal it names, and nothing else.
///
/// Compared whole rather than field by field: what this is about is that one
/// word becomes one command, and a comparison that read only the removal out of
/// it would pass on a translation that had dropped everything else.
#[test]
fn each_word_reaches_the_removal_it_names() {
    use lemonfiber::cli::RawRemoval;
    use lemonfiber_core::app::Removing;
    use lemonfiber_core::uninstall::Tier;

    let pairs = [
        (RawRemoval::Stop, Tier::Stop),
        (RawRemoval::Services, Tier::Services),
        (RawRemoval::Configuration, Tier::Configuration),
        (RawRemoval::Media, Tier::Media),
    ];
    for (written, meant) in pairs {
        assert_eq!(
            super::super::removing(removing_asked(written, None, false)),
            Command::Uninstall(Removing::surveying(meant).confirmed(true)),
            "{written:?}"
        );
    }
}

/// Nothing typed is nothing agreed to: a flag given empty is an answer to no
/// listing, and carrying it would be a name the core goes and fails to match.
#[test]
fn an_empty_answer_to_a_listing_is_dropped_rather_than_carried() {
    use lemonfiber::cli::RawRemoval;
    use lemonfiber_core::app::Removing;
    use lemonfiber_core::uninstall::Tier;

    let media = || Removing::surveying(Tier::Media).confirmed(true);

    assert_eq!(
        super::super::removing(removing_asked(RawRemoval::Media, Some("  "), false)),
        Command::Uninstall(media())
    );
    assert_eq!(
        super::super::removing(removing_asked(RawRemoval::Media, Some("deadbeef"), false)),
        Command::Uninstall(media().agreeing(Some("deadbeef".to_owned())))
    );
}

/// The wait is carried as the word the core knows it by rather than as a flag.
#[test]
fn asking_a_removal_to_wait_reaches_it_as_a_wait() {
    use lemonfiber::cli::RawRemoval;
    use lemonfiber_core::app::Removing;
    use lemonfiber_core::uninstall::Tier;

    let stopping = || Removing::surveying(Tier::Stop).confirmed(true);

    assert_eq!(
        super::super::removing(removing_asked(RawRemoval::Stop, None, true)),
        Command::Uninstall(stopping().waiting(Waiting::ForTheDownloads))
    );
    assert_eq!(
        super::super::removing(removing_asked(RawRemoval::Stop, None, false)),
        Command::Uninstall(stopping())
    );
}

/// Naming nothing is the reading, which is what people type.
#[test]
fn a_credentials_command_with_no_flags_is_the_reading() {
    assert_eq!(
        credentials(RawCredentials {
            reveal: None,
            rotate: None,
            confirm: false,
            offer: None,
            grant: None,
        }),
        Command::Credentials(Asking::Read)
    );
}

/// Naming one to reveal is an act on that credential, and the confirmation the
/// operator gave belongs to it rather than to the reading beside it.
///
/// Carried through rather than acted on here: what an unconfirmed reveal answers
/// with is a warning written where the value would otherwise be, which is the
/// core's to say and not this translation's.
#[test]
fn a_reveal_carries_the_name_and_whether_it_was_confirmed() {
    assert_eq!(
        credentials(RawCredentials {
            reveal: Some("Indexer API key".to_owned()),
            rotate: None,
            confirm: true,
            offer: None,
            grant: None,
        }),
        Command::Credentials(Asking::Reveal {
            credential: "Indexer API key".to_owned(),
            confirmed: true,
        })
    );

    // A reveal wins over a rotation named in the same breath, and an unconfirmed
    // one still reaches the core, which is where the warning is written.
    assert_eq!(
        credentials(RawCredentials {
            reveal: Some("Indexer API key".to_owned()),
            rotate: Some("Sonarr API key".to_owned()),
            confirm: false,
            offer: None,
            grant: None,
        }),
        Command::Credentials(Asking::Reveal {
            credential: "Indexer API key".to_owned(),
            confirmed: false,
        })
    );
}

#[test]
fn a_rotation_carries_the_name_and_the_offer_it_answers() {
    assert_eq!(
        credentials(RawCredentials {
            reveal: None,
            rotate: Some("Indexer API key".to_owned()),
            confirm: false,
            offer: None,
            grant: None,
        }),
        Command::Credentials(Asking::Rotate {
            credential: "Indexer API key".to_owned(),
            agreement: None,
        })
    );
    assert_eq!(
        credentials(RawCredentials {
            reveal: None,
            rotate: Some("internal-certificate".to_owned()),
            confirm: false,
            offer: Some("1a2b3c4d".to_owned()),
            grant: None,
        }),
        Command::Credentials(Asking::Rotate {
            credential: "internal-certificate".to_owned(),
            agreement: Some("1a2b3c4d".to_owned()),
        })
    );
}

#[test]
fn a_revoke_carries_the_plugin_the_credential_and_the_offer_it_answers() {
    assert_eq!(
        credentials(RawCredentials {
            reveal: None,
            rotate: None,
            confirm: false,
            offer: None,
            grant: Some(lemonfiber::cli::Granting::Revoke {
                plugin: "comics".to_owned(),
                credential: "SONARR_API_KEY".to_owned(),
                offer: Some("1a2b3c4d".to_owned()),
            }),
        }),
        Command::Credentials(Asking::Revoke {
            plugin: "comics".to_owned(),
            credential: "SONARR_API_KEY".to_owned(),
            agreement: Some("1a2b3c4d".to_owned()),
        })
    );
}

#[test]
fn a_grant_carries_the_plugin_the_credential_and_the_offer_it_answers() {
    assert_eq!(
        credentials(RawCredentials {
            reveal: None,
            rotate: None,
            confirm: false,
            offer: None,
            grant: Some(lemonfiber::cli::Granting::Grant {
                plugin: "comics".to_owned(),
                credential: "SONARR_API_KEY".to_owned(),
                offer: Some("1a2b3c4d".to_owned()),
            }),
        }),
        Command::Credentials(Asking::Grant {
            plugin: "comics".to_owned(),
            credential: "SONARR_API_KEY".to_owned(),
            agreement: Some("1a2b3c4d".to_owned()),
        })
    );
}

/// Typing `migrate` to see what is here must not have taken over the stack.
#[test]
fn naming_nothing_surveys_and_changes_none_of_it() {
    assert_eq!(
        super::super::migrating(None),
        lemonfiber_core::app::MigrateAction::Survey
    );
}

/// Carrying records across carries its confirmation through the same way.
#[test]
fn carrying_records_across_carries_its_confirmation_through() {
    let asked = lemonfiber::cli::MigrateCommand::Import { confirm: true };
    assert_eq!(
        super::super::migrating(Some(&asked)),
        lemonfiber_core::app::MigrateAction::Act {
            mode: lemonfiber_core::migration::mode::Mode::Import,
            confirmed: true,
        }
    );
}

/// Standing in place of it carries the offer answered, and asked with none it only
/// reads: its yes is the name of what it would stop, never a confirmation.
#[test]
fn standing_in_place_carries_the_offer_it_answers() {
    let answered = lemonfiber::cli::MigrateCommand::Replace {
        offer: Some("5c3a1d20".to_owned()),
    };
    assert_eq!(
        super::super::migrating(Some(&answered)),
        lemonfiber_core::app::MigrateAction::Replace {
            offer: Some("5c3a1d20".to_owned()),
        }
    );
    let asked = lemonfiber::cli::MigrateCommand::Replace { offer: None };
    assert_eq!(
        super::super::migrating(Some(&asked)),
        lemonfiber_core::app::MigrateAction::Replace { offer: None }
    );
}

/// Standing beside carries its confirmation through the same way.
#[test]
fn standing_beside_carries_its_confirmation_through() {
    let asked = lemonfiber::cli::MigrateCommand::Beside { confirm: true };
    assert_eq!(
        super::super::migrating(Some(&asked)),
        lemonfiber_core::app::MigrateAction::Act {
            mode: lemonfiber_core::migration::mode::Mode::Beside,
            confirmed: true,
        }
    );
}

/// The bare word reads what this stack wires to what; the verb under it changes
/// one of those links. A command line that asked for a listing cannot become one
/// that changes a stack by being mistyped, and that is the whole reason the write
/// is a subcommand rather than a pair of flags.
#[test]
fn asking_what_is_wired_reads_and_the_verb_under_it_writes() {
    assert_eq!(super::super::wiring(None), Command::Wiring(Linking::Read));
    assert_eq!(
        super::super::wiring(Some(lemonfiber::cli::WiringCommand::Fill {
            capability: "indexer.search".to_owned(),
            service: "nzbhydra2".to_owned(),
            reason: Some("it searches more".to_owned()),
            offer: Some("1a2b3c4d-5e6f7a8b-9c0d1e2f".to_owned()),
        })),
        Command::Wiring(Linking::Fill(Filling {
            capability: "indexer.search".to_owned(),
            service: "nzbhydra2".to_owned(),
            reason: Some("it searches more".to_owned()),
            agreement: Some("1a2b3c4d-5e6f7a8b-9c0d1e2f".to_owned()),
        }))
    );
}

/// Confirming is carried through as given: it is the operator saying they have
/// backed up what the rehearsal named.
#[test]
fn adopting_carries_the_confirmation_through_as_it_was_given() {
    let asked = lemonfiber::cli::MigrateCommand::Adopt { confirm: true };
    assert_eq!(
        super::super::migrating(Some(&asked)),
        lemonfiber_core::app::MigrateAction::Act {
            mode: lemonfiber_core::migration::mode::Mode::Adopt,
            confirmed: true,
        }
    );
    let unconfirmed = lemonfiber::cli::MigrateCommand::Adopt { confirm: false };
    assert_eq!(
        super::super::migrating(Some(&unconfirmed)),
        lemonfiber_core::app::MigrateAction::Act {
            mode: lemonfiber_core::migration::mode::Mode::Adopt,
            confirmed: false,
        }
    );
}

/// Which door a word under `plugin` goes through, and the command it becomes.
fn door(read: lemonfiber::cli::PluginCommand) -> Option<Command> {
    match super::super::plugin(read) {
        Ok(super::super::Under::Dispatched(command)) => Some(command),
        Ok(super::super::Under::Published(_)) | Err(_) => None,
    }
}

/// The words about this machine become commands: the source the operator typed, the
/// offer they answer and every pair they approve are carried through untouched.
#[test]
fn the_words_about_this_machine_become_commands() {
    let consent = |agreement: Option<&str>, approved: &[&str]| plugins::Consent {
        agreement: agreement.map(str::to_owned),
        approved: approved.iter().map(|pair| (*pair).to_owned()).collect(),
        declined: Vec::new(),
        inputs: plugins::Inputs::default(),
    };
    assert_eq!(
        door(lemonfiber::cli::PluginCommand::Install {
            keys: Vec::new(),
            source: "/srv/komga".to_owned(),
            offer: Some("1a2b3c4d".to_owned()),
            approved: vec!["token@metadata.example.org".to_owned()],
            declined: vec!["SONARR_API_KEY@komga".to_owned()],
            inputs: Vec::new(),
        }),
        Some(Command::Plugins(plugins::Asked::Install {
            signers: Vec::new(),
            source: lemonfiber_core::plugin::Source::Path(std::path::PathBuf::from("/srv/komga")),
            consent: plugins::Consent {
                declined: vec!["SONARR_API_KEY@komga".to_owned()],
                ..consent(Some("1a2b3c4d"), &["token@metadata.example.org"])
            },
        }))
    );
    assert_eq!(
        door(lemonfiber::cli::PluginCommand::Installed),
        Some(Command::Plugins(plugins::Asked::Installed))
    );
    assert_eq!(
        door(lemonfiber::cli::PluginCommand::Catalogue),
        Some(Command::PluginCatalogue)
    );
    assert_eq!(
        door(lemonfiber::cli::PluginCommand::Remove {
            leave_volumes: false,
            plugin: "komga".to_owned(),
            offer: None,
        }),
        Some(Command::Plugins(plugins::Asked::Remove {
            leaves_volumes: false,
            plugin: "komga".to_owned(),
            consent: plugins::Consent::default(),
        })),
        "a removal names the plugin rather than a path, because the source may be gone"
    );
    assert_eq!(
        door(lemonfiber::cli::PluginCommand::Prove {
            plugin: "komga".to_owned(),
            offer: Some("1a2b3c4d".to_owned()),
        }),
        Some(Command::Plugins(plugins::Asked::Prove {
            plugin: "komga".to_owned(),
            consent: consent(Some("1a2b3c4d"), &[]),
        })),
        "a proof names the plugin and carries the offer it answers"
    );
    let ran = door(lemonfiber::cli::PluginCommand::Run {
        plugin: "komga".to_owned(),
        recipe: "rescan".to_owned(),
        offer: Some("1a2b3c4d".to_owned()),
        approved: vec!["token@metadata.example.org".to_owned()],
        inputs: vec![lemonfiber::cli::Given("code=1234".to_owned())],
    });
    let expected = plugins::Asked::Run {
        plugin: "komga".to_owned(),
        recipe: "rescan".to_owned(),
        consent: plugins::Consent {
            inputs: plugins::Inputs::of([("code".to_owned(), "1234".to_owned())].into()),
            ..consent(Some("1a2b3c4d"), &["token@metadata.example.org"])
        },
    };
    assert_eq!(
        ran,
        Some(Command::Plugins(expected)),
        "a run names the plugin and the recipe and carries its whole yes"
    );
    assert_eq!(
        door(lemonfiber::cli::PluginCommand::Update {
            keys: Vec::new(),
            plugin: "komga".to_owned(),
            source: Some("https://example.org/komga@v2".to_owned()),
            offer: Some("1a2b3c4d".to_owned()),
            approved: Vec::new(),
            declined: Vec::new(),
            inputs: Vec::new(),
        }),
        Some(Command::Plugins(plugins::Asked::Update {
            signers: Vec::new(),
            plugin: "komga".to_owned(),
            source: lemonfiber_core::plugin::Source::named("https://example.org/komga@v2"),
            consent: consent(Some("1a2b3c4d"), &[]),
        })),
        "an update names the plugin and any source the install takes"
    );
}

/// The command a remedy tells an operator to run, `lemonfiber plugin update` and a
/// plugin's id, is one that runs, on the version the catalogue has of it.
#[test]
fn an_update_naming_no_source_takes_the_one_the_catalogue_has() {
    use clap::Parser as _;

    let read = lemonfiber::cli::Cli::try_parse_from(["lemonfiber", "plugin", "update", "komga"]);
    let Ok(Some(lemonfiber::cli::Request::Plugin { read: asked })) = read.map(|cli| cli.command)
    else {
        unreachable!("an update by a plugin's id alone is read");
    };
    assert_eq!(
        door(asked),
        Some(Command::Plugins(plugins::Asked::Update {
            signers: Vec::new(),
            plugin: "komga".to_owned(),
            source: lemonfiber_core::plugin::Source::Name("komga".to_owned()),
            consent: plugins::Consent::default(),
        }))
    );
}

/// A value for a recipe's input is carried by its name, and one written without its `=`
/// is a usage error said without repeating it.
#[test]
fn a_value_for_a_recipe_is_carried_by_name_and_a_malformed_one_refused() {
    let install = |inputs: &[&str]| lemonfiber::cli::PluginCommand::Install {
        keys: Vec::new(),
        source: "/srv/komga".to_owned(),
        offer: None,
        approved: Vec::new(),
        declined: Vec::new(),
        inputs: inputs
            .iter()
            .map(|one| lemonfiber::cli::Given((*one).to_owned()))
            .collect(),
    };
    let carried = match door(install(&["claim=a=b", " code =x"])) {
        Some(Command::Plugins(plugins::Asked::Install { consent, .. })) => {
            consent.inputs.values().clone()
        }
        _ => std::collections::BTreeMap::new(),
    };
    assert_eq!(
        carried,
        std::collections::BTreeMap::from([
            ("claim".to_owned(), "a=b".to_owned()),
            ("code".to_owned(), "x".to_owned()),
        ])
    );
    assert!(matches!(
        super::super::plugin(install(&["claim=1", "s3cret"])),
        Err(crate::exit::USAGE)
    ));
    let update = lemonfiber::cli::PluginCommand::Update {
        keys: Vec::new(),
        plugin: "komga".to_owned(),
        source: Some("/srv/komga".to_owned()),
        offer: None,
        approved: Vec::new(),
        declined: Vec::new(),
        inputs: vec![lemonfiber::cli::Given("s3cret".to_owned())],
    };
    assert!(matches!(
        super::super::plugin(update),
        Err(crate::exit::USAGE)
    ));
}

/// The three documents this build generated are published rather than dispatched.
#[test]
fn the_documents_an_author_reads_are_not_dispatched() {
    for read in [
        Authoring::Capabilities,
        Authoring::ExtensionPoints,
        Authoring::Schema,
    ] {
        assert_eq!(door(lemonfiber::cli::PluginCommand::Authoring(read)), None);
    }
}

/// What an author asks of a plugin's own source is dispatched, carrying the path, the
/// keys and how a recording keeps what it takes.
#[test]
fn what_an_author_asks_of_a_source_is_dispatched() {
    use lemonfiber_core::app::authoring::Asked;
    use lemonfiber_core::plugin::Retaking;

    let path = std::path::PathBuf::from("/srv/komga");
    let key = std::path::PathBuf::from("/srv/signing.pem");
    let asked = [
        (
            Authoring::Claims { path: path.clone() },
            Asked::Claims { path: path.clone() },
        ),
        (
            Authoring::Conform { path: path.clone() },
            Asked::Conform { path: path.clone() },
        ),
        (
            Authoring::Provenance {
                path: path.clone(),
                keys: vec![key.clone()],
            },
            Asked::Provenance {
                path: path.clone(),
                keys: vec![key],
            },
        ),
        (
            Authoring::Record {
                path: path.clone(),
                check: true,
                adapter: Some("plugin-sonarr:pr".to_owned()),
                built: Some("first-party-live-built".to_owned()),
            },
            Asked::Record {
                path,
                taking: Retaking {
                    check: true,
                    adapter: Some("plugin-sonarr:pr".to_owned()),
                    built: Some("first-party-live-built".to_owned()),
                },
            },
        ),
    ];
    for (read, asked) in asked {
        assert_eq!(
            door(lemonfiber::cli::PluginCommand::Authoring(read)),
            Some(Command::Authoring(asked))
        );
    }
}

#[test]
fn a_pause_and_a_resume_each_reach_every_download_client() {
    use lemonfiber::cli::{DownloadsCommand, RawDownloads};
    use lemonfiber_core::bandwidth::Pausing;
    assert_eq!(
        super::super::pausing(&RawDownloads {
            action: DownloadsCommand::Pause,
            offer: None,
        }),
        Command::Downloads(lemonfiber_core::app::Downloading {
            asked: Pausing::Pause,
            offer: None,
        })
    );
    assert_eq!(
        super::super::pausing(&RawDownloads {
            action: DownloadsCommand::Resume,
            offer: Some("1a2b3c4d".to_owned()),
        }),
        Command::Downloads(lemonfiber_core::app::Downloading {
            asked: Pausing::Resume,
            offer: Some("1a2b3c4d".to_owned()),
        })
    );
}

/// A key named with `--key` is carried as the PEM its file holds, and one that cannot be
/// read is a usage error.
#[test]
fn a_key_named_is_carried_as_the_pem_its_file_holds_and_an_unreadable_one_refused() {
    let scratch = lemonfiber_fixtures::scratch::Scratch::new("translate-key");
    let held = scratch.join("komga.pem");
    let pem = "-----BEGIN PUBLIC KEY-----\nAAAA\n-----END PUBLIC KEY-----\n";
    let _ = std::fs::write(&held, pem);
    let install = |keys: Vec<std::path::PathBuf>| lemonfiber::cli::PluginCommand::Install {
        keys,
        source: "/srv/komga".to_owned(),
        offer: None,
        approved: Vec::new(),
        declined: Vec::new(),
        inputs: Vec::new(),
    };

    let carried = match door(install(vec![held])) {
        Some(Command::Plugins(plugins::Asked::Install { signers, .. })) => signers,
        _ => Vec::new(),
    };
    assert_eq!(
        carried,
        vec![lemonfiber_core::plugin::Signer::Pem {
            pem: pem.to_owned()
        }]
    );
    assert!(matches!(
        super::super::plugin(install(vec![scratch.join("absent.pem")])),
        Err(crate::exit::USAGE)
    ));
}

/// The job of a service that runs on its schedule is taken back by the name it is installed
/// under, and a word that could be no job's name is turned away with what it may be.
#[test]
fn a_job_is_taken_back_by_the_name_it_is_installed_under() {
    use clap::Parser as _;
    use lemonfiber::cli::{Cli, Request};

    let asked = |word: &str| {
        let line = ["lemonfiber", "hosting", "remove", word];
        match Cli::try_parse_from(line).map(|cli| cli.command) {
            Ok(Some(Request::Hosting { action })) => Ok(hosting(action)),
            Ok(other) => unreachable!("{word} is read as {other:?}"),
            Err(refused) => Err(refused.to_string()),
        }
    };
    assert_eq!(
        asked("run-recyclarr"),
        Ok(Command::Hosting(Keeping::RemoveRun {
            service: "recyclarr".to_owned()
        }))
    );
    assert_eq!(
        asked("boot"),
        Ok(Command::Hosting(Keeping::Remove {
            what: Hostable::Boot
        }))
    );
    for word in ["run-", "run-../../notes", "recyclarr"] {
        assert!(
            asked(word).is_err_and(|said| said.contains("watch, expiring, upkeep, boot")),
            "{word}"
        );
    }
}

/// The listing agreed to is carried as it was named, and one left empty names none.
#[test]
fn a_removal_of_everything_carries_the_listing_it_is_agreed_to() {
    let asked = |unseen: Option<&str>| forgetting(true, unseen.map(str::to_owned));
    let carried = |unseen: Option<&str>| Command::Forget {
        confirm: true,
        unseen: unseen.map(str::to_owned),
    };
    assert_eq!(asked(Some("0f0f0f0f")), carried(Some("0f0f0f0f")));
    assert_eq!(asked(Some("  ")), carried(None));
    assert_eq!(asked(None), carried(None));
}
