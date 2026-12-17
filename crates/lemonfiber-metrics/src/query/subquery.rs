//! A subquery: its expression evaluated at steps of its own, aligned to whole multiples of
//! its step, over the range before each step of the expression around it.

use promql_parser::parser::SubqueryExpr;

use super::eval::{at_ms, millis, offset_ms, Evaluator, SUBQUERY_STEP_MS};
use super::value::{Series, Value};
use super::Refused;

/// A subquery's series and where each step around it reads them.
pub(crate) struct Answered {
    pub series: Vec<Series>,
    pub offset: i64,
    pub at: Option<i64>,
    pub range: i64,
}

/// The series a subquery answers for every step of `evaluator`.
pub(crate) fn answered(
    evaluator: &Evaluator<'_, '_>,
    subquery: &SubqueryExpr,
) -> Result<Answered, Refused> {
    let run = evaluator.run;
    let offset = offset_ms(subquery.offset.as_ref());
    let range = millis(subquery.range);
    let at = at_ms(subquery.at.as_ref(), run.query_start, run.query_end);
    let step = subquery
        .step
        .map(millis)
        .filter(|step| *step > 0)
        .unwrap_or(SUBQUERY_STEP_MS);
    let (start, end) = match at {
        Some(at) => (at, at),
        None => (
            evaluator.start,
            evaluator.start
                + ((evaluator.end - evaluator.start) / evaluator.interval) * evaluator.interval,
        ),
    };
    let earliest = start.saturating_sub(offset).saturating_sub(range);
    let mut first = step.saturating_mul(earliest / step);
    if first <= earliest {
        first = first.saturating_add(step);
    }
    let last = end.saturating_sub(offset);
    super::resolved(first, last, step)?;
    let inner = evaluator.over(first, last, step);
    Ok(Answered {
        series: inner.series(&subquery.expr)?,
        offset,
        at,
        range,
    })
}

/// What a subquery answers on its own: its expression's series over its own steps.
pub(crate) fn evaluate(
    evaluator: &Evaluator<'_, '_>,
    subquery: &SubqueryExpr,
) -> Result<Value, Refused> {
    answered(evaluator, subquery).map(|answered| Value::Series(answered.series))
}
