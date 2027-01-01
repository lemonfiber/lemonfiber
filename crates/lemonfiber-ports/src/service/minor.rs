//! The minor of its contract's major a field was added at, carried on the field's schema.

/// The key the minor something was added at is published under, on an operation and on a
/// field.
pub const SINCE: &str = "x-lemonfiber-since";

/// The key the minor a field may be left out from is published under: a speaker of a lower
/// minor is always told it.
pub const OPTIONAL_SINCE: &str = "x-lemonfiber-optional-since";

/// Mark a field's schema as one that may be left out from minor `MINOR` of its contract's major.
pub fn optional_since<const MINOR: u32>(schema: &mut schemars::Schema) {
    schema.insert(OPTIONAL_SINCE.to_owned(), MINOR.into());
}

/// Mark a field's schema as added at a minor of its own in the major of each contract that
/// carries it: `each` names the contracts, each with its minor.
pub fn since_in(each: &[(&str, u32)], schema: &mut schemars::Schema) {
    let minors: serde_json::Map<String, serde_json::Value> = each
        .iter()
        .map(|(contract, minor)| ((*contract).to_owned(), (*minor).into()))
        .collect();
    schema.insert(SINCE.to_owned(), minors.into());
}

/// Mark a field's schema as added at minor `MINOR` of its contract's major.
pub fn since<const MINOR: u32>(schema: &mut schemars::Schema) {
    schema.insert(SINCE.to_owned(), MINOR.into());
}
