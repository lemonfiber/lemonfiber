use std::path::Path;

use lemonfiber_contract::adapter::UPSTREAM_FILE;
use lemonfiber_fixtures::ports::Chance;

use super::super::filling::handed_over;
use std::collections::BTreeMap;

use super::{Copies, Minting, StandIns, environment, handed, written};
use crate::plugin::program::{Starting, Throwaway};

/// An adapter handing `api_key` the plugin's `upstream-key`, and `other` its `other-key`.
fn adapter() -> crate::plugin::Placed {
    let mut placed = crate::test_support::a_placed("komga-adapter", &[], Some(8080));
    placed.upstream = [
        ("api_key".to_owned(), "upstream-key".to_owned()),
        ("other".to_owned(), "other-key".to_owned()),
    ]
    .into();
    placed
}

/// A copy of an upstream's starting files whose one file names `upstream-key`.
fn seeded(root: &Path) -> Option<Throwaway> {
    std::fs::create_dir_all(root.join("config/komga")).ok()?;
    std::fs::write(
        root.join(lemonfiber_bundle::MANIFEST),
        crate::plugin::program::tests::RUNNING.to_owned()
            + "\n[[secret]]\nid     = \"upstream-key\"\nof     = \"qualitysync\"\n\
               minted = true\nwhy    = \"Komga's key\"\n",
    )
    .ok()?;
    std::fs::write(
        root.join("config/komga/application.yml"),
        "api-key: {{secret:upstream-key}}\n",
    )
    .ok()?;
    Throwaway::of(
        Some(Starting {
            root,
            service: "komga",
        }),
        &Chance::exactly(Some(vec![0x11; 16])),
    )
    .ok()
}

#[test]
fn the_adapter_is_handed_the_value_its_upstream_was_seeded_with_or_one_minted_and_made() {
    let source = lemonfiber_fixtures::scratch::Scratch::new("recording-handed");
    let copy = seeded(source.path());
    let held = Throwaway::of(None, &Chance::cycling()).ok();
    assert!(copy.is_some() && held.is_some(), "the copies were not made");
    let (Some(copy), Some(held)) = (copy, held) else {
        return;
    };
    let mut secrets = written(&copy, Some(&held), &Copies::default(), &StandIns::default());
    assert_eq!(
        secrets.clone().into_iter().collect::<Vec<_>>(),
        vec![(
            "upstream-key".to_owned(),
            "11111111111111111111111111111111".to_owned()
        )]
    );

    let mut made = Vec::new();
    let handed = handed(
        &keyed(&Chance::exactly(Some(vec![0x22; 16]))),
        &mut secrets,
        &adapter(),
        &mut made,
    )
    .unwrap_or_default();
    assert_eq!(
        handed,
        vec![
            (
                "api_key".to_owned(),
                "11111111111111111111111111111111".to_owned()
            ),
            (
                "other".to_owned(),
                "22222222222222222222222222222222".to_owned()
            ),
        ]
    );
    assert_eq!(made, vec!["22222222222222222222222222222222".to_owned()]);

    assert!(handed_over(&held, &handed).is_ok());
    assert!(handed_over(&held, &[("password".to_owned(), "pw".to_owned())]).is_ok());
    let kept = held.wrote(Path::new(UPSTREAM_FILE)).ok().flatten();
    let kept: serde_json::Value =
        serde_json::from_slice(&kept.unwrap_or_default()).unwrap_or_default();
    assert_eq!(
        kept,
        serde_json::json!({
            "api_key": "11111111111111111111111111111111",
            "other": "22222222222222222222222222222222",
            "password": "pw",
        })
    );
}

#[test]
fn an_adapter_is_handed_nothing_where_the_machine_supplies_no_random_bytes() {
    let refused = handed(
        &keyed(&Chance::exactly(None)),
        &mut BTreeMap::new(),
        &adapter(),
        &mut Vec::new(),
    );
    assert_eq!(refused, Err(crate::plugin::seeding::UNMINTED.to_owned()));
}

/// An upstream reading `upstream-key` from `API_KEY` and a constant from `TZ_NAME`.
fn keyed_by_environment() -> crate::plugin::Placed {
    use lemonfiber_manifest::container::{SecretOf, Value};
    let mut placed = crate::test_support::a_placed("seerr", &[], Some(5055));
    placed.fields.env = [
        (
            "API_KEY".to_owned(),
            Value::Secret(SecretOf {
                secret: "upstream-key".to_owned(),
                within: None,
            }),
        ),
        (
            "LOG_LEVEL".to_owned(),
            Value::Constant(lemonfiber_manifest::container::Constant::Text(
                "info".to_owned(),
            )),
        ),
    ]
    .into();
    placed
}

#[test]
fn an_upstream_given_its_key_in_its_environment_and_its_adapter_hold_the_same_value() {
    let mut secrets = BTreeMap::new();
    let mut made = Vec::new();
    let random = Chance::exactly(Some(vec![0x33; 16]));

    let env = environment(
        &keyed(&random),
        &mut secrets,
        &keyed_by_environment(),
        &mut made,
    );
    let handed = handed(&keyed(&random), &mut secrets, &adapter(), &mut made);

    let key = "33333333333333333333333333333333".to_owned();
    assert_eq!(env, Ok(vec![format!("API_KEY={key}")]));
    assert_eq!(
        handed.ok().and_then(|handed| handed.first().cloned()),
        Some(("api_key".to_owned(), key.clone()))
    );
    assert_eq!(made.first(), Some(&key));
}

#[test]
fn an_upstream_whose_environment_names_a_secret_is_given_nothing_without_random_bytes() {
    let refused = environment(
        &keyed(&Chance::exactly(None)),
        &mut BTreeMap::new(),
        &keyed_by_environment(),
        &mut Vec::new(),
    );
    assert_eq!(refused, Err(crate::plugin::seeding::UNMINTED.to_owned()));
}

#[test]
fn an_upstream_json_that_is_not_an_object_is_not_written_over() {
    let held = Throwaway::of(None, &Chance::cycling()).ok();
    assert!(held.is_some(), "the copy was not made");
    let Some(held) = held else {
        return;
    };
    assert!(held.hold(UPSTREAM_FILE, "[]").is_ok());
    assert_eq!(
        handed_over(&held, &[("api_key".to_owned(), "k".to_owned())]),
        Err(format!("{UPSTREAM_FILE} is not an object"))
    );
}

/// Minting from `random`, `upstream-key` and `other-key` declared keys.
fn keyed(random: &Chance) -> Minting<'_> {
    Minting {
        random,
        shapes: crate::plugin::seeding::Shapes::declaring(
            "komga",
            &[
                ("upstream-key", lemonfiber_manifest::container::Minted::Key),
                ("other-key", lemonfiber_manifest::container::Minted::Key),
            ],
        ),
        declared: &[],
    }
}

/// Minting from `random`, nothing declared minted.
fn unsourced(random: &Chance) -> Minting<'_> {
    Minting {
        random,
        shapes: crate::plugin::seeding::Shapes::default(),
        declared: &[],
    }
}

#[test]
fn a_secret_declared_neither_minted_nor_stood_in_is_handed_to_no_field_and_no_variable() {
    let random = Chance::exactly(Some(vec![0x44; 16]));
    let mut secrets = BTreeMap::new();
    let mut made = Vec::new();

    let handed = handed(&unsourced(&random), &mut secrets, &adapter(), &mut made);
    let env = environment(
        &unsourced(&random),
        &mut secrets,
        &keyed_by_environment(),
        &mut made,
    );

    assert_eq!(handed, Ok(Vec::new()));
    assert_eq!(env, Ok(Vec::new()));
    assert!(made.is_empty());
    assert!(secrets.is_empty());
}

#[test]
fn a_stood_in_secret_handed_only_in_upstream_is_handed_its_stand_in() {
    let random = Chance::exactly(Some(vec![0x55; 16]));
    let mut secrets: BTreeMap<String, String> =
        [("upstream-key".to_owned(), "tk_recorded".to_owned())].into();
    let mut made = Vec::new();

    let handed = handed(&unsourced(&random), &mut secrets, &adapter(), &mut made);

    assert_eq!(
        handed,
        Ok(vec![("api_key".to_owned(), "tk_recorded".to_owned())])
    );
    assert!(made.is_empty());
}

#[test]
fn a_secret_declared_a_password_is_minted_as_one_and_handed_on_as_it_was_written() {
    let random = Chance::exactly(Some((0..=255).collect()));
    let minting = Minting {
        random: &random,
        shapes: crate::plugin::seeding::Shapes::declaring(
            "jellyfin",
            &[(
                "upstream-key",
                lemonfiber_manifest::container::Minted::Password,
            )],
        ),
        declared: &[],
    };
    let mut secrets = BTreeMap::new();
    let mut made = Vec::new();

    let handed = handed(&minting, &mut secrets, &adapter(), &mut made).unwrap_or_default();
    let value = handed
        .first()
        .map(|(_, value)| value.clone())
        .unwrap_or_default();

    assert_eq!(value.len(), 32);
    assert!(value.bytes().any(|one| one.is_ascii_uppercase()));
    assert!(value.bytes().any(|one| one.is_ascii_lowercase()));
    assert!(value.bytes().any(|one| one.is_ascii_digit()));
    assert!(value.bytes().any(|one| b"-_.~".contains(&one)));
    assert!(made.contains(&value));
}
