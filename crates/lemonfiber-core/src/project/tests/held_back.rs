//! What a service inside another's network starts with: the program that waits until that
//! network is closed, ahead of its image's own start.

use std::collections::BTreeMap;

use super::super::{generated, guarded, Project, Reading, UNFENCED};
use super::{carried, entry, inside_the_guard, sequence, text};
use crate::fence::{Looked, Program, Unfenced};
use crate::plugin::{program::pinned, Installed};
use crate::ports::docker::{Lying, Start};
use crate::test_support::fencing::IMAGE as FENCE;
use crate::test_support::{a_placed, an_installed};
use crate::wiring::Chosen;

/// A plugin whose one service runs inside the guard's network, started with `args`.
fn client(args: &[&str]) -> Installed {
    let mut client = a_placed("client", &[], None);
    client.fields.network = Some(inside_the_guard());
    client.fields.args = args.iter().map(|&word| word.to_owned()).collect();
    an_installed("client", vec![client])
}

/// How the image `installed`'s service runs starts.
fn starting(
    installed: &Installed,
    entrypoint: &[&str],
    command: &[&str],
) -> BTreeMap<String, Start> {
    let words = |of: &[&str]| of.iter().map(|&word| word.to_owned()).collect();
    installed
        .services
        .iter()
        .map(|placed| {
            let start = Start {
                entrypoint: words(entrypoint),
                command: words(command),
            };
            (pinned(placed), start)
        })
        .collect()
}

/// Each image `installed` runs inside another's network, leading nothing mounted in it
/// elsewhere.
fn level(installed: &Installed) -> BTreeMap<String, Looked> {
    guarded(
        &carried(),
        std::slice::from_ref(installed),
        &Chosen::read(None),
        false,
        &|_| None,
    )
    .inside
    .into_iter()
    .map(|(image, paths)| (image, Looked::at(paths, Lying::default())))
    .collect()
}

/// `installed` beside the stack, as the engine answered `starts`, the waiting program in
/// place where `program`.
fn written(
    installed: &Installed,
    starts: Option<&BTreeMap<String, Start>>,
    program: Program,
) -> Project {
    let lying = level(installed);
    generated(
        &carried(),
        std::slice::from_ref(installed),
        &Chosen::read(None),
        &Reading {
            fence: Some(FENCE),
            starts,
            lying: &lying,
            program,
            ..Reading::bare()
        },
    )
}

/// The port the stack's guard answers on, as the waiting program is given it.
fn guards_port() -> String {
    carried()
        .services
        .iter()
        .find(|service| service.id == "gluetun")
        .and_then(|service| service.listens.or(service.port))
        .map_or_else(|| "-".to_owned(), |port| port.to_string())
}

/// Why `project` holds the client back.
fn why(project: &Project) -> Option<Unfenced> {
    project
        .unfenced
        .iter()
        .find(|(service, _)| service == "client")
        .map(|(_, why)| why.clone())
}

#[test]
fn a_program_inside_another_services_network_waits_ahead_of_its_images_own_start() {
    for (args, entrypoint, command, after, handed) in [
        (&[][..], &["/init"][..], &[][..], vec!["/init"], vec![]),
        (
            &[],
            &["/bin/sh", "-c", "exec serve"],
            &[],
            vec!["/bin/sh", "-c", "exec serve"],
            vec![],
        ),
        (
            &[],
            &[],
            &["serve", "--all"],
            vec![],
            vec!["serve", "--all"],
        ),
        (&["sync"], &["/app"], &["serve"], vec!["/app"], vec!["sync"]),
    ] {
        let client = client(args);
        let project = written(
            &client,
            Some(&starting(&client, entrypoint, command)),
            Program::Held,
        );
        let written = entry(&project, "client");

        assert_eq!(why(&project), None, "{entrypoint:?}");
        let port = guards_port();
        let ahead = ["/lemonfiber/fence", "wait", port.as_str(), "-"];
        let expected: Vec<&str> = ahead.into_iter().chain(after).collect();
        assert_eq!(sequence(&written, "entrypoint"), expected);
        assert_eq!(sequence(&written, "command"), handed, "{entrypoint:?}");
        assert!(sequence(&written, "volumes").contains(&"fence:/lemonfiber:ro".to_owned()));
        assert_eq!(text(&written, "network_mode"), "service:gluetun");
    }
}

#[test]
fn the_volume_it_waits_from_is_named_after_the_fences_digest_and_declared_only_for_it() {
    let client = client(&[]);
    let volume = |project: &Project| {
        let document: serde_norway::Value =
            serde_norway::from_str(&project.text).unwrap_or_default();
        let name = document.get("volumes")?.get("fence")?.get("name")?;
        name.as_str().map(str::to_owned)
    };
    let starts = starting(&client, &["/init"], &[]);
    let project = written(&client, Some(&starts), Program::Held);
    assert_eq!(volume(&project), crate::fence::volume("lemonfiber", FENCE));
    assert!(volume(&project).is_some_and(|name| name.starts_with("lemonfiber_fence-")));
    assert_eq!(volume(&written(&client, None, Program::Unshown)), None);
}

#[test]
fn a_service_nothing_could_hold_back_is_never_started() {
    let client = client(&[]);
    let whole = starting(&client, &["/init"], &[]);
    let nothing = starting(&client, &[], &[]);
    for (starts, program, expected) in [
        (&BTreeMap::new(), Program::Held, Unfenced::Unstartable),
        (&nothing, Program::Held, Unfenced::Unstartable),
        (&whole, Program::Unshown, Unfenced::Unprogrammed),
        (&whole, Program::Outdated, Unfenced::Outdated),
    ] {
        let project = written(&client, Some(starts), program);
        let written = entry(&project, "client");

        assert_eq!(why(&project), Some(expected.clone()));
        assert!(sequence(&written, "profiles").contains(&UNFENCED.to_owned()));
        assert_eq!(text(&written, "network_mode"), "none");
        assert!(sequence(&written, "entrypoint").is_empty());
        assert!(expected
            .why("client")
            .contains("client runs inside another"));
        assert_eq!(expected.unanswered(), expected != Unfenced::Outdated);
    }
}

#[test]
fn a_service_is_never_started_where_no_fence_image_is_pinned_to_wait_with() {
    let client = client(&[]);
    let project = generated(
        &carried(),
        std::slice::from_ref(&client),
        &Chosen::read(None),
        &Reading {
            starts: Some(&starting(&client, &["/init"], &[])),
            program: Program::Held,
            ..Reading::bare()
        },
    );

    assert_eq!(why(&project), Some(Unfenced::Unpinned));
    assert_eq!(text(&entry(&project, "client"), "network_mode"), "none");
}

#[test]
fn a_volume_is_named_only_after_a_digest() {
    assert_eq!(crate::fence::volume("stack", "fence:latest"), None);
    assert_eq!(crate::fence::volume("stack", "fence@sha256:abc"), None);
    assert_eq!(
        crate::fence::volume("stack", "fence:1@sha256:0123456789abcdef").as_deref(),
        Some("stack_fence-0123456789ab")
    );
}
