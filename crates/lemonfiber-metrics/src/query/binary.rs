//! Binary operators: between two scalars, a vector and a scalar, or two vectors matched
//! on their labels one to one, many to one, or as sets.

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

use promql_parser::label::Labels as Names;
use promql_parser::parser::token::{
    TokenType, T_ADD, T_ATAN2, T_DIV, T_EQLC, T_GTE, T_GTR, T_LAND, T_LOR, T_LSS, T_LTE, T_LUNLESS,
    T_MOD, T_MUL, T_NEQ, T_POW, T_SUB,
};
use promql_parser::parser::value::ValueType;
use promql_parser::parser::{BinModifier, BinaryExpr, LabelModifier, VectorMatchCardinality};

use super::eval::{constant, failed, Evaluator};
use super::value::{is_metadata, nameless, Sample, Value};
use super::Refused;
use crate::labels::Labels;

/// What `binary` answers at every step.
pub(crate) fn evaluate(
    evaluator: &Evaluator<'_, '_>,
    binary: &BinaryExpr,
) -> Result<Value, Refused> {
    let lhs = evaluator.series(&binary.lhs)?;
    let rhs = evaluator.series(&binary.rhs)?;
    let op = binary.op;
    let returns_bool = binary
        .modifier
        .as_ref()
        .is_some_and(|modifier| modifier.return_bool);
    let default = BinModifier::default();
    let modifier = binary.modifier.as_ref().unwrap_or(&default);
    let scalar = |expr: &promql_parser::parser::Expr| expr.value_type() == ValueType::Scalar;
    let answered = match (scalar(&binary.lhs), scalar(&binary.rhs)) {
        (true, true) => evaluator.each_step(&[lhs, rhs], |_, vectors| {
            Ok(vec![constant(scalar_op(
                op,
                scalar_of(vectors, 0),
                scalar_of(vectors, 1),
            ))])
        }),
        (false, true) => evaluator.each_step(&[lhs, rhs], |_, vectors| {
            Ok(with_scalar(
                op,
                side(vectors, 0),
                scalar_of(vectors, 1),
                false,
                returns_bool,
            ))
        }),
        (true, false) => evaluator.each_step(&[lhs, rhs], |_, vectors| {
            Ok(with_scalar(
                op,
                side(vectors, 1),
                scalar_of(vectors, 0),
                true,
                returns_bool,
            ))
        }),
        (false, false) => evaluator.each_step(&[lhs, rhs], |_, vectors| {
            between_vectors(op, side(vectors, 0), side(vectors, 1), modifier)
        }),
    };
    answered.map(Value::Series)
}

fn is_comparison(op: TokenType) -> bool {
    matches!(op.id(), T_EQLC | T_NEQ | T_LTE | T_LSS | T_GTE | T_GTR)
}

fn changes_meaning(op: TokenType) -> bool {
    matches!(
        op.id(),
        T_ADD | T_SUB | T_DIV | T_MUL | T_POW | T_MOD | T_ATAN2
    )
}

/// Two numbers combined: arithmetic, or a comparison as 1 or 0.
fn scalar_op(op: TokenType, lhs: f64, rhs: f64) -> f64 {
    let (value, keep) = element_op(op, lhs, rhs);
    if is_comparison(op) {
        f64::from(u8::from(keep))
    } else {
        value
    }
}

/// The samples the `index`th input holds at a step, none where there is no such input.
pub(crate) fn side(vectors: &[Vec<Sample>], index: usize) -> &[Sample] {
    vectors.get(index).map_or(&[], Vec::as_slice)
}

/// The value of the scalar the `index`th input holds at a step.
pub(crate) fn scalar_of(vectors: &[Vec<Sample>], index: usize) -> f64 {
    side(vectors, index)
        .first()
        .map_or(f64::NAN, |sample| sample.value)
}

/// Two samples' values combined: the value, and whether a comparison keeps it.
#[expect(
    clippy::float_cmp,
    reason = "a query's comparison operators compare exactly"
)]
fn element_op(op: TokenType, lhs: f64, rhs: f64) -> (f64, bool) {
    match op.id() {
        T_ADD => (lhs + rhs, true),
        T_SUB => (lhs - rhs, true),
        T_MUL => (lhs * rhs, true),
        T_DIV => (lhs / rhs, true),
        T_POW => (lhs.powf(rhs), true),
        T_MOD => (lhs % rhs, true),
        T_ATAN2 => (lhs.atan2(rhs), true),
        T_EQLC => (lhs, lhs == rhs),
        T_NEQ => (lhs, lhs != rhs),
        T_GTR => (lhs, lhs > rhs),
        T_LSS => (lhs, lhs < rhs),
        T_GTE => (lhs, lhs >= rhs),
        _ => (lhs, lhs <= rhs),
    }
}

fn with_scalar(
    op: TokenType,
    vector: &[Sample],
    scalar: f64,
    scalar_first: bool,
    returns_bool: bool,
) -> Vec<Sample> {
    let mut out = Vec::new();
    for sample in vector {
        let (left, right) = if scalar_first {
            (scalar, sample.value)
        } else {
            (sample.value, scalar)
        };
        let (mut value, mut keep) = element_op(op, left, right);
        if is_comparison(op) && scalar_first {
            value = right;
        }
        if returns_bool {
            value = f64::from(u8::from(keep));
            keep = true;
        }
        if keep {
            let labels = if changes_meaning(op) || returns_bool {
                nameless(sample.labels.clone())
            } else {
                sample.labels.clone()
            };
            out.push(Sample {
                labels,
                at_ms: sample.at_ms,
                value,
            });
        }
    }
    out
}

/// How two vectors are matched: on these labels only, or on all but these and the name.
struct Matching<'m> {
    on: bool,
    names: &'m [String],
}

impl Matching<'_> {
    fn signature(&self, labels: &Labels) -> Vec<(String, String)> {
        labels
            .iter()
            .filter(|(name, _)| {
                if self.on {
                    self.names.contains(name)
                } else {
                    !is_metadata(name) && !self.names.contains(name)
                }
            })
            .map(|(name, value)| (name.clone(), value.clone()))
            .collect()
    }
}

fn matching(modifier: &BinModifier) -> Matching<'_> {
    match &modifier.matching {
        Some(LabelModifier::Include(Names { labels })) => Matching {
            on: true,
            names: labels,
        },
        Some(LabelModifier::Exclude(Names { labels })) => Matching {
            on: false,
            names: labels,
        },
        None => Matching {
            on: false,
            names: &[],
        },
    }
}

fn between_vectors(
    op: TokenType,
    lhs: &[Sample],
    rhs: &[Sample],
    modifier: &BinModifier,
) -> Result<Vec<Sample>, Refused> {
    let matching = matching(modifier);
    match op.id() {
        T_LAND | T_LOR | T_LUNLESS => Ok(as_sets(op, lhs, rhs, &matching)),
        _ => arithmetic(op, lhs, rhs, modifier, &matching),
    }
}

fn as_sets(op: TokenType, lhs: &[Sample], rhs: &[Sample], matching: &Matching<'_>) -> Vec<Sample> {
    let signatures = |side: &[Sample]| -> HashSet<Vec<(String, String)>> {
        side.iter()
            .map(|sample| matching.signature(&sample.labels))
            .collect()
    };
    match op.id() {
        T_LAND => {
            if lhs.is_empty() || rhs.is_empty() {
                return Vec::new();
            }
            let right = signatures(rhs);
            lhs.iter()
                .filter(|sample| right.contains(&matching.signature(&sample.labels)))
                .cloned()
                .collect()
        }
        T_LOR => {
            let left = signatures(lhs);
            let mut out = lhs.to_vec();
            out.extend(
                rhs.iter()
                    .filter(|sample| !left.contains(&matching.signature(&sample.labels)))
                    .cloned(),
            );
            out
        }
        _ => {
            if lhs.is_empty() || rhs.is_empty() {
                return lhs.to_vec();
            }
            let right = signatures(rhs);
            lhs.iter()
                .filter(|sample| !right.contains(&matching.signature(&sample.labels)))
                .cloned()
                .collect()
        }
    }
}

/// `labels` as Prometheus writes a label set in an error: `{name="value", ...}`.
pub(crate) fn written(labels: &Labels) -> String {
    let pairs: Vec<String> = labels
        .iter()
        .map(|(name, value)| format!("{name}={}", go_quote(value)))
        .collect();
    format!("{{{}}}", pairs.join(", "))
}

/// Go's `strconv.Quote` for the characters a label value holds.
pub(crate) fn go_quote(value: &str) -> String {
    let mut quoted = String::from('"');
    escaped(&mut quoted, value);
    quoted.push('"');
    quoted
}

/// Go's `strconv.Quote` for bytes that may not be UTF-8: each byte outside it as `\x`
/// and its two hex digits.
pub(crate) fn go_quote_bytes(value: &[u8]) -> String {
    let mut quoted = String::from('"');
    for chunk in value.utf8_chunks() {
        escaped(&mut quoted, chunk.valid());
        for byte in chunk.invalid() {
            let _ = write!(quoted, "\\x{byte:02x}");
        }
    }
    quoted.push('"');
    quoted
}

/// `value` written onto `quoted` as Go quotes it, without the quotes.
fn escaped(quoted: &mut String, value: &str) {
    for character in value.chars() {
        match character {
            '"' => quoted.push_str("\\\""),
            '\\' => quoted.push_str("\\\\"),
            '\n' => quoted.push_str("\\n"),
            '\t' => quoted.push_str("\\t"),
            '\r' => quoted.push_str("\\r"),
            '\u{7}' => quoted.push_str("\\a"),
            '\u{8}' => quoted.push_str("\\b"),
            '\u{c}' => quoted.push_str("\\f"),
            '\u{b}' => quoted.push_str("\\v"),
            other if other.is_control() && u32::from(other) < 0x100 => {
                let _ = write!(quoted, "\\x{:02x}", u32::from(other));
            }
            other => quoted.push(other),
        }
    }
}

fn kept_on(labels: &Labels, matching: &Matching<'_>) -> Labels {
    labels
        .iter()
        .filter(|(name, _)| {
            if matching.on {
                matching.names.contains(name)
            } else {
                !is_metadata(name) && !matching.names.contains(name)
            }
        })
        .map(|(name, value)| (name.clone(), value.clone()))
        .collect()
}

fn arithmetic(
    op: TokenType,
    lhs: &[Sample],
    rhs: &[Sample],
    modifier: &BinModifier,
    matching: &Matching<'_>,
) -> Result<Vec<Sample>, Refused> {
    if lhs.is_empty() || rhs.is_empty() {
        return Ok(Vec::new());
    }
    let one_to_many = matches!(modifier.card, VectorMatchCardinality::OneToMany(_));
    let one_to_one = matches!(modifier.card, VectorMatchCardinality::OneToOne);
    let include: &[String] = modifier.card.labels().map_or(&[], |names| &names.labels);
    let (many, one) = if one_to_many { (rhs, lhs) } else { (lhs, rhs) };
    let mut right: HashMap<Vec<(String, String)>, &Sample> = HashMap::new();
    for sample in one {
        let signature = matching.signature(&sample.labels);
        if let Some(already) = right.get(&signature) {
            let side = if one_to_many { "left" } else { "right" };
            let (mut first, mut second) = (written(&sample.labels), written(&already.labels));
            if first > second {
                std::mem::swap(&mut first, &mut second);
            }
            return Err(failed(format!(
                "found duplicate series for the match group {} on the {side} hand-side of the operation: [{first}, {second}];many-to-many matching not allowed: matching labels must be unique on one side",
                written(&kept_on(&sample.labels, matching)),
            )));
        }
        right.insert(signature, sample);
    }
    let mut matched_once: HashSet<Vec<(String, String)>> = HashSet::new();
    let mut matched_many: HashMap<Vec<(String, String)>, HashSet<Labels>> = HashMap::new();
    let mut out = Vec::new();
    for sample in many {
        let signature = matching.signature(&sample.labels);
        let Some(other) = right.get(&signature) else {
            continue;
        };
        let (left, right_value) = if one_to_many {
            (other.value, sample.value)
        } else {
            (sample.value, other.value)
        };
        let (mut value, keep) = element_op(op, left, right_value);
        if modifier.return_bool {
            value = f64::from(u8::from(keep));
        }
        let labels = result_labels(op, sample, other, modifier, matching, one_to_one, include);
        if one_to_one {
            if !matched_once.insert(signature) {
                return Err(failed(
                    "multiple matches for labels: many-to-one matching must be explicit (group_left/group_right)",
                ));
            }
        } else if !matched_many
            .entry(signature)
            .or_default()
            .insert(labels.clone())
        {
            return Err(failed(
                "multiple matches for labels: grouping labels must ensure unique matches",
            ));
        }
        if keep || modifier.return_bool {
            out.push(Sample {
                labels,
                at_ms: sample.at_ms,
                value,
            });
        }
    }
    Ok(out)
}

fn result_labels(
    op: TokenType,
    many: &Sample,
    one: &Sample,
    modifier: &BinModifier,
    matching: &Matching<'_>,
    one_to_one: bool,
    include: &[String],
) -> Labels {
    let mut labels = many.labels.clone();
    if modifier.return_bool || changes_meaning(op) {
        labels.retain(|name, _| !is_metadata(name));
    }
    if one_to_one {
        if matching.on {
            labels.retain(|name, _| matching.names.contains(name));
        } else {
            labels.retain(|name, _| !matching.names.contains(name));
        }
    }
    for name in include {
        match one.labels.get(name).filter(|value| !value.is_empty()) {
            Some(value) => {
                labels.insert(name.clone(), value.clone());
            }
            None => {
                labels.remove(name);
            }
        }
    }
    labels
}
