//! The window of stored samples each selector of an expression reaches, read before it is
//! evaluated so each selector's series are loaded once, as Prometheus' engine finds them.

use std::collections::HashMap;

use promql_parser::parser::{Expr, VectorSelector};

use super::eval::{at_ms, millis, offset_ms, LOOKBACK_MS};

/// The subqueries a selector sits inside: their offsets and ranges added up, and the
/// instant the innermost pinned one is pinned to.
#[derive(Clone, Copy, Default)]
struct Inside {
    offset: i64,
    range: i64,
    at: Option<i64>,
}

/// The query's own steps, which every window is read from.
struct Bounds {
    start: i64,
    end: i64,
}

/// Each selector of `expr`, by address, with the first and last instant it reads.
pub(crate) fn windows(expr: &Expr, start: i64, end: i64) -> HashMap<usize, (i64, i64)> {
    let mut found = HashMap::new();
    walk(
        expr,
        &Bounds { start, end },
        Inside::default(),
        0,
        &mut found,
    );
    found
}

fn walk(
    expr: &Expr,
    bounds: &Bounds,
    inside: Inside,
    range: i64,
    found: &mut HashMap<usize, (i64, i64)>,
) {
    match expr {
        Expr::VectorSelector(selector) => {
            found.insert(
                std::ptr::from_ref(selector) as usize,
                window(selector, bounds, inside, range),
            );
        }
        Expr::MatrixSelector(matrix) => {
            found.insert(
                std::ptr::from_ref(&matrix.vs) as usize,
                window(&matrix.vs, bounds, inside, millis(matrix.range)),
            );
        }
        Expr::Subquery(subquery) => {
            let offset = offset_ms(subquery.offset.as_ref());
            let span = millis(subquery.range);
            let inner = match at_ms(subquery.at.as_ref(), bounds.start, bounds.end) {
                Some(at) => Inside {
                    offset,
                    range: span,
                    at: Some(at),
                },
                None => Inside {
                    offset: inside.offset.saturating_add(offset),
                    range: inside.range.saturating_add(span),
                    at: inside.at,
                },
            };
            walk(&subquery.expr, bounds, inner, 0, found);
        }
        Expr::Aggregate(aggregate) => {
            walk(&aggregate.expr, bounds, inside, 0, found);
            if let Some(param) = &aggregate.param {
                walk(param, bounds, inside, 0, found);
            }
        }
        Expr::Unary(unary) => walk(&unary.expr, bounds, inside, 0, found),
        Expr::Paren(paren) => walk(&paren.expr, bounds, inside, 0, found),
        Expr::Binary(binary) => {
            walk(&binary.lhs, bounds, inside, 0, found);
            walk(&binary.rhs, bounds, inside, 0, found);
        }
        Expr::Call(call) => {
            for arg in &call.args.args {
                walk(arg, bounds, inside, 0, found);
            }
        }
        Expr::NumberLiteral(_) | Expr::StringLiteral(_) | Expr::Extension(_) => {}
    }
}

fn window(selector: &VectorSelector, bounds: &Bounds, inside: Inside, range: i64) -> (i64, i64) {
    let (mut start, mut end) = inside.at.map_or((bounds.start, bounds.end), |at| (at, at));
    if let Some(at) = at_ms(selector.at.as_ref(), bounds.start, bounds.end) {
        start = at;
        end = at;
    } else {
        start = start
            .saturating_sub(inside.offset)
            .saturating_sub(inside.range);
        end = end.saturating_sub(inside.offset);
    }
    let reach = if range == 0 { LOOKBACK_MS } else { range };
    let offset = offset_ms(selector.offset.as_ref());
    (
        start
            .saturating_sub(reach.saturating_sub(1))
            .saturating_sub(offset),
        end.saturating_sub(offset),
    )
}
