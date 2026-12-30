//! Writing a recording where its manifest names it: beneath the plugin's own source,
//! through no link, keeping the note already there; or, where the run writes nothing,
//! holding the recording there to what was taken.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::alike::apart;
use super::issued::written_out;
use super::scrubbed::REDACTED as WRITTEN;
use super::{Retaking, Took};
use crate::error::withheld::{is_secret, names_a_secret, withheld, REDACTED};
use crate::plugin::recorded::{self, authored, noted, Answer, Of, Recording};

/// Where `fixture` lands beneath `root`, refused where it leads outside the source or
/// a link stands on the way to it or at its name.
pub(super) fn landing(root: &Path, fixture: &str) -> Result<PathBuf, String> {
    let inside = crate::within::beneath(fixture)
        .ok_or_else(|| format!("{fixture} leads outside the plugin's own source"))?;
    let at = root.join(inside);
    let mut here = root.to_path_buf();
    for step in at.strip_prefix(root).unwrap_or(&at).components() {
        here.push(step);
        if std::fs::symlink_metadata(&here).is_ok_and(|kind| kind.file_type().is_symlink()) {
            return Err(format!(
                "{} is a link, and a recording is written through none",
                here.display()
            ));
        }
    }
    Ok(at)
}

/// The recording already at `fixture`, where one this build reads is there.
pub(super) fn before(root: &Path, fixture: &str) -> Option<Recording> {
    recorded::read(root, fixture).ok()
}

/// The answer the recording already at `fixture` holds, where it is one of a request.
pub(super) fn answered_before(root: &Path, fixture: &str) -> Option<Answer> {
    before(root, fixture).and_then(|recording| match recording.of {
        Of::Request { response, .. } => Some(response),
        Of::Run { .. } => None,
    })
}

/// No place a request names in `varies`.
static UNDECLARED: BTreeMap<String, String> = BTreeMap::new();

/// Where an answer taken again may differ from its recording: each place its request
/// names in `varies`, held to the shape it names, each place the schema of what a
/// contract answers types as an instant, held to a whole number of seconds, and each place
/// the contract names the answer holding a credential the upstream issues, which a
/// recording holds written as `<redacted>`.
#[derive(Debug, Clone, Copy)]
pub(super) struct Varying<'v> {
    declared: &'v BTreeMap<String, String>,
    answered: Option<&'v Value>,
    issued: &'v [&'v str],
}

impl<'v> Varying<'v> {
    /// Nowhere: every value is held to exactly what was recorded.
    pub(super) const NOWHERE: Varying<'static> = Varying {
        declared: &UNDECLARED,
        answered: None,
        issued: &[],
    };

    /// Each place a request's `varies` names.
    pub(super) const fn declared(declared: &'v BTreeMap<String, String>) -> Self {
        Self {
            declared,
            answered: None,
            issued: &[],
        }
    }

    /// Each place the schema `answered` of what a contract answers types as an instant,
    /// and each place in `issued` the contract names the answer holding a credential.
    pub(super) const fn answered(answered: &'v Value, issued: &'v [&'v str]) -> Self {
        Self {
            declared: &UNDECLARED,
            answered: Some(answered),
            issued,
        }
    }
}

/// Write a recording of `of`, taken from `pinned` with stand-ins for each variable
/// `stood_in` names, at `fixture` beneath `root`, with the note the recording already there
/// holds, or hold the one there to it where `taking` writes nothing, each place `varying`
/// names held to its shape alone.
pub(super) fn written(
    root: &Path,
    fixture: &str,
    pinned: &str,
    of: Of,
    taking: &Retaking,
    stood_in: &[String],
    varying: Varying<'_>,
) -> Took {
    let at = match landing(root, fixture) {
        Ok(at) => at,
        Err(why) => return Took::Unrecorded { why },
    };
    let note = before(root, fixture)
        .map(|before| before.note)
        .unwrap_or_default();
    let unnoted = authored(&note).is_empty();
    let recording = Recording {
        recorded_from: pinned.to_owned(),
        note: noted(authored(&note), stood_in),
        of,
    };
    let held = lemonfiber_platform::fs::text(&at).ok();
    if taking.check {
        return checked(fixture, held.as_deref(), &recording, unnoted, varying);
    }
    let made = crate::plugin::rendered(&recording)
        .ok_or(std::io::ErrorKind::InvalidData)
        .map_err(std::io::Error::from)
        .and_then(|text| {
            if held.as_deref() == Some(text.as_str()) {
                return Ok(false);
            }
            at.parent()
                .map_or(Ok(()), lemonfiber_platform::fs::shared_directory)
                .and_then(|()| lemonfiber_platform::fs::write_shared(&at, text.as_bytes()))
                .map(|()| true)
        });
    match made {
        Ok(_) if unnoted => Took::Unnoted,
        Ok(true) => Took::Written,
        Ok(false) => Took::Reproduced,
        Err(why) => Took::Unrecorded {
            why: format!("{} could not be written: {why}", at.display()),
        },
    }
}

/// What holding the recording `held` at `fixture` to `taken` comes to, each place `varying`
/// names held to its shape alone.
fn checked(
    fixture: &str,
    held: Option<&str>,
    taken: &Recording,
    unnoted: bool,
    varying: Varying<'_>,
) -> Took {
    let Some(held) = held else {
        return Took::Unreproduced {
            why: format!("{fixture} is not there"),
        };
    };
    let read = |text: &str| serde_json::from_str::<Value>(text).ok();
    let parting = read(held)
        .zip(crate::plugin::rendered(taken).as_deref().and_then(read))
        .map_or_else(
            || Some(UNREAD.to_owned()),
            |(held, taken)| {
                parted(held, taken.clone(), varying, RETAKEN).map(|how| {
                    answered_again(&taken).map_or(how.clone(), |again| format!("{how}; {again}"))
                })
            },
        );
    match (parting, unnoted) {
        (Some(how), _) => Took::Unreproduced {
            why: format!("{fixture} is not what was taken again: {how}"),
        },
        (None, true) => Took::Unnoted,
        (None, false) => Took::Reproduced,
    }
}

/// What is said of a recording that is not JSON.
const UNREAD: &str = "it is not JSON";

/// How the answer taken again is introduced where a recording of a request parts from it.
pub(super) const ANSWERED_AGAIN: &str = "the answer taken again is";

/// The status, the content type and the body of the answer a recording of a request,
/// `taken`, holds, each as [`shown`] says it; nothing where `taken` holds no answer.
fn answered_again(taken: &Value) -> Option<String> {
    taken.pointer(&format!("/{RESPONSE}"))?;
    let at = |field: &str| shown(&format!("/{RESPONSE}/{field}"), taken.clone());
    let body = if taken.pointer(&format!("/{RESPONSE}/json")).is_some() {
        at("json")
    } else {
        at("body_starts_with")
    };
    Some(format!(
        "{ANSWERED_AGAIN} {} {}: {body}",
        at("status"),
        at("headers/content-type")
    ))
}

/// What is said where the answer taken again holds its instants at other places.
const MOVED_INSTANTS: &str = "the answer taken again holds its instants at other places";

/// The most of a value said where two answers part.
const SHOWN: usize = 240;

/// The two sides a parting is said between.
#[derive(Debug, Clone, Copy)]
struct Sides {
    /// What the first side is called.
    held: &'static str,
    /// What the second side is called.
    taken: &'static str,
}

/// A recording and the answer taken again.
const RETAKEN: Sides = Sides {
    held: "it",
    taken: "the answer taken again",
};

/// One answer and the answer after it.
const SETTLING: Sides = Sides {
    held: "one answer",
    taken: "the next",
};

/// Where a recording keeps its answer.
const RESPONSE: &str = "response";

/// Where `next` parts from the answer before it, `before`, in words, as a recording of
/// `before` parts from `next` taken again; nothing where the two are alike, so the answer
/// has settled.
pub(super) fn unsettled(before: &Answer, next: &Answer, varying: Varying<'_>) -> Option<String> {
    parted(
        in_a_recording(before),
        in_a_recording(next),
        varying,
        SETTLING,
    )
}

/// `answer` where a recording keeps it.
fn in_a_recording(answer: &Answer) -> Value {
    Value::Object(
        [(
            RESPONSE.to_owned(),
            serde_json::to_value(answer).unwrap_or_default(),
        )]
        .into_iter()
        .collect(),
    )
}

/// Where `held` parts from `taken`, in words naming each as `sides` does, each place
/// `varying` names held to its shape alone; nothing where it holds what was taken.
fn parted(held: Value, taken: Value, varying: Varying<'_>, sides: Sides) -> Option<String> {
    if let Some(place) = held
        .pointer(ANSWERED)
        .and_then(|answer| written_out(varying.issued, answer))
    {
        return Some(format!(
            "at {} {} holds a credential its contract names written out, where a recording \
             holds {WRITTEN}",
            crate::text::plain(&format!("{ANSWERED}{place}")),
            sides.held
        ));
    }
    let ((held, held_at), (taken, taken_at)) = match (
        unvaried(held.clone(), varying),
        unvaried(taken.clone(), varying),
    ) {
        (Ok(held), Ok(taken)) => (held, taken),
        (Err(unshaped), _) | (_, Err(unshaped)) => {
            return Some(unshaped.said(held, taken, sides));
        }
    };
    if held_at != taken_at {
        return Some(MOVED_INSTANTS.to_owned());
    }
    apart(&held, &taken).map(|place| {
        format!(
            "at {} {} holds {} where {} holds {}",
            crate::text::plain(&place),
            sides.held,
            shown(&place, held),
            sides.taken,
            shown(&place, taken)
        )
    })
}

/// A place a request declares varying, and the shape it declares, where a recording or
/// the answer taken again does not hold that shape.
struct Unshaped<'v> {
    /// The place, as a JSON pointer into the recording.
    place: String,
    /// The shape its request declares for it.
    shape: &'v str,
}

impl Unshaped<'_> {
    /// The refusal, naming the place, its declared shape, and what `held` and `taken` each
    /// hold there, each named as `sides` names it.
    fn said(&self, held: Value, taken: Value, sides: Sides) -> String {
        format!(
            "at {}, which its request declares varying as {}, {} holds {} where {} holds {}",
            crate::text::plain(&self.place),
            crate::text::plain(self.shape),
            sides.held,
            shown(&self.place, held),
            sides.taken,
            shown(&self.place, taken)
        )
    }
}

/// What is said where a recording or the answer taken again holds nothing at a place.
const NOTHING: &str = "nothing";

/// What `whole` holds at `place`, as compact JSON with every credential `whole` names
/// withheld and nothing a terminal obeys, cut at [`SHOWN`] characters: [`NOTHING`] where
/// it holds nothing there, and only that it is withheld where `place` is a credential's
/// or lies beneath one.
fn shown(place: &str, whole: Value) -> String {
    let masked = masked(whole);
    let mut at = &masked;
    for step in place.split('/').skip(1) {
        if at.as_str() == Some(REDACTED) {
            break;
        }
        let Some(next) = at.pointer(&format!("/{step}")) else {
            return NOTHING.to_owned();
        };
        at = next;
    }
    if at.as_str() == Some(REDACTED) {
        return REDACTED.to_owned();
    }
    let text = crate::text::plain(&withheld(&at.to_string()));
    if text.chars().count() <= SHOWN {
        return text;
    }
    let cut: String = text.chars().take(SHOWN).collect();
    format!("{cut}…")
}

/// `value` with what each key naming a credential holds withheld, and each object one of
/// whose strings names a credential, as a list of settings holds one beside its name,
/// withheld whole.
fn masked(value: Value) -> Value {
    match value {
        Value::Array(items) => Value::Array(items.into_iter().map(masked).collect()),
        Value::Object(fields)
            if fields
                .values()
                .any(|field| field.as_str().is_some_and(names_a_secret)) =>
        {
            Value::String(REDACTED.to_owned())
        }
        Value::Object(fields) => Value::Object(
            fields
                .into_iter()
                .map(|(key, field)| {
                    let field = if is_secret(&key) {
                        Value::String(REDACTED.to_owned())
                    } else {
                        masked(field)
                    };
                    (key, field)
                })
                .collect(),
        ),
        other => other,
    }
}

/// Where a recording keeps the JSON its answer held.
const ANSWERED: &str = "/response/json";

/// Where a recording keeps the status its answer came with.
const STATUS: &str = "/response/status";

/// The statuses of an answer that is what was asked for rather than a refusal.
const SUCCEEDED: std::ops::Range<u64> = 200..300;

/// `recording` with the value at each place `varying` names taken out, where each is a
/// string or a number its declared shape matches whole, or a whole number of seconds where
/// an answer that succeeded holds an instant, and each place an instant was taken out at.
///
/// # Errors
///
/// The first declared place that does not hold its shape, or holds nothing.
fn unvaried(
    mut recording: Value,
    varying: Varying<'_>,
) -> Result<(Value, Vec<String>), Unshaped<'_>> {
    for (place, shape) in varying.declared {
        let pointer = format!("{ANSWERED}{place}");
        match recording.pointer_mut(&pointer) {
            Some(at) if lemonfiber_plugin::varying::held(shape, Some(at)) => *at = Value::Null,
            _ => {
                return Err(Unshaped {
                    place: pointer,
                    shape,
                })
            }
        }
    }
    let succeeded = recording
        .pointer(STATUS)
        .and_then(Value::as_u64)
        .is_some_and(|status| SUCCEEDED.contains(&status));
    let instants = varying
        .answered
        .filter(|_| succeeded)
        .zip(recording.pointer(ANSWERED))
        .map(|(schema, answer)| lemonfiber_contract::instants::held(schema, answer))
        .unwrap_or_default();
    for place in &instants {
        if let Some(at) = recording.pointer_mut(&format!("{ANSWERED}{place}")) {
            *at = Value::Null;
        }
    }
    Ok((recording, instants))
}

#[cfg(test)]
mod tests;
