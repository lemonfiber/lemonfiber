use super::{framed, Day, Point, Written, MOST_AHEAD_MS, MOST_BEHIND_MS, MOST_SERIES, STALE};
use crate::labels::{Labels, NAME};

fn series(name: &str, pairs: &[(&str, &str)]) -> Labels {
    std::iter::once((NAME, name))
        .chain(pairs.iter().copied())
        .map(|(label, value)| (label.to_owned(), value.to_owned()))
        .collect()
}

fn sample(labels: &Labels, value: f64) -> (Labels, f64, Option<i64>) {
    (labels.clone(), value, None)
}

fn bits(points: &[Point]) -> Vec<(i64, u64)> {
    points
        .iter()
        .map(|point| (point.at_ms, point.value.to_bits()))
        .collect()
}

fn held(day: &Day) -> Vec<(Labels, Vec<(i64, u64)>)> {
    day.series()
        .map(|(labels, points)| (labels.clone(), bits(points)))
        .collect()
}

#[test]
fn what_each_scrape_appends_reads_back_exactly_as_it_was_written() {
    let queue = series("queue_total", &[("job", "sonarr")]);
    let ratio = series("ratio", &[]);
    let mut day = Day::default();
    let mut file = Vec::new();
    let values = [
        (1_000, 3.0, 0.5),
        (31_000, 3.0, 0.5),
        (61_000, 7.0, -0.0),
        (91_000, -2.0, f64::NAN),
        (121_000, 9e18, f64::INFINITY),
    ];
    for (at, whole, fraction) in values {
        let (block, written) = day.block(at, &[sample(&queue, whole), sample(&ratio, fraction)]);
        assert_eq!(written, Written::default());
        file.extend(block);
    }
    assert_eq!(day.whole(), file.len());
    let read = Day::read(&file);
    assert_eq!(read.whole(), file.len());
    assert_eq!(held(&read), held(&day));
    assert_eq!(
        held(&read).first().map(|(_, points)| points.clone()),
        Some(
            values
                .iter()
                .map(|(at, whole, _)| (*at, whole.to_bits()))
                .collect()
        )
    );
    assert_eq!(
        held(&read).get(1).map(|(_, points)| points.clone()),
        Some(
            values
                .iter()
                .map(|(at, _, fraction)| (*at, fraction.to_bits()))
                .collect()
        )
    );
    assert_eq!(read.last_scrape(), Some(121_000));
}

#[test]
fn a_value_that_did_not_change_costs_a_byte_and_a_whole_step_a_few() {
    let counter = series("c", &[]);
    let mut day = Day::default();
    let (first, _) = day.block(1_000, &[sample(&counter, 41.5)]);
    let (same, _) = day.block(31_000, &[sample(&counter, 41.5)]);
    let (_, _) = day.block(61_000, &[sample(&counter, 100.0)]);
    let (step, _) = day.block(91_000, &[sample(&counter, 101.0)]);
    assert!(same.len() < first.len(), "{same:?} {first:?}");
    assert!(step.len() <= same.len() + 1, "{step:?} {same:?}");
}

#[test]
fn a_block_cut_short_or_changed_is_not_read_and_the_whole_ones_before_it_are() {
    let one = series("m", &[]);
    let mut day = Day::default();
    let (first, _) = day.block(1_000, &[sample(&one, 1.0)]);
    let (second, _) = day.block(31_000, &[sample(&one, 2.0)]);
    let whole = first.len();
    let mut cut = first.clone();
    cut.extend(second.get(..second.len() - 1).unwrap_or_default());
    let read = Day::read(&cut);
    assert_eq!(read.whole(), whole);
    assert_eq!(
        held(&read),
        vec![(one.clone(), vec![(1_000, 1.0_f64.to_bits())])]
    );
    let mut changed = first.clone();
    changed.extend(&second);
    if let Some(byte) = changed.get_mut(whole + 6) {
        *byte ^= 0x01;
    }
    assert_eq!(Day::read(&changed).whole(), whole);
    assert_eq!(Day::read(&[]).whole(), 0);
    assert_eq!(Day::read(&[1, 0]).whole(), 0);
}

#[test]
fn a_series_a_scrape_no_longer_reads_is_marked_stale_once() {
    let kept = series("kept", &[]);
    let gone = series("gone", &[]);
    let mut day = Day::default();
    let mut file = Vec::new();
    for (at, samples) in [
        (1_000, vec![sample(&kept, 1.0), sample(&gone, 1.0)]),
        (31_000, vec![sample(&kept, 1.0)]),
        (61_000, vec![sample(&kept, 1.0)]),
        (91_000, vec![sample(&kept, 1.0), sample(&gone, 5.0)]),
        (121_000, vec![]),
    ] {
        file.extend(day.block(at, &samples).0);
    }
    let read = Day::read(&file);
    let points: Vec<_> = read.series().map(|(_, points)| points.to_vec()).collect();
    let stale = |points: &[Point]| -> Vec<i64> {
        points
            .iter()
            .filter(|point| point.is_stale())
            .map(|point| point.at_ms)
            .collect()
    };
    assert_eq!(points.first().map(|kept| stale(kept)), Some(vec![121_000]));
    assert_eq!(
        points.get(1).map(|gone| stale(gone)),
        Some(vec![31_000, 121_000])
    );
    assert_eq!(f64::from_bits(STALE).to_bits(), STALE);
}

#[test]
fn a_time_the_exporter_carries_is_kept_and_one_out_of_order_is_refused_and_counted() {
    let one = series("m", &[]);
    let mut day = Day::default();
    let mut file = Vec::new();
    let (block, written) = day.block(10_000, &[(one.clone(), 1.0, Some(9_500))]);
    assert_eq!(written, Written::default());
    file.extend(block);
    let (block, written) = day.block(
        40_000,
        &[(one.clone(), 2.0, Some(9_000)), (one.clone(), 3.0, None)],
    );
    assert_eq!(
        written,
        Written {
            out_of_order: 1,
            ..Written::default()
        }
    );
    file.extend(block);
    let (block, written) = day.block(70_000, &[sample(&one, 4.0), sample(&one, 5.0)]);
    assert_eq!(written.out_of_order, 1);
    file.extend(block);
    assert_eq!(
        held(&Day::read(&file)),
        vec![(
            one,
            vec![
                (9_500, 1.0_f64.to_bits()),
                (40_000, 3.0_f64.to_bits()),
                (70_000, 4.0_f64.to_bits())
            ]
        )]
    );
}

#[test]
fn a_day_holds_at_most_its_series_and_drops_and_counts_the_rest() {
    let many: Vec<_> = (0..=MOST_SERIES)
        .map(|index| sample(&series("m", &[("n", &index.to_string())]), 1.0))
        .collect();
    let mut day = Day::default();
    let (block, written) = day.block(1_000, &many);
    assert_eq!(written.dropped, 1);
    let (more, written) = day.block(31_000, &[sample(&series("late", &[]), 1.0)]);
    assert_eq!(written.dropped, 1);
    let mut file = block;
    file.extend(more);
    let read = Day::read(&file);
    assert_eq!(read.series().count(), MOST_SERIES);
    assert_eq!(read.dropped(), 2);
}

#[test]
fn a_time_the_exporter_carries_too_far_from_its_scrape_is_refused_and_counted() {
    let one = series("m", &[]);
    let at = 1_700_000_000_000;
    let mut day = Day::default();
    let mut file = Vec::new();
    let refused = [
        i64::MIN,
        i64::MAX,
        at - MOST_BEHIND_MS - 1,
        at + MOST_AHEAD_MS + 1,
    ];
    for own in refused {
        let (block, written) = day.block(at, &[(one.clone(), 1.0, Some(own))]);
        assert_eq!(
            written,
            Written {
                out_of_bounds: 1,
                ..Written::default()
            },
            "{own}"
        );
        file.extend(block);
    }
    assert_eq!(day.series().count(), 0);
    let (block, written) = day.block(
        at + 100,
        &[(one.clone(), 2.0, Some(at + 100 - MOST_BEHIND_MS))],
    );
    assert_eq!(written, Written::default());
    file.extend(block);
    let (block, written) = day.block(
        at + 200,
        &[(one.clone(), 3.0, Some(at + 200 + MOST_AHEAD_MS))],
    );
    assert_eq!(written, Written::default());
    file.extend(block);
    assert_eq!(
        held(&Day::read(&file)),
        vec![(
            one,
            vec![
                (at + 100 - MOST_BEHIND_MS, 2.0_f64.to_bits()),
                (at + 200 + MOST_AHEAD_MS, 3.0_f64.to_bits())
            ]
        )]
    );
}

#[test]
fn a_scrape_time_far_from_the_one_before_is_held_and_read_back() {
    let one = series("m", &[]);
    let mut day = Day::default();
    let mut file = Vec::new();
    for at in [i64::MAX, i64::MIN, 0] {
        file.extend(day.block(at, &[sample(&one, 1.0)]).0);
    }
    let read = Day::read(&file);
    assert_eq!(read.whole(), file.len());
    assert_eq!(read.last_scrape(), Some(0));
}

#[test]
fn a_block_whose_checksum_holds_but_whose_payload_is_no_block_is_not_read() {
    for payload in [
        vec![0, 0, 1, 0, 1, 0, 0x7f],
        vec![0, 0, 0, 0, 9],
        vec![0x80; 10],
    ] {
        assert_eq!(Day::read(&framed(&payload)).whole(), 0, "{payload:?}");
    }
    assert_eq!(Day::read(&framed(&[0, 0, 0, 0])).whole(), 12);
}

#[test]
fn a_series_names_itself_under_the_name_label_or_not_at_all() {
    assert_eq!(
        crate::labels::name(&series("queue_total", &[])),
        Some("queue_total")
    );
    assert_eq!(crate::labels::name(&Labels::new()), None);
}
