//! Installing a plugin: what is refused, and what is recorded.

use super::*;

/// The whole of the slice: what the manifest declared survives, and a later run
/// reads it back without the manifest being anywhere near.
#[tokio::test]
async fn where_a_service_keeps_its_configuration_survives_the_install_and_is_read_back() {
    let ctx = ctx("survives");
    let at = source("survives", MANIFEST);
    assert_eq!(counted(installing(&ctx, &at).await), Some(1));

    // The author's file goes, as it may the moment an install is done.
    let _ = std::fs::remove_dir_all(&at);

    let path = report(reading(&ctx).await)
        .and_then(|report| report.installed.first().cloned())
        .and_then(|one| one.services.first().cloned())
        .map(|one| one.config_path);
    assert_eq!(path.as_deref(), Some("/app/data"));
}

#[tokio::test]
async fn a_machine_with_nothing_installed_answers_with_an_empty_list() {
    let read = report(reading(&ctx("empty")).await);
    assert_eq!(read.as_ref().map(|one| one.installed.len()), Some(0));
    assert_eq!(read.map(|one| one.install.is_none()), Some(true));
}

#[tokio::test]
async fn the_install_says_what_it_recorded_and_what_it_joined() {
    let ctx = ctx("recorded");
    let shown = report(installing(&ctx, &source("recorded", MANIFEST)).await);
    let install = shown.as_ref().and_then(|one| one.install.clone());
    assert_eq!(install.as_ref().map(|one| one.recorded), Some(true));
    assert_eq!(
        install.map(|one| one.would.plugin),
        Some("kiosk".to_owned())
    );
    assert_eq!(shown.as_ref().map(|one| one.installed.len()), Some(1));
    let digest = crate::secret::render(
        ring::digest::digest(&ring::digest::SHA256, MANIFEST.as_bytes()).as_ref(),
    );
    assert_eq!(
        shown
            .as_ref()
            .and_then(|one| one.installed.first().map(|kept| kept.manifest.clone())),
        Some(digest)
    );
    let tree = lemonfiber_bundle::tree_of(&source("recorded-tree", MANIFEST), MANIFEST).ok();
    assert_eq!(
        shown.and_then(|one| one.installed.first().map(|kept| kept.tree.clone())),
        tree
    );
}

/// The gate a rehearsal exists to pass: the account is the same and the file is
/// not there afterwards.
#[tokio::test]
async fn a_rehearsed_install_says_everything_the_real_one_would_and_writes_nothing() {
    let ctx = rehearsing("rehearsed");
    let install = report(installing(&ctx, &source("rehearsed", MANIFEST)).await)
        .and_then(|one| one.install.clone());
    assert_eq!(
        install.as_ref().map(|one| one.would.plugin.clone()),
        Some("kiosk".to_owned())
    );
    assert_eq!(install.map(|one| one.recorded), Some(false));
    assert!(!record_of(&ctx).exists(), "the record was written");
    assert_eq!(counted(reading(&ctx).await), Some(0));
}

#[tokio::test]
async fn a_rehearsed_install_names_each_service_that_would_wait_and_for_what() {
    let ctx = rehearsing("waiting");
    let manifest = format!(
        "{MANIFEST}\n[service.env]\nKIOSK_TOKEN = {{ setting = \"kiosk:token\", default = \"\", \
         recorded_with = \"0000\" }}\n"
    );
    let install =
        report(installing(&ctx, &source("waiting", &manifest)).await).and_then(|one| one.install);
    assert_eq!(
        install.map(|one| {
            one.waiting
                .into_iter()
                .filter(|waiting| waiting.service == "kiosk")
                .collect::<Vec<_>>()
        }),
        Some(vec![crate::model::Waiting {
            service: "kiosk".to_owned(),
            wants: vec![crate::model::Wanted::Setting {
                setting: "kiosk:token".to_owned(),
                choices: None,
                description: None,
            }],
        }])
    );
}

/// And the listing beside it counts what is installed rather than what would
/// be. A rehearsal that said *one plugin is installed* in the same breath as
/// *nothing was written* is a rehearsal an operator has to choose between two
/// halves of.
#[tokio::test]
async fn a_rehearsed_install_is_not_counted_among_what_is_installed() {
    let ctx = rehearsing("uncounted");
    assert_eq!(
        counted(installing(&ctx, &source("uncounted", MANIFEST)).await),
        Some(0)
    );
}

#[tokio::test]
async fn a_path_holding_no_manifest_is_refused_rather_than_installed() {
    let ctx = ctx("nothing-there");
    assert_eq!(
        refusal(installing(&ctx, Path::new("/nowhere/at/all")).await),
        "PLUGIN-2"
    );
    assert!(!record_of(&ctx).exists());
}

/// The reader's verdict is total, and the install honours it: a manifest that
/// over-reaches on where it keeps its state is not installed at all.
#[tokio::test]
async fn a_manifest_this_build_refuses_is_not_installed() {
    let ctx = ctx("refused");
    let at = source(
        "refused",
        &MANIFEST.replace(
            r#"config_path = "/app/data""#,
            r#"config_path = "/data/media""#,
        ),
    );
    assert_eq!(refusal(installing(&ctx, &at).await), "PLUGIN-3");
    assert!(!record_of(&ctx).exists(), "the record was written");
}

#[tokio::test]
async fn a_service_naming_an_in_process_adapter_is_not_installed() {
    let ctx = ctx("in-process");
    let at = source(
        "in-process",
        &MANIFEST.replace(
            r#"config_path = "/app/data""#,
            "config_path = \"/app/data\"\nlistens     = 25690\napi         = { kind = \"servarr\", \
             key_source = \"config-xml\", path = \"/app/data/config.xml\", version = 3 }",
        ),
    );

    let refused = installing(&ctx, &at)
        .await
        .err()
        .map(|problem| (problem.code.to_string(), problem.detail.unwrap_or_default()))
        .unwrap_or_default();

    assert_eq!(refused.0, "PLUGIN-2");
    assert!(
        refused.1.contains("service kiosk.api") && refused.1.contains("no such field"),
        "{}",
        refused.1
    );
    assert!(!record_of(&ctx).exists(), "the record was written");
}

/// A header's name is written out, so a recipe substituting into one is refused with a
/// code of its own — and every other fault is still listed beside it.
#[tokio::test]
async fn a_recipe_substituting_into_a_header_s_name_is_refused_with_its_own_code() {
    let ctx = ctx("header-named");
    let recipe = "\n[[recipe]]\nid    = \"in\"\ntitle = \"In\"\nwhy   = \"To sign in\"\n\n\
                  [[recipe.step]]\nid   = \"in\"\ncall = { method = \"GET\", to = \"kiosk\", \
                  path = \"/x\", headers = { \"X-{{key}}\" = \"1\" } }\n";
    let at = source("header-named", &format!("{MANIFEST}{recipe}"));

    let refused = installing(&ctx, &at)
        .await
        .err()
        .map(|problem| (problem.code.to_string(), problem.detail.unwrap_or_default()))
        .unwrap_or_default();

    assert_eq!(refused.0, "PLUGIN-33");
    assert!(refused.1.contains("fixed identifier"), "{}", refused.1);
    assert!(
        refused.1.contains("recipe.run"),
        "the fault beside it is listed too: {}",
        refused.1
    );
    assert!(!record_of(&ctx).exists(), "the record was written");

    // A recipe refused for anything else is the manifest's refusal as any other.
    let elsewhere = source(
        "header-valued",
        &format!("{MANIFEST}{recipe}").replace("\"X-{{key}}\" = \"1\"", "X-Key = \"{{key}}\""),
    );
    assert_eq!(refusal(installing(&ctx, &elsewhere).await), "PLUGIN-3");
}

/// A plugin needing something of lemonfiber that this build does not offer is
/// refused by naming the thing, never a version. *Too old* is the wrong sentence for
/// a mechanism that went, and an operator cannot upgrade their way to one that was
/// never there — so the refusal says which one, and says what this build does
/// offer, and nothing is written.
#[tokio::test]
async fn a_plugin_needing_what_this_build_does_not_offer_is_refused_by_name() {
    let ctx = ctx("unoffered");
    let at = source(
        "unoffered",
        &format!("{MANIFEST}\n[requires]\ncapabilities = [\"service.add\"]\n"),
    );

    let detail = installing(&ctx, &at)
        .await
        .err()
        .map(|problem| (problem.code.to_string(), problem.detail.unwrap_or_default()))
        .unwrap_or_default();

    assert_eq!(detail.0, "PLUGIN-3");
    assert!(
        detail
            .1
            .contains("service.add is not something this build offers a plugin"),
        "the capability is named: {}",
        detail.1
    );
    assert!(
        detail.1.contains("doctor.contribute"),
        "and so is what this build does offer: {}",
        detail.1
    );
    assert!(
        !detail.1.contains("version"),
        "and no version is named, because none is the reason: {}",
        detail.1
    );
    assert!(!record_of(&ctx).exists(), "nothing was installed");
    assert!(made_paths(&ctx).is_empty(), "and nothing was written");
}

#[tokio::test]
async fn installing_what_is_installed_is_refused_naming_it() {
    let ctx = ctx("twice");
    let at = source("twice", MANIFEST);
    assert_eq!(counted(installing(&ctx, &at).await), Some(1));
    assert_eq!(refusal(installing(&ctx, &at).await), "PLUGIN-5");
    assert_eq!(counted(reading(&ctx).await), Some(1));
}

#[tokio::test]
async fn a_plugin_shipping_what_is_no_picture_of_its_own_is_refused_naming_it() {
    let ctx = ctx("no-picture");
    let at = source("no-picture", MANIFEST);
    let _ = std::fs::create_dir_all(at.join("pictures"));
    let _ = std::fs::write(at.join("pictures/kiosk.png"), "<svg/>");

    let refused = installing(&ctx, &at).await.err();

    assert_eq!(
        refused.as_ref().map(|problem| problem.code.to_string()),
        Some("PLUGIN-3".to_owned())
    );
    assert!(
        refused
            .and_then(|problem| problem.detail)
            .is_some_and(|detail| detail.contains("pictures/kiosk.png: is not a PNG")),
        "names the path"
    );
    assert!(!record_of(&ctx).exists());
}

/// One name from a second source is refused naming both, and nothing is written.
#[tokio::test]
async fn one_name_from_a_second_source_is_refused_naming_both() {
    let ctx = ctx("two-sources");
    let first = source("two-sources-first", MANIFEST);
    let second = source("two-sources-second", MANIFEST);
    assert_eq!(counted(installing(&ctx, &first).await), Some(1));

    let (code, summary) = installing(&ctx, &second)
        .await
        .err()
        .map(|problem| (problem.code.to_string(), problem.summary))
        .unwrap_or_default();

    assert_eq!(code, "PLUGIN-14");
    assert!(
        summary.contains(&first.display().to_string())
            && summary.contains(&second.display().to_string()),
        "{summary}"
    );
    assert_eq!(counted(reading(&ctx).await), Some(1));
}

/// The same source named another way is the same source: its directory and the
/// manifest inside it are one place, and installing either again is an update.
#[tokio::test]
async fn one_source_named_two_ways_is_still_one_source() {
    let ctx = ctx("one-source");
    let at = source("one-source", MANIFEST);
    assert_eq!(counted(installing(&ctx, &at).await), Some(1));

    assert_eq!(
        refusal(installing(&ctx, &at.join("plugin.toml")).await),
        "PLUGIN-5"
    );
}

/// A source that has gone is still the source it was, compared as it was written.
#[tokio::test]
async fn a_source_that_has_gone_is_still_told_from_another() {
    let ctx = ctx("gone-source");
    let first = source("gone-source-first", MANIFEST);
    assert_eq!(counted(installing(&ctx, &first).await), Some(1));
    let _ = std::fs::remove_dir_all(&first);

    let second = source("gone-source-second", MANIFEST);
    assert_eq!(refusal(installing(&ctx, &second).await), "PLUGIN-14");
    let again = source("gone-source-first", MANIFEST);
    let _ = std::fs::remove_dir_all(&second);
    assert_eq!(refusal(installing(&ctx, &again).await), "PLUGIN-5");
}

/// The gate this record exists to pass, in the place it runs. A damaged record
/// read as empty would answer *nothing is installed* about a machine running
/// somebody else's service — and then install a second copy over it.
#[tokio::test]
async fn a_damaged_record_refuses_the_read_and_the_install_rather_than_reading_as_empty() {
    let ctx = ctx("damaged");
    let at = source("damaged", MANIFEST);
    assert_eq!(counted(installing(&ctx, &at).await), Some(1));
    assert!(crate::config::store::write(&record_of(&ctx), "{ half a record").is_ok());

    assert_eq!(refusal(reading(&ctx).await), "PLUGIN-4");
    assert_eq!(refusal(installing(&ctx, &at).await), "PLUGIN-4");
    // And a refusal is not an answer with a shorter listing in it: there is no
    // report at all, which is what stops a surface rendering one.
    assert_eq!(report(reading(&ctx).await), None);
}

/// A record that is there and cannot be opened at all is the same answer as one
/// that will not parse, and for the same reason: the one thing that must not
/// happen is answering *nothing is installed*.
#[tokio::test]
async fn a_record_that_cannot_be_opened_is_refused_rather_than_read_as_empty() {
    let ctx = ctx("unopenable");
    assert!(std::fs::create_dir_all(record_of(&ctx)).is_ok());
    assert_eq!(refusal(reading(&ctx).await), "PLUGIN-4");
}

/// Nowhere configured is a machine that has not been set up, which has no
/// plugins rather than an unreadable record.
#[tokio::test]
async fn a_machine_with_nowhere_to_keep_a_record_reads_as_nothing_installed() {
    assert_eq!(counted(reading(&a_context().build()).await), Some(0));
}

/// And refuses to write one, because the alternative is telling an operator
/// something was remembered that was not.
#[tokio::test]
async fn a_machine_with_nowhere_to_keep_a_record_refuses_to_install() {
    let ctx = a_context().build();
    assert!(!refusal(installing(&ctx, &source("nowhere", MANIFEST)).await).is_empty());
}

/// Installing a plugin whose service claims what the stack asks for says, before it
/// happens, that the ask will be contested and reach nothing until somebody chooses —
/// read against the stack this build carries, its guards moved onto their plugins, the
/// service filing the media the request gate's ask narrows to.
#[tokio::test]
async fn an_install_says_which_asks_it_would_leave_contested() {
    let mut ctx = ctx("contesting");
    ctx.stack = crate::test_support::stack();
    let would = crate::plugin::read(&source("contesting", MANIFEST))
        .ok()
        .map(|manifest| crate::plugin::Installed::of(&manifest))
        .map(|mut would| {
            let _ = would.services.first_mut().map(|placed| {
                placed.provides = vec!["identity.source".to_owned()];
                placed.media_types = vec!["movies".to_owned(), "tv".to_owned()];
            });
            would
        });

    let mut held = crate::plugin::Register::empty();
    for guard in [
        crate::test_support::guards::DECLINE,
        crate::test_support::guards::GATE,
    ] {
        let _ = guard.installed().map(|installed| held.record(installed));
    }
    let contests = super::super::writing::stack_manifest(&ctx)
        .ok()
        .zip(would)
        .map(|(manifest, would)| {
            super::super::standing::standing(&ctx, &manifest, (&held, &held), &would).contests
        })
        .unwrap_or_default();

    assert_eq!(
        contests
            .iter()
            .map(|one| one.by.as_str())
            .collect::<Vec<_>>(),
        vec!["decline", "request-gate"],
        "{contests:?}"
    );
    assert!(contests.iter().all(|one| {
        one.capability == "identity.source"
            && one
                .claimants
                .iter()
                .any(|named| named == "kiosk (plugin kiosk)")
    }));
}

#[tokio::test]
async fn an_install_says_what_its_services_would_ask_for_and_reach() {
    let ctx = ctx("asking");
    let would = crate::plugin::read(&source("asking", MANIFEST))
        .ok()
        .map(|manifest| crate::plugin::Installed::of(&manifest))
        .map(|mut would| {
            let _ = would.services.first_mut().map(|placed| {
                placed.asks = vec![crate::plugin::Asking {
                    native: None,
                    capability: "library.curate".to_owned(),
                    each: true,
                    files: None,
                    media_types: Vec::new(),
                }];
            });
            would
        });

    let asks = super::super::writing::stack_manifest(&ctx)
        .ok()
        .zip(would)
        .map(|(manifest, would)| {
            let none = crate::plugin::Register::empty();
            super::super::standing::standing(&ctx, &manifest, (&none, &none), &would).asks
        })
        .unwrap_or_default();

    assert!(
        matches!(
            asks.as_slice(),
            [crate::wiring::Wired {
                by,
                origin: crate::origin::Origin::Plugin { named },
                reaches: crate::wiring::Reaches::Asked {
                    capability,
                    services,
                    settled: crate::wiring::Settled::Each,
                    ..
                },
            }] if by == "kiosk"
                && named == "kiosk"
                && capability == "library.curate"
                && services.iter().any(|one| one == "sonarr")
        ),
        "{asks:?}"
    );
}

/// An install or an update on a stack this build cannot read is refused before
/// anything is written, because what it would do to the wiring cannot be stated.
#[tokio::test]
async fn an_install_or_update_on_an_unreadable_stack_is_refused_first() {
    let ctx = proving(
        "contest-blind",
        Arc::new(Recording::answering(Ok(spoke("")))),
        answering(200),
    );
    assert_eq!(
        counted(installing(&ctx, &source("contest-blind", PROVING)).await),
        Some(1)
    );
    let blind = a_context()
        .over(crate::test_support::nowhere())
        .settings(ctx.settings.clone())
        .build();
    let refused = crate::error::codes::stack::STACK_UNREADABLE.to_string();
    assert_eq!(
        refusal(updating(&blind, &source("contest-blind-next", &next())).await),
        refused
    );

    let env = env_at("contest-blind-fresh", &a_password());
    let fresh = a_context()
        .over(crate::test_support::nowhere())
        .settings(crate::config::Settings {
            env_file: Some(env.to_path_buf()),
            stack_dir: ctx.settings.stack_dir.clone(),
            ..crate::config::Settings::default()
        })
        .build();
    assert_eq!(
        refusal(installing(&fresh, &source("contest-blind", PROVING)).await),
        refused
    );
}

/// The one read of what each plugin is doing: where it came from and when, that
/// nobody reviewed it, what it declared, and what the operator chose it to stand in
/// for — all from the record, with the author's directory gone.
#[tokio::test]
async fn the_reading_says_where_a_plugin_came_from_when_and_what_it_stands_in_for() {
    let ctx = proving(
        "one-read",
        Arc::new(Recording::answering(Ok(spoke("")))),
        answering(200),
    );
    let at = source("one-read", PROVING);
    assert_eq!(counted(installing(&ctx, &at).await), Some(1));
    let _ = std::fs::remove_dir_all(&at);
    let _ = ctx.settings.env_file.as_deref().map(|file| {
        crate::config::store::set(file, crate::wiring::FILLS_KEY, "media.serve=kiosk,x=y")
    });

    let read = report(reading(&ctx).await);
    let one = read.as_ref().and_then(|one| one.installed.first());

    assert_eq!(
        one.map(|one| one.from.as_str()),
        Some(at.display().to_string().as_str())
    );
    assert_eq!(
        one.and_then(|one| one.installed_at),
        Some(ctx.stamp()),
        "stamped as its changes are journalled"
    );
    assert_eq!(one.map(|one| one.declared.reviewed), Some(false));
    assert_eq!(
        read.map(|one| one.substituted),
        Some(vec![crate::plugin::Substituted {
            plugin: "kiosk".to_owned(),
            capability: "media.serve".to_owned(),
            service: "kiosk".to_owned(),
        }]),
        "a choice naming a service no plugin brought is not this read's"
    );
}

/// An answer naming a reading other than the one standing now acts on nothing: the
/// install is refused naming what moved, and nothing is written.
#[tokio::test]
async fn an_install_answering_a_reading_that_moved_writes_nothing() {
    let ctx = ctx("install-moved");
    let plugin = source("install-moved", MANIFEST);
    let asked = super::install(crate::plugin::Source::Path(plugin.to_path_buf()), stale());
    let (code, said) = refused(plugins(&ctx, &asked).await);
    assert_eq!(code, "PLUGIN-25");
    assert!(said.contains("the plugin"), "it names what moved: {said}");
    assert_eq!(made_paths(&ctx), Vec::<String>::new());
}

/// The yes is to the bytes that were read. A source rewritten between the reading and
/// the answer is refused even where the rewrite parses to the same plugin, because what
/// the operator agreed to is the file they were shown and not whatever reads alike.
#[tokio::test]
async fn an_install_whose_source_was_rewritten_after_the_reading_is_refused() {
    let ctx = ctx("install-rewritten");
    let at = source("install-rewritten", MANIFEST);
    let asked = |consent| super::install(crate::plugin::Source::Path(at.to_path_buf()), consent);
    let reading = plugins(&ctx, &asked(crate::app::plugins::Consent::default())).await;
    let offer = reading.ok().and_then(|reading| reading.agreement);
    assert!(offer.is_some(), "the reading named its offer");

    let rewritten = format!("# rewritten after it was read\n{MANIFEST}");
    assert!(std::fs::write(at.join("plugin.toml"), rewritten).is_ok());
    let answered = crate::app::plugins::Consent {
        agreement: offer,
        approved: Vec::new(),
        declined: Vec::new(),
        inputs: crate::app::plugins::Inputs::default(),
    };
    let (code, said) = refused(plugins(&ctx, &asked(answered)).await);
    assert_eq!(code, "PLUGIN-25");
    assert!(said.contains("the plugin"), "it names what moved: {said}");
    assert_eq!(made_paths(&ctx), Vec::<String>::new());
}

/// A service published on a port a forked stack's own service publishes is refused
/// before anything is written, naming what holds it.
#[tokio::test]
async fn a_port_the_stacks_model_publishes_is_refused_before_anything_is_written() {
    let mut ctx = ctx("occupied-port");
    let fork_scratch = lemonfiber_fixtures::scratch::Scratch::named("occupied-port-fork");
    let fork = fork_scratch.to_path_buf();
    let _ = std::fs::remove_dir_all(&fork);
    let mut stack = lemonfiber_fixtures::stack::carried();
    stack
        .get_mut("service")
        .and_then(toml::Value::as_array_mut)
        .into_iter()
        .flatten()
        .filter_map(toml::Value::as_table_mut)
        .filter(|service| service.get("id").and_then(toml::Value::as_str) == Some("homepage"))
        .for_each(|service| {
            service.insert("port".to_owned(), toml::Value::Integer(25690));
        });
    lemonfiber_fixtures::stack::manifest_written(
        &fork,
        &toml::to_string(&stack).unwrap_or_default(),
    );
    ctx.stack = crate::stack::Source::External(Box::leak(fork.into_boxed_path()));
    let before = std::fs::read_to_string(project_of(&ctx)).ok();

    let refused = installing(&ctx, &source("occupied-port", MANIFEST))
        .await
        .err();

    assert_eq!(
        refused.as_ref().map(|one| one.code.to_string()).as_deref(),
        Some("PLUGIN-28")
    );
    assert!(
        refused
            .as_ref()
            .and_then(|one| one.detail.as_deref())
            .is_some_and(|detail| detail.contains("25690") && detail.contains("homepage"))
    );
    assert_eq!(counted(reading(&ctx).await), Some(0));
    assert_eq!(std::fs::read_to_string(project_of(&ctx)).ok(), before);
}

/// A port the overlay publishes through a setting is read as the setting says, so a
/// plugin on that port is refused even though no file spells the number out.
#[tokio::test]
async fn a_port_an_overlay_publishes_through_a_setting_is_refused() {
    let mut ctx = ctx("occupied-setting");
    let overlay = stack_of(&ctx).with_file_name("compose.override.yml");
    assert!(
        overlay
            .parent()
            .is_some_and(|up| std::fs::create_dir_all(up).is_ok())
    );
    assert!(
        std::fs::write(
            &overlay,
            "services:\n  theirs:\n    image: theirs\n    ports: [\"${THEIRS_PORT}:80\"]\n",
        )
        .is_ok()
    );
    assert!(
        ctx.settings
            .env_file
            .as_deref()
            .is_some_and(|env| crate::config::store::set(env, "THEIRS_PORT", "25690").is_ok())
    );
    ctx.settings.overlays = vec![overlay];

    let refused = installing(&ctx, &source("occupied-setting", MANIFEST))
        .await
        .err();

    assert_eq!(
        refused.as_ref().map(|one| one.code.to_string()).as_deref(),
        Some("PLUGIN-28")
    );
    assert!(
        refused
            .as_ref()
            .and_then(|one| one.detail.as_deref())
            .is_some_and(|detail| detail.contains("25690") && detail.contains("theirs"))
    );
}

/// A service the operator's overlay declares is refused, naming the overlay.
#[tokio::test]
async fn a_service_the_overlay_declares_is_refused() {
    let mut ctx = ctx("occupied-overlay");
    let overlay = stack_of(&ctx).with_file_name("compose.override.yml");
    assert!(
        overlay
            .parent()
            .is_some_and(|up| std::fs::create_dir_all(up).is_ok())
    );
    assert!(std::fs::write(&overlay, "services:\n  kiosk:\n    image: theirs\n").is_ok());
    ctx.settings.overlays = vec![overlay];

    let refused = installing(&ctx, &source("occupied-overlay", MANIFEST))
        .await
        .err();

    assert_eq!(
        refused.as_ref().map(|one| one.code.to_string()).as_deref(),
        Some("PLUGIN-28")
    );
    assert!(
        refused
            .as_ref()
            .and_then(|one| one.detail.as_deref())
            .is_some_and(|detail| detail.contains("compose.override.yml"))
    );
}

/// An install over a data root the setting names that is refused writes no project from
/// it and records nothing, refused naming it.
#[tokio::test]
async fn an_install_over_a_refused_data_root_is_refused_and_records_nothing() {
    let ctx = ctx("rooted-install");
    let env = ctx.settings.env_file.clone().unwrap_or_default();
    assert!(
        crate::config::store::set(&env, crate::config::DATA_ROOT_KEY, "nfs://nas local/x").is_ok()
    );
    let at = source("rooted-install", MANIFEST);

    assert_eq!(
        refusal(installing(&ctx, &at).await),
        crate::error::codes::storage::ROOT_REFUSED.to_string()
    );
    assert!(!record_of(&ctx).exists(), "the record was written");
}

#[tokio::test]
async fn a_plugin_carrying_a_pinned_id_from_a_path_is_refused_naming_it_and_writes_nothing() {
    let ctx = ctx("install-pinned-elsewhere");
    let manifest = MANIFEST
        .replace(
            "[plugin]\nid          = \"kiosk\"",
            "[plugin]\nid          = \"jellyfin\"",
        )
        .replace(
            "[[service]]\nid          = \"kiosk\"",
            "[[service]]\nid          = \"jellyfin-reader\"",
        );
    let plugin = source("install-pinned-elsewhere", &manifest);
    let asked = super::install(
        crate::plugin::Source::Path(plugin.to_path_buf()),
        crate::app::plugins::Consent::default(),
    );
    let (code, said) = refused(plugins(&ctx, &asked).await);
    assert_eq!(code, crate::error::codes::plugin::ANOTHER_SOURCE.as_str());
    assert!(said.contains("jellyfin"), "{said}");
    assert!(said.contains("this build carries"), "{said}");
    assert_eq!(made_paths(&ctx), Vec::<String>::new());
}

#[tokio::test]
async fn a_starting_file_outside_a_declared_services_directory_is_refused_naming_its_path() {
    let ctx = ctx("install-stray");
    let at = source("install-stray", MANIFEST);
    for (path, bytes) in [
        ("config/kavita/settings.yml", "a: 1"),
        ("config/loose.yml", "b: 2"),
    ] {
        let file = at.join(path);
        assert!(
            file.parent()
                .is_some_and(|dir| std::fs::create_dir_all(dir).is_ok())
        );
        assert!(std::fs::write(file, bytes).is_ok());
    }
    let asked = super::install(
        crate::plugin::Source::Path(at.to_path_buf()),
        crate::app::plugins::Consent::default(),
    );
    let detail = plugins(&ctx, &asked)
        .await
        .err()
        .and_then(|problem| problem.detail)
        .unwrap_or_default();
    assert!(detail.contains("config/kavita"), "{detail}");
    assert!(detail.contains("config/loose.yml"), "{detail}");
    assert_eq!(made_paths(&ctx), Vec::<String>::new());
}
