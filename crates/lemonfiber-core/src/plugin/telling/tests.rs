//! What two versions of one plugin are called, by what differs between them.

use super::told_apart;
use crate::plugin::Installed;
use crate::test_support::{a_placed, an_installed};

/// A version of a plugin whose adapter stands first, as `change` makes it.
fn emby(change: impl FnOnce(&mut Installed)) -> Installed {
    let mut adapter = a_placed("emby-adapter", &[], None);
    adapter.fronts = Some("emby".to_owned());
    adapter.name = "Emby adapter".to_owned();
    adapter.tag = "main-a39808f834c1".to_owned();
    let mut beside = a_placed("emby-cache", &[], None);
    beside.name = String::new();
    let mut program = a_placed("emby", &[], None);
    program.name = "Emby".to_owned();
    program.tag = "4.11.0.22".to_owned();
    let mut one = an_installed("emby", vec![adapter, beside, program]);
    one.version = "0.19.2".to_owned();
    change(&mut one);
    one
}

/// What a version as [`emby`] leaves it and one as `change` makes it are called.
fn called(change: impl FnOnce(&mut Installed)) -> (String, String) {
    told_apart(&emby(|_| ()), &emby(change))
}

/// Both names as text.
fn both(one: &str, other: &str) -> (String, String) {
    (one.to_owned(), other.to_owned())
}

/// Have each service of `one` run another image under another tag.
fn all_moved(one: &mut Installed) {
    for placed in &mut one.services {
        placed.tag = match placed.service.as_str() {
            "emby" => "4.11.0.28",
            "emby-cache" => "2.0.0",
            _ => "main-e3856fb68c91",
        }
        .to_owned();
        placed.digest = "sha256:71bbeb6916beea15".to_owned();
    }
}

#[test]
fn two_numbers_are_said_alone() {
    let named = called(|one| {
        all_moved(one);
        one.version = "0.19.3".to_owned();
    });

    assert_eq!(named, both("0.19.2", "0.19.3"));
}

/// The program the plugin is named for is said before any other of its services, and its
/// adapter never while another moved.
#[test]
fn one_number_is_said_with_the_release_of_the_program() {
    assert_eq!(
        called(all_moved),
        both("0.19.2 (Emby 4.11.0.22)", "0.19.2 (Emby 4.11.0.28)")
    );
    assert_eq!(
        called(|one| {
            all_moved(one);
            for placed in &mut one.services {
                if placed.service == "emby" {
                    placed.clone_from(&program_of(&emby(|_| ())));
                }
            }
        }),
        both("0.19.2 (emby-cache 1.0.0)", "0.19.2 (emby-cache 2.0.0)")
    );
}

/// The program `one` is named for.
fn program_of(one: &Installed) -> crate::plugin::Placed {
    let found = one.services.iter().find(|placed| placed.service == "emby");
    found
        .cloned()
        .unwrap_or_else(|| unreachable!("the plugin has its program"))
}

#[test]
fn an_adapter_is_named_where_it_alone_moved() {
    assert_eq!(
        called(|one| {
            for placed in &mut one.services {
                if placed.fronts.is_some() {
                    placed.tag = "main-e3856fb68c91".to_owned();
                }
            }
        }),
        both(
            "0.19.2 (Emby adapter main-a39808f834c1)",
            "0.19.2 (Emby adapter main-e3856fb68c91)"
        )
    );
}

/// An image built on an upstream's release is said by that release, and by its own tag beside
/// it where only the build moved.
#[test]
fn a_built_image_is_said_by_the_release_it_is_built_on() {
    let built = |release: &str, tag: &str| {
        emby(|one| {
            for placed in &mut one.services {
                placed.tag = tag.to_owned();
                placed.built_on = Some(lemonfiber_plugin::BuiltOn {
                    image: "emby".to_owned(),
                    release: release.to_owned(),
                });
            }
        })
    };

    assert_eq!(
        told_apart(&built("2.11.8", "main-1"), &built("2.11.9", "main-2")),
        both("0.19.2 (Emby 2.11.8)", "0.19.2 (Emby 2.11.9)")
    );
    assert_eq!(
        told_apart(&built("2.11.9", "main-1"), &built("2.11.9", "main-2")),
        both(
            "0.19.2 (Emby 2.11.9, build main-1)",
            "0.19.2 (Emby 2.11.9, build main-2)"
        )
    );
}

#[test]
fn one_tag_on_two_images_is_said_with_the_image() {
    assert_eq!(
        called(|one| {
            for placed in &mut one.services {
                placed.digest = "sha256:71bbeb6916beea15".to_owned();
            }
        }),
        both(
            "0.19.2 (Emby 4.11.0.22, image 4f53cda18c2b)",
            "0.19.2 (Emby 4.11.0.22, image 71bbeb6916be)"
        )
    );
}

/// Where the same images run, the plugin's own files are what differs; a record that says
/// nothing of them says nothing here.
#[test]
fn the_same_images_are_told_apart_by_the_plugins_own_files() {
    let shipping = |tree: &str, manifest: &str| {
        emby(|one| {
            one.tree = tree.to_owned();
            one.manifest = manifest.to_owned();
        })
    };
    let one = shipping("sha256:0123456789abcdef", "aaaaaaaaaaaaaaaa");

    assert_eq!(
        told_apart(
            &one,
            &shipping("sha256:fedcba9876543210", "bbbbbbbbbbbbbbbb")
        ),
        both(
            "0.19.2 (plugin files 0123456789ab)",
            "0.19.2 (plugin files fedcba987654)"
        )
    );
    assert_eq!(
        told_apart(&one, &shipping("", "bbbbbbbbbbbbbbbb")),
        both(
            "0.19.2 (plugin files aaaaaaaaaaaa)",
            "0.19.2 (plugin files bbbbbbbbbbbb)"
        )
    );
    assert_eq!(told_apart(&one, &one), both("0.19.2", "0.19.2"));
    assert_eq!(
        told_apart(&one, &shipping("", "")),
        both("0.19.2", "0.19.2")
    );
}
