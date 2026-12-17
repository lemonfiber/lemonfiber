//! The bounds one run is held to, and how it loads and gathers series.

use super::*;

#[test]
fn an_evaluation_past_its_deadline_or_its_samples_is_refused() {
    let memory = store();
    let now = Instant::now();
    let later = now + Duration::from_secs(60);
    let late = run(
        &memory,
        100,
        now.checked_sub(Duration::from_secs(1)).unwrap_or(now),
    );
    let evaluator = Evaluator {
        run: &late,
        start: 0,
        end: 0,
        interval: 1,
    };
    let refusal = evaluator.eval(&parsed("1")).err();
    assert_eq!(refusal.map(|refused| refused.fault), Some(Fault::Timeout));
    let few = Memory(vec![stored(
        &[("__name__", "v")],
        &[(0, 1.0), (1, 2.0), (2, 3.0)],
    )]);
    let answer = Query::parse("v[5m]").and_then(|query| query.instant(&few, 2000));
    assert!(answer.is_ok());
    let message = "query processing would load too many samples into memory in query execution";
    let matrix = parsed("v[5m]");
    let wide = Run {
        windows: crate::query::reach::windows(&matrix, 2000, 2000),
        ..run(&few, 2, later)
    };
    let evaluator = Evaluator {
        run: &wide,
        start: 2000,
        end: 2000,
        interval: 1,
    };
    assert_eq!(
        evaluator
            .eval(&matrix)
            .err()
            .map(|refused| refused.message)
            .as_deref(),
        Some(message)
    );
    let counted = run(&few, 1, later);
    let evaluator = Evaluator {
        run: &counted,
        start: 0,
        end: 2000,
        interval: 1000,
    };
    assert_eq!(
        evaluator
            .eval(&parsed("1"))
            .err()
            .map(|refused| refused.message)
            .as_deref(),
        Some(message)
    );
}

#[test]
fn a_selector_is_loaded_once_a_run() {
    let memory = store();
    let expr = parsed("temperature");
    let windows = crate::query::reach::windows(&expr, 0, 0);
    let once = Run {
        windows,
        ..run(&memory, 1000, Instant::now() + Duration::from_secs(60))
    };
    let evaluator = Evaluator {
        run: &once,
        start: 0,
        end: 0,
        interval: 1,
    };
    let Expr::VectorSelector(selector) = &expr else {
        return;
    };
    let first = crate::query::select::loaded(&evaluator, selector).map(|series| series.len());
    let second = crate::query::select::loaded(&evaluator, selector).map(|series| series.len());
    assert_eq!((first, second), (Ok(2), Ok(2)));
    assert_eq!(once.samples.get(), 2);
}

#[test]
fn a_range_selector_is_refused_over_more_than_one_step() {
    let memory = store();
    let ranged_run = run(&memory, 1000, Instant::now() + Duration::from_secs(60));
    let evaluator = Evaluator {
        run: &ranged_run,
        start: 0,
        end: 60_000,
        interval: 60_000,
    };
    assert_eq!(
        evaluator
            .eval(&parsed("temperature[1m]"))
            .err()
            .map(|refused| refused.message)
            .as_deref(),
        Some("cannot do range evaluation of matrix selector")
    );
    assert_eq!(
        evaluator
            .series(&parsed("\"text\""))
            .err()
            .map(|refused| refused.message)
            .as_deref(),
        Some("expected a series, got a string")
    );
    let empty = Evaluator {
        run: &ranged_run,
        start: 60_000,
        end: 59_999,
        interval: 60_000,
    };
    assert_eq!(empty.step_count(), 0);
    assert_eq!(empty.steps().count(), 0);
}

#[test]
fn range_functions_called_without_a_range_answer_nothing() {
    let memory = store();
    let plain = run(&memory, 1000, Instant::now() + Duration::from_secs(60));
    let evaluator = Evaluator {
        run: &plain,
        start: 0,
        end: 0,
        interval: 1,
    };
    let one = parsed("1");
    assert_eq!(
        crate::query::over_time::evaluate(&evaluator, "rate", &[]).map(|series| series.len()),
        Ok(0)
    );
    assert_eq!(
        crate::query::over_time::evaluate(&evaluator, "rate", &[&one])
            .err()
            .map(|refused| refused.message)
            .as_deref(),
        Some("expected a range")
    );
    assert_eq!(
        crate::query::over_time::evaluate(&evaluator, "mystery", &[&one])
            .err()
            .map(|refused| refused.message)
            .as_deref(),
        Some("function \"mystery\" is not evaluated")
    );
    let Expr::Call(call) = parsed("abs(1)") else {
        return;
    };
    let renamed = promql_parser::parser::Call {
        func: promql_parser::parser::Function {
            name: "mystery",
            ..call.func.clone()
        },
        args: call.args.clone(),
    };
    assert_eq!(
        crate::query::functions::evaluate(&evaluator, &renamed)
            .err()
            .map(|refused| refused.message)
            .as_deref(),
        Some("function \"mystery\" is not evaluated")
    );
}

#[test]
fn gathered_series_refuse_two_samples_of_one_labelset_at_one_step() {
    let sample = |value| Sample {
        labels: labels(&[("a", "b")]),
        at_ms: 0,
        value,
    };
    let mut gathered = Gathered::default();
    assert!(gathered.add(0, vec![sample(1.0)]).is_ok());
    assert!(gathered.add(1, vec![sample(2.0)]).is_ok());
    assert!(gathered.add(1, vec![sample(3.0)]).is_err());
    let series = |points: &[(i64, f64)]| Series {
        labels: labels(&[("a", "b")]),
        points: points
            .iter()
            .map(|&(at_ms, value)| Point { at_ms, value })
            .collect(),
    };
    assert_eq!(
        merged(vec![series(&[(2, 1.0)]), series(&[(1, 2.0)])]).map(|out| out.len()),
        Ok(1)
    );
    assert!(merged(vec![series(&[(1, 1.0)]), series(&[(1, 2.0)])]).is_err());
}
