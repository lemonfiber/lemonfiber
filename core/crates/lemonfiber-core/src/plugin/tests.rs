use std::collections::BTreeSet;

use super::{
    capabilities_of, points, schema, shapes, vocabulary, Ungenerated, POINTS_PATH, SCHEMA_PATH,
    SHAPES_PATH, STACK, VOCABULARY_PATH,
};
use crate::doctor::Category;
use lemonfiber_bundled::{Pinned, Stage, PINNED};
use lemonfiber_contract::capabilities::quality::sync;

/// What is committed at a path, read from the workspace root.
fn committed(path: &str) -> String {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    std::fs::read_to_string(root.join(path)).unwrap_or_default()
}

/// The committed schema and the types must agree.
///
/// A field added to a plugin manifest without regenerating fails here rather than
/// reaching an author's editor as a schema that describes a reader this build is
/// not.
#[test]
fn the_committed_schema_still_matches_the_types() {
    let fresh = schema().unwrap_or_default();
    assert_eq!(
        committed(SCHEMA_PATH),
        fresh,
        "the plugin manifest schema is out of date — regenerate it with just plugin-schema"
    );
}

/// The committed vocabulary and the stack this build pins must agree.
///
/// Moving the stack pin can move this file, which is the intended behaviour: a
/// bundled service that stops declaring a capability changes what lemonfiber
/// publishes, and a change nobody meant shows up as a diff here rather than as a
/// plugin that stopped wiring six months later.
#[test]
fn the_committed_vocabulary_still_matches_the_types_and_the_pinned_stack() {
    let fresh = vocabulary().unwrap_or_default();
    assert_eq!(
        committed(VOCABULARY_PATH),
        fresh,
        "the capability vocabulary is out of date — regenerate it with just capabilities"
    );
}

/// The committed points and the register they name must agree.
#[test]
fn the_committed_extension_points_still_match_the_register() {
    let fresh = points().unwrap_or_default();
    assert_eq!(
        committed(POINTS_PATH),
        fresh,
        "the extension points are out of date — regenerate them with just extension-points"
    );
}

/// The committed shapes and the shapes the manifest reads must agree.
#[test]
fn the_committed_shapes_still_match_what_lemonfiber_writes() {
    let fresh = shapes().unwrap_or_default();
    assert!(fresh.contains("NET_ADMIN"));
    assert_eq!(
        committed(SHAPES_PATH),
        fresh,
        "the shapes are out of date — regenerate them with just shapes"
    );
}

/// A stack that is not a stack description fails generation rather than writing an
/// artefact with nothing in `declared_by`.
#[test]
fn a_stack_this_build_cannot_read_fails_generation() {
    assert!(matches!(
        capabilities_of("= not toml", PINNED),
        Err(Ungenerated::Stack(_))
    ));
}

/// A copy of a part the bundle installs that is not a plugin manifest fails generation,
/// naming the part, rather than leaving what it declares out of `declared_by`.
#[test]
fn a_part_whose_copy_this_build_cannot_read_fails_generation_naming_it() {
    let unreadable: Vec<Pinned> = PINNED
        .iter()
        .take(1)
        .map(|part| Pinned {
            copy: "= not toml",
            stage: Some(Stage::Installed),
            ..*part
        })
        .collect();
    let named: Vec<&str> = unreadable
        .iter()
        .map(|part| part.first_party.plugin)
        .collect();
    let said = capabilities_of(STACK, &unreadable)
        .err()
        .map(|refused| refused.to_string())
        .unwrap_or_default();
    assert_eq!(named.len(), 1);
    for plugin in named {
        assert!(
            said.starts_with(&format!("the copy of {plugin}, which the bundle installs")),
            "got: {said}"
        );
    }
}

/// The pinned parts without each part the bundle installs whose copy declares `name`.
fn unpinned(name: &str) -> Vec<Pinned> {
    PINNED
        .iter()
        .filter(|part| {
            part.stage != Some(Stage::Installed)
                || lemonfiber_plugin::Manifest::from_toml(part.copy).is_ok_and(|copy| {
                    !copy
                        .services
                        .iter()
                        .any(|service| service.provides.iter().any(|one| one == name))
                })
        })
        .copied()
        .collect()
}

/// A capability that only a part the bundle installs declares, as the scheduled
/// stack service standing in for it declares nothing, is published naming that part's
/// service.
#[test]
fn a_capability_only_an_installed_part_declares_is_published_naming_its_service() {
    let declared = super::capabilities().ok().and_then(|published| {
        published
            .capabilities
            .into_iter()
            .find(|capability| capability.name == sync::CAPABILITY)
            .map(|capability| capability.declared_by)
    });
    assert_eq!(declared, Some(vec!["recyclarr-adapter".to_owned()]));
    assert!(capabilities_of(&without(sync::CAPABILITY), PINNED).is_ok());
}

/// The pinned stack with one capability taken out of every service declaring it.
///
/// The comma goes with the name. A service declaring two leaves `[, "other"]`
/// behind otherwise, which is a stack that does not parse — and a test that then
/// proves the reader refuses bad TOML rather than what it was written for.
///
/// Only the declarations, for the same reason. The stack also *asks* for these
/// names, and an edit that reached those lines would leave `asks =` with nothing
/// after it — the same stack that will not parse, arrived at a different way.
fn without(name: &str) -> String {
    STACK
        .lines()
        .map(|line| {
            if !line.trim_start().starts_with("provides = ") {
                return line.to_owned();
            }
            line.replace(&format!("\"{name}\", "), "")
                .replace(&format!(", \"{name}\""), "")
                .replace(&format!("\"{name}\""), "")
        })
        .collect::<Vec<String>>()
        .join("\n")
}

/// The bundled stack with the first service declaring `name` declaring `nothing.here`
/// beside it.
fn beside(name: &str) -> String {
    let declared = format!("\"{name}\"");
    let mut edited = false;
    STACK
        .lines()
        .map(|line| {
            if edited || !line.trim_start().starts_with("provides = ") || !line.contains(&declared)
            {
                return line.to_owned();
            }
            edited = true;
            line.replacen(&declared, &format!("{declared}, \"nothing.here\""), 1)
        })
        .collect::<Vec<String>>()
        .join("\n")
}

/// A capability no bundled service declares fails generation, naming it.
///
/// Every one of them in turn rather than the first, and not only for thoroughness:
/// "the first" is an option, and an arm for a vocabulary carrying nothing is a line
/// no run can ever enter.
#[test]
fn a_capability_nothing_declares_fails_generation_by_name() {
    let mut asked = 0;
    for held in lemonfiber_plugin::vocabulary::carried() {
        let said = capabilities_of(&without(held.name), &unpinned(held.name))
            .err()
            .map(|refused| refused.to_string())
            .unwrap_or_default();
        assert!(said.contains(held.name), "got: {said}");
        assert!(
            said.contains("declared by no bundled service"),
            "got: {said}"
        );
        asked += 1;
    }
    assert!(asked > 1, "the vocabulary carries more than one capability");
}

/// A stack service declaring a name the vocabulary lacks fails generation, naming
/// both, beside each capability the stack declares.
#[test]
fn a_service_declaring_a_name_the_vocabulary_lacks_fails_generation_by_name() {
    let mut asked = 0;
    let declared = |name: &str| {
        STACK.lines().any(|line| {
            line.trim_start().starts_with("provides = ") && line.contains(&format!("\"{name}\""))
        })
    };
    for held in lemonfiber_plugin::vocabulary::carried()
        .iter()
        .filter(|held| declared(held.name))
    {
        let said = capabilities_of(&beside(held.name), PINNED)
            .err()
            .map(|refused| refused.to_string())
            .unwrap_or_default();
        assert!(
            said.contains("declares nothing.here, which this vocabulary does not carry"),
            "got: {said}"
        );
        asked += 1;
    }
    assert!(asked > 1, "the vocabulary carries more than one capability");
}

/// The failure that cannot happen still says what it would mean.
///
/// A rendering nothing runs is a rendering nothing holds to being readable, and
/// this one reaches whoever ran the generator.
#[test]
fn an_artefact_that_would_not_serialise_says_so() {
    assert_eq!(
        Ungenerated::Unrenderable.to_string(),
        "the artefact could not be written as JSON"
    );
}

/// The families a contributed check may declare are the doctor's own nine.
///
/// Published beside the row rather than read from the register, because the row's
/// closed sets are part of what the point declares — so this is the comparison
/// that keeps the second copy from being a second answer.
#[test]
fn the_families_a_contribution_may_declare_are_the_ones_the_doctor_recognises() {
    let published: BTreeSet<&str> = lemonfiber_plugin::extension::categories()
        .iter()
        .copied()
        .collect();
    let recognised: BTreeSet<&str> = Category::every()
        .into_iter()
        .map(Category::as_str)
        .collect();
    assert!(!recognised.is_empty(), "there are families to compare");
    assert_eq!(published, recognised);
}
