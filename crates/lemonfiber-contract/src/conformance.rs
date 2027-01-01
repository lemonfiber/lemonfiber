//! The cases an adapter's recordings and its live pass must answer for one capability.
//!
//! Every operation answers inside its contract, and every adapter refuses a call made
//! without its key.

use serde_json::Value;

use crate::dated::{added_after, may_be_left_out};
use crate::schema::{
    ALL_OF, ANY_OF, INTEGER, ITEMS, ONE_OF, PROPERTIES, REFERENCE, TEXT, TYPE, referred,
};
use crate::{Capability, Operation, Shows};

/// The statuses an adapter refuses a call without its key with.
pub const UNKEYED: &[u16] = &[401];

/// The name of the case that refuses a call made without the key.
pub const REFUSES_WITHOUT_THE_KEY: &str = "refuses-without-the-key";

/// What a placeholder's text opens with.
const OPENS: char = '{';

/// What a placeholder's text closes with.
const CLOSES: char = '}';

/// The placeholder for a credential minted for the case alone.
const MINTED: &str = "minted";

/// The placeholder for where the upstream's container holds the internal certificate.
const CERTIFICATE: &str = "certificate";

/// The placeholder for the SHA-256 of the internal certificate written for the case.
const PINNED: &str = "certificate:sha256";

/// What a recording holds in place of the lower-case hexadecimal SHA-256 of a credential
/// minted for a case.
pub const MINTED_HASH: &str = "{minted:sha256}";

/// What a placeholder naming a field of `upstream.json` begins with.
const UPSTREAM: &str = "upstream:";

/// What separates an earlier case from the pointer into its answer.
const POINTER: char = '#';

/// The keywords a schema lists the schemas it combines under.
pub(crate) const COMBINED: [&str; 3] = [ALL_OF, ANY_OF, ONE_OF];

/// A string in a case's ask that is filled before the case is posted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Placeholder {
    /// A credential minted for this case alone.
    Minted,
    /// This field of the `upstream.json` the adapter holds.
    Upstream(String),
    /// A credential minted for this case, written to `upstream.json` as this field once
    /// the adapter answers the case with a success.
    MintedUpstream(String),
    /// The path, inside the container of the upstream the adapter fronts, of the PKCS#12
    /// holding the internal certificate, written for the case with an empty password.
    Certificate,
    /// The SHA-256 of the certificate [`Placeholder::Certificate`] holds, in lower-case
    /// hexadecimal.
    Pinned,
    /// The string at a JSON pointer in the answer to an earlier case.
    Answered {
        /// The case, as `<capability>@<major>/<case>`.
        case: String,
        /// Where in its answer.
        pointer: String,
    },
}

impl Placeholder {
    /// The string at `pointer` in the answer to `operation` of `capability`'s major.
    #[must_use]
    pub fn answer(capability: &str, major: u32, operation: &str, pointer: &str) -> Self {
        Self::Answered {
            case: format!("{capability}@{major}/{}", answers(operation)),
            pointer: pointer.to_owned(),
        }
    }

    /// The placeholder as an ask holds it.
    #[must_use]
    pub fn written(&self) -> String {
        let inner = match self {
            Self::Minted => MINTED.to_owned(),
            Self::Certificate => CERTIFICATE.to_owned(),
            Self::Pinned => PINNED.to_owned(),
            Self::Upstream(field) => format!("{UPSTREAM}{field}"),
            Self::MintedUpstream(field) => format!("{MINTED}:{UPSTREAM}{field}"),
            Self::Answered { case, pointer } => format!("{case}{POINTER}{pointer}"),
        };
        format!("{OPENS}{inner}{CLOSES}")
    }

    /// The placeholder `text` is, where it is exactly one.
    #[must_use]
    pub fn read(text: &str) -> Option<Self> {
        let inner = text.strip_prefix(OPENS)?.strip_suffix(CLOSES)?;
        if inner.contains([OPENS, CLOSES]) {
            return None;
        }
        if inner == MINTED {
            return Some(Self::Minted);
        }
        if inner == CERTIFICATE {
            return Some(Self::Certificate);
        }
        if inner == PINNED {
            return Some(Self::Pinned);
        }
        if let Some(field) = inner
            .strip_prefix(MINTED)
            .and_then(|rest| rest.strip_prefix(':'))
            .and_then(|rest| rest.strip_prefix(UPSTREAM))
        {
            return named(field).map(Self::MintedUpstream);
        }
        if let Some(field) = inner.strip_prefix(UPSTREAM) {
            return named(field).map(Self::Upstream);
        }
        let (case, pointer) = inner.split_once(POINTER)?;
        let (contract, name) = case.split_once('/')?;
        let (capability, major) = contract.split_once('@')?;
        let sound = !capability.is_empty()
            && major.parse::<u32>().is_ok()
            && !name.is_empty()
            && (pointer.is_empty() || pointer.starts_with('/'));
        sound.then(|| Self::Answered {
            case: case.to_owned(),
            pointer: pointer.to_owned(),
        })
    }
}

impl From<Placeholder> for String {
    fn from(placeholder: Placeholder) -> Self {
        placeholder.written()
    }
}

/// `field`, where it names one.
fn named(field: &str) -> Option<String> {
    (!field.is_empty() && !field.contains(':')).then(|| field.to_owned())
}

/// The name of the case that asks `operation` under the key.
#[must_use]
pub fn answers(operation: &str) -> String {
    format!("{operation}-answers")
}

/// The name of the case that asks `operation` under the key for what it must refuse.
#[must_use]
pub fn refuses(operation: &str) -> String {
    format!("{operation}-refuses")
}

/// What a case holds an answer to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Expect {
    /// Its status is one of these.
    Status(&'static [u16]),
    /// It is an answer the operation's contract declares.
    Conforms,
}

impl Expect {
    /// The statuses an answer is held to, and none where it is held to its contract.
    #[must_use]
    pub const fn statuses(self) -> &'static [u16] {
        match self {
            Self::Status(statuses) => statuses,
            Self::Conforms => &[],
        }
    }
}

/// One case of a capability's conformance.
#[derive(Debug, Clone)]
pub struct Case<'c> {
    /// Its name, which its recording is filed under.
    pub case: String,
    /// The operation it asks.
    pub operation: &'c Operation,
    /// Whether it is asked under the plugin's key.
    pub keyed: bool,
    /// What its answer is held to.
    pub expect: Expect,
    /// Whether install asks it of the running adapter as well.
    pub live: bool,
    /// What it posts, its placeholders still to be filled.
    pub asks: Value,
    /// The media type it is asked for, where its operation is bound to one.
    pub media_type: Option<&'static str>,
    /// The minor of its major it was added at.
    pub since: u32,
    /// Whether it is a step, which nothing but an answer proves where its operation is offered.
    pub step: bool,
    /// What its answer holds, where it is held to more than its operation's answer is.
    pub shows: Option<&'c Shows>,
}

/// Every case of `capability`, in the order they are published.
#[must_use]
pub fn cases(capability: &Capability) -> Vec<Case<'_>> {
    let unkeyed = capability.operations.first().map(|operation| Case {
        case: REFUSES_WITHOUT_THE_KEY.to_owned(),
        operation,
        keyed: false,
        expect: Expect::Status(UNKEYED),
        live: true,
        asks: Value::Object(serde_json::Map::new()),
        media_type: None,
        since: operation.since,
        step: false,
        shows: None,
    });
    unkeyed
        .into_iter()
        .chain(capability.operations.iter().flat_map(keyed))
        .chain(steps(capability))
        .collect()
}

/// Every case of `capability` install asks of the running adapter.
#[must_use]
pub fn live(capability: &Capability) -> Vec<Case<'_>> {
    cases(capability)
        .into_iter()
        .filter(|case| case.live)
        .collect()
}

/// Every case of `capability` an adapter whose upstream files `files` is asked: every
/// case of an operation bound to no kind of media, and those of the media types it files.
#[must_use]
pub fn filed<'c>(capability: &'c Capability, files: &[String]) -> Vec<Case<'c>> {
    cases(capability)
        .into_iter()
        .filter(|case| {
            case.media_type
                .is_none_or(|media_type| files.iter().any(|filed| filed == media_type))
        })
        .collect()
}

/// `capability` as an adapter declaring `minor` of its major is asked it: every case
/// posting no field its operation's schema says was added after `minor` or may be left out
/// from it, and each value in the form its schema took it in at `minor`.
#[must_use]
pub fn declared_at(capability: &Capability, minor: u32) -> Capability {
    let mut declared = capability.clone();
    for operation in &mut declared.operations {
        let root = operation.asked.as_value().clone();
        operation.asks = posted_at(&operation.asks, &root, &root, minor);
        for filed in &mut operation.filed {
            filed.asks = posted_at(&filed.asks, &root, &root, minor);
        }
        for step in declared
            .steps
            .iter_mut()
            .filter(|step| step.operation == operation.name)
        {
            step.asks = posted_at(&step.asks, &root, &root, minor);
        }
    }
    declared
}

/// `asks`, which `schema` of `root` describes, without any field added after `minor` or that
/// may be left out from it, and with each value in the form the schema took it in at `minor`.
fn posted_at(asks: &Value, schema: &Value, root: &Value, minor: u32) -> Value {
    match asks {
        Value::Object(fields) => Value::Object(
            fields
                .iter()
                .filter_map(|(name, value)| match field(schema, root, name, 0) {
                    Some(described)
                        if added_after(described, minor).is_some()
                            || may_be_left_out(described, minor) =>
                    {
                        None
                    }
                    Some(described) => {
                        Some((name.clone(), posted_at(value, described, root, minor)))
                    }
                    None => Some((name.clone(), value.clone())),
                })
                .collect(),
        ),
        Value::Array(items) => match resolved(schema, root, 0).get(ITEMS) {
            Some(item) => Value::Array(
                items
                    .iter()
                    .map(|value| posted_at(value, item, root, minor))
                    .collect(),
            ),
            None => asks.clone(),
        },
        Value::String(text) => {
            earlier_form(text, schema, root, minor).unwrap_or_else(|| asks.clone())
        }
        _ => asks.clone(),
    }
}

/// `text` as the integer `schema` of `root` took it in at `minor`, where the schema says
/// a value is written as text only from after `minor` and `text` is an integer's digits.
fn earlier_form(text: &str, schema: &Value, root: &Value, minor: u32) -> Option<Value> {
    let forms = resolved(schema, root, 0).get(ANY_OF)?.as_array()?;
    let typed = |named: &str| {
        forms
            .iter()
            .find(|form| form.get(TYPE).and_then(Value::as_str) == Some(named))
    };
    let widened = typed(TEXT).is_some_and(|form| added_after(form, minor).is_some())
        && typed(INTEGER).is_some_and(|form| added_after(form, minor).is_none());
    widened
        .then(|| text.parse::<i64>().ok())
        .flatten()
        .map(Value::from)
}

/// The schema of the member `name` of what `schema` of `root` describes, among its own
/// properties or those of any schema it combines, having followed `followed` references.
pub(crate) fn field<'s>(
    schema: &'s Value,
    root: &'s Value,
    name: &str,
    followed: usize,
) -> Option<&'s Value> {
    let schema = resolved(schema, root, followed);
    schema
        .get(PROPERTIES)
        .and_then(|properties| properties.get(name))
        .or_else(|| {
            COMBINED
                .iter()
                .filter_map(|combined| schema.get(*combined).and_then(Value::as_array))
                .flatten()
                .find_map(|variant| field(variant, root, name, followed + 1))
        })
}

/// The schema of `root` that `schema` refers to, or `schema` itself where it refers to
/// none or the reference is not followed.
pub(crate) fn resolved<'s>(schema: &'s Value, root: &'s Value, followed: usize) -> &'s Value {
    schema
        .get(REFERENCE)
        .and_then(Value::as_str)
        .and_then(|reference| referred(root, reference, followed))
        .unwrap_or(schema)
}

/// The case of each step of `capability`.
fn steps(capability: &Capability) -> impl Iterator<Item = Case<'_>> {
    capability.steps.iter().filter_map(|step| {
        let operation = capability
            .operations
            .iter()
            .find(|operation| operation.name == step.operation)?;
        Some(Case {
            case: step.case.to_owned(),
            operation,
            keyed: true,
            expect: Expect::Conforms,
            live: false,
            asks: step.asks.clone(),
            media_type: None,
            since: operation.since.max(step.since),
            step: true,
            shows: step.shows.as_ref(),
        })
    })
}

/// The cases asking `operation` under the key: one, or one per media type it is bound to.
fn keyed(operation: &Operation) -> Vec<Case<'_>> {
    let asked = |case: String, asks: &Value, media_type, since: u32| Case {
        case,
        operation,
        keyed: true,
        expect: operation.refused.map_or(Expect::Conforms, Expect::Status),
        live: false,
        asks: asks.clone(),
        media_type,
        since: operation.since.max(since),
        step: false,
        shows: None,
    };
    if operation.refused.is_some() {
        return vec![asked(refuses(operation.name), &operation.asks, None, 0)];
    }
    let own = operation
        .asks_its_own_case()
        .then(|| asked(answers(operation.name), &operation.asks, None, 0));
    own.into_iter()
        .chain(operation.filed.iter().map(|filed| {
            asked(
                format!("{}-{}", answers(operation.name), filed.media_type),
                &filed.asks,
                Some(filed.media_type),
                filed.since,
            )
        }))
        .collect()
}

#[cfg(test)]
mod tests;
