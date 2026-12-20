use std::collections::HashSet;

use serde_json::{json, Value};

use super::{CuratorId, TEXT_IDS};

/// An album's id as `DroppedNeedle` names it.
const ALBUM: &str = "5f0c3b8e-7a51-4d1e-9a52-0c3f1b2d6e7a";

#[test]
fn an_id_answered_as_text_is_written_back_as_that_text() -> Result<(), serde_json::Error> {
    let id: CuratorId = serde_json::from_value(json!(ALBUM))?;
    assert_eq!(id.as_str(), ALBUM);
    assert_eq!(id.to_string(), ALBUM);
    assert_eq!(serde_json::to_value(&id)?, json!(ALBUM));
    Ok(())
}

#[test]
fn an_id_a_lower_minor_answered_as_an_integer_is_asked_back_as_that_integer(
) -> Result<(), serde_json::Error> {
    let id: CuratorId = serde_json::from_value(json!(42))?;
    assert_eq!(id.as_str(), "42");
    assert_eq!(serde_json::to_value(&id)?, json!(42));
    Ok(())
}

#[test]
fn an_id_named_as_a_curator_answered_integer_is_that_integer() -> Result<(), serde_json::Error> {
    let id = CuratorId::integer(42);
    assert!(id.answered_as_integer());
    assert!(!CuratorId::from(42).answered_as_integer());
    assert_eq!(id, CuratorId::from(42));
    assert_eq!(serde_json::to_value(&id)?, json!(42));
    Ok(())
}

#[test]
fn the_subtitle_schema_takes_text_from_its_own_minor() -> Result<(), serde_json::Error> {
    let schema = serde_json::to_value(schemars::schema_for!(
        super::TextFrom<{ super::SUBTITLE_TEXT_IDS }>
    ))?;
    assert_eq!(
        schema
            .pointer("/anyOf/0")
            .and_then(|text| text.get(crate::service::SINCE))
            .cloned(),
        Some(json!(super::SUBTITLE_TEXT_IDS))
    );
    Ok(())
}

#[test]
fn an_id_made_here_is_written_as_text() -> Result<(), serde_json::Error> {
    assert_eq!(serde_json::to_value(CuratorId::from(42))?, json!("42"));
    assert_eq!(serde_json::to_value(CuratorId::from(ALBUM))?, json!(ALBUM));
    assert_eq!(
        serde_json::to_value(CuratorId::from(ALBUM.to_owned()))?,
        json!(ALBUM)
    );
    Ok(())
}

#[test]
fn the_same_id_in_either_form_is_one_id() -> Result<(), serde_json::Error> {
    let answered: CuratorId = serde_json::from_value(json!(42))?;
    let named = CuratorId::from(42);
    assert_eq!(answered, named);
    assert_eq!(answered.cmp(&named), std::cmp::Ordering::Equal);
    assert_eq!(
        answered.partial_cmp(&named),
        Some(std::cmp::Ordering::Equal)
    );
    assert!(CuratorId::from("a") < CuratorId::from("b"));
    let held: HashSet<CuratorId> = [answered, named].into_iter().collect();
    assert_eq!(held.len(), 1);
    Ok(())
}

#[test]
fn an_empty_id_and_any_other_value_are_refused() {
    for answered in [json!(""), json!(1.5), json!(null), json!(["7"])] {
        assert!(
            serde_json::from_value::<CuratorId>(answered.clone()).is_err(),
            "{answered} was read as an id"
        );
    }
}

#[test]
fn its_schema_takes_text_from_the_minor_and_an_integer_before_it() -> Result<(), serde_json::Error>
{
    let schema = serde_json::to_value(schemars::schema_for!(CuratorId))?;
    let forms = schema.get("anyOf").and_then(Value::as_array);
    assert_eq!(
        forms.map(|forms| forms
            .iter()
            .map(|form| (
                form.get("type").cloned(),
                form.get(crate::service::SINCE).cloned()
            ))
            .collect::<Vec<_>>()),
        Some(vec![
            (Some(json!("string")), Some(json!(TEXT_IDS))),
            (Some(json!("integer")), None),
        ])
    );
    Ok(())
}
