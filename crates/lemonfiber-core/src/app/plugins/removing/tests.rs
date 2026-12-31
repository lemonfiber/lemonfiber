use std::collections::BTreeSet;

use super::{staying, still_recorded, unfilled};
use crate::app::putting_back::{Left, Reversal, STILL_HOLDING};
use crate::plugin::Installed;

/// A plugin filling exactly these capabilities, with nothing else recorded about
/// it that this rule reads.
fn filling(plugin: &str, provides: &[&str]) -> Installed {
    Installed {
        granted: Vec::new(),
        declined: Vec::new(),
        plugin: plugin.to_owned(),
        version: "1.0.0".to_owned(),
        name: None,
        description: None,
        services: Vec::new(),
        provides: provides.iter().map(|one| (*one).to_owned()).collect(),
        contributions: Vec::new(),
        run_proofs: Vec::new(),
        request_proofs: Vec::new(),
        owed: Vec::new(),
        marked: Vec::new(),
        declared: crate::plugin::Declaration::default(),
        recipes: Vec::new(),
        from: String::new(),
        revision: String::new(),
        signed: String::new(),
        images: Vec::new(),
        manifest: String::new(),
        tree: String::new(),
        installed_at: None,
        forms: Vec::new(),
    }
}

/// A stack service filling exactly these.
fn bundled(id: &str, provides: &[&str]) -> lemonfiber_manifest::Service {
    lemonfiber_manifest::Service {
        id: id.to_owned(),
        name: id.to_owned(),
        profile: "media".to_owned(),
        image: "example/image".to_owned(),
        tag: "1".to_owned(),
        digest: None,
        port: None,
        bind: None,
        health: None,
        listens: None,
        criticality: lemonfiber_manifest::Criticality::Core,
        license: "MIT".to_owned(),
        upstream: "https://example.test".to_owned(),
        last_release: "2026-01-01".to_owned(),
        describes: "an example service".to_owned(),
        without_it: "nothing works".to_owned(),
        dashboard: lemonfiber_manifest::Dashboard::default(),
        media_types: Vec::new(),
        provides: provides.iter().map(|one| (*one).to_owned()).collect(),
        claim: Vec::new(),
        secret: Vec::new(),
        depends_on: Vec::new(),
        grants: Vec::new(),
        host_managed: false,
        memory_mib: None,
        mem_limit_mib: None,
        publish: Vec::new(),
        takes_data: false,
        data_ro: false,
        config_path: None,
        config_ro: false,
        mount: Vec::new(),
        tmpfs: Vec::new(),
        env: std::collections::BTreeMap::new(),
        user_mode: None,
        posture: lemonfiber_manifest::container::Posture::Standard,
        network: None,
        egress: None,
        shape: None,
        certificate: None,
        container_hostname: None,
        args: None,
        schedule: None,
        metrics: None,
        asks_for: None,
        reaches: None,
        shares_config: None,
        rehearsal: None,
        joins: Vec::new(),
        with: None,
        rebuilt: Vec::new(),
    }
}

/// What a removal names, in order.
fn named(
    going: &Installed,
    held: &[Installed],
    stack: &[lemonfiber_manifest::Service],
) -> Vec<String> {
    unfilled(going, held, stack)
        .into_iter()
        .map(|one| one.capability)
        .collect()
}

/// The whole of the rule: a capability only this plugin fills is named, and one
/// something else still fills is not. An operator warned about the second would be
/// warned about something that is still there, which is how a warning stops being
/// read.
#[test]
fn only_a_capability_nothing_else_fills_is_named() {
    let going = filling("komga", &["media.serve", "library.curate"]);
    let held = vec![going.clone(), filling("kavita", &["library.curate"])];

    assert_eq!(
        named(&going, &held, &[]),
        vec!["media.serve"],
        "the one the other plugin does not also fill"
    );
}

/// The stack's own services count, and on a stock machine they are why this list is
/// almost always empty: every core capability the vocabulary carries is filled by
/// something lemonfiber ships, so a plugin that claims one was a second claimant
/// and its leaving is a contest resolving rather than a capability going.
#[test]
fn a_capability_the_bundled_stack_fills_is_not_named() {
    let going = filling("komga", &["media.serve"]);
    let held = vec![going.clone()];

    assert!(named(&going, &held, &[bundled("jellyfin", &["media.serve"])]).is_empty());
    assert_eq!(
        named(&going, &held, &[bundled("sonarr", &["library.curate"])]),
        vec!["media.serve"],
        "and a service filling something else does not stand in for it"
    );
}

/// The plugin itself does not count as something that would still be filling it,
/// which is the whole difference between asking about the machine now and asking
/// about the machine afterwards.
#[test]
fn the_plugin_going_is_not_read_as_something_that_stays() {
    let going = filling("komga", &["media.serve"]);

    assert_eq!(
        named(&going, std::slice::from_ref(&going), &[]),
        vec!["media.serve"],
        "it is in the register it is being removed from, and it is still going"
    );
}

/// A plugin that fills nothing takes nothing away with it, which is the common
/// answer and the one worth being sure of.
#[test]
fn a_plugin_that_fills_nothing_leaves_nothing_unfilled() {
    let going = filling("komga", &[]);
    assert!(named(&going, std::slice::from_ref(&going), &[]).is_empty());
}

/// A directory left for what is in it stays a change that did not go back where a file the
/// plugin's installs made is still in it, where it holds a file nobody here accounts for, and
/// where it cannot be read.
#[test]
fn a_directory_whose_files_are_not_all_accounted_for_stays_left() {
    let stack = lemonfiber_fixtures::scratch::Scratch::new("staying-unaccounted");
    let going = filling("komga", &[]);
    for name in ["made", "nobodys"] {
        let into = stack.join(name).join("deeper");
        assert!(std::fs::create_dir_all(&into).is_ok(), "{name}");
        assert!(std::fs::write(into.join("file"), "x").is_ok(), "{name}");
    }
    let made = BTreeSet::from([stack.join("made/deeper/file").display().to_string()]);
    for name in ["made", "nobodys", "gone"] {
        let left = Left {
            target: stack.join(name).display().to_string(),
            because: STILL_HOLDING.to_owned(),
        };
        let mut back = Reversal {
            left: vec![left.clone()],
            ..Reversal::default()
        };

        staying::Accounts {
            gone: &going,
            stack: &stack,
            made: &made,
            others: Vec::new(),
        }
        .settled(&mut back);

        assert_eq!(back.left, [left], "{name}");
        assert!(back.noted.is_empty(), "{name}: {:?}", back.noted);
    }
}

/// A listing that breaks off halfway is none at all, so what it did name never passes for
/// everything a directory holds.
#[test]
fn a_listing_that_breaks_off_halfway_is_not_read_as_a_whole_one() {
    let broken = || std::io::Error::from(std::io::ErrorKind::Interrupted);

    assert_eq!(staying::whole([Ok("one"), Err(broken())].into_iter()), None);
    assert_eq!(
        staying::whole([Ok("one"), Ok("two")].into_iter()),
        Some(vec!["one", "two"])
    );
}

/// Another part's files are told apart wherever they lie: in a directory of the removed
/// plugin's own service, and a level down in one that is nobody's.
#[test]
fn another_parts_files_are_named_in_a_services_own_directory_and_a_level_down() {
    let stack = lemonfiber_fixtures::scratch::Scratch::new("staying-shared");
    let going = crate::test_support::an_installed(
        "komga",
        vec![crate::test_support::a_placed("komga", &[], None)],
    );
    let own = crate::plugin::configuration(&stack, "komga");
    let nobodys = stack.join("both");
    let theirs = [own.join("shared"), nobodys.join("deeper/shared")];
    for at in &theirs {
        assert!(std::fs::create_dir_all(at).is_ok(), "{}", at.display());
    }
    let left = |at: &std::path::Path| Left {
        target: at.display().to_string(),
        because: STILL_HOLDING.to_owned(),
    };
    let mut back = Reversal {
        left: vec![left(&own), left(&nobodys)],
        ..Reversal::default()
    };

    staying::Accounts {
        gone: &going,
        stack: &stack,
        made: &BTreeSet::new(),
        others: theirs.map(|at| ("kavita".to_owned(), at)).to_vec(),
    }
    .settled(&mut back);

    assert!(back.left.is_empty(), "{:?}", back.left);
    let named: Vec<&str> = back.noted.iter().map(|one| one.target.as_str()).collect();
    assert_eq!(
        named,
        [own.display().to_string(), nobodys.display().to_string()]
    );
    assert!(
        back.noted
            .iter()
            .all(|one| one.because.why().contains("files of kavita are in it")),
        "{:?}",
        back.noted
    );
}

/// A removal whose record could not be written names what still stands beside it.
#[test]
fn a_removal_that_could_not_be_recorded_names_what_still_stands() {
    use crate::error::Diagnose as _;

    let back = Reversal {
        left: vec![Left {
            target: "komga".to_owned(),
            because: "its container still runs".to_owned(),
        }],
        ..Reversal::default()
    };
    let why = crate::config::store::Failure::Nowhere.problem();

    let said = still_recorded("komga", why, &back);

    assert!(
        said.meaning
            .contains("Still standing: komga — its container still runs."),
        "{said:?}"
    );
}
