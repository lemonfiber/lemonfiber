//! The date functions: a part of a UTC date and time, of each sample's value read as
//! seconds since the epoch, or of the step where there is no argument.

use super::eval::constant;
use super::functions::whole_seconds;
use super::value::{nameless, Sample};

/// A UTC date and time, broken into the parts the date functions answer.
pub(crate) struct Civil {
    year: i128,
    month: i128,
    day: i128,
    hour: i128,
    minute: i128,
    weekday: i128,
    yearday: i128,
}

const SECONDS_A_DAY: i128 = 86_400;

/// Days since the epoch of a proleptic Gregorian date.
fn days_from_civil(year: i128, month: i128, day: i128) -> i128 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let of_era = year - era * 400;
    let shifted = if month > 2 { month - 3 } else { month + 9 };
    let of_year = (153 * shifted + 2) / 5 + day - 1;
    let of_era_days = of_era * 365 + of_era / 4 - of_era / 100 + of_year;
    era * 146_097 + of_era_days - 719_468
}

impl Civil {
    /// The date and time `seconds` after the epoch.
    pub(crate) fn at(seconds: i128) -> Self {
        let days = seconds.div_euclid(SECONDS_A_DAY);
        let of_day = seconds.rem_euclid(SECONDS_A_DAY);
        let z = days + 719_468;
        let era = z.div_euclid(146_097);
        let of_era = z - era * 146_097;
        let year_of_era = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
        let of_year = of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
        let shifted = (5 * of_year + 2) / 153;
        let day = of_year - (153 * shifted + 2) / 5 + 1;
        let month = if shifted < 10 {
            shifted + 3
        } else {
            shifted - 9
        };
        let year = year_of_era + era * 400 + i128::from(month <= 2);
        Self {
            year,
            month,
            day,
            hour: of_day / 3600,
            minute: of_day % 3600 / 60,
            weekday: (days + 4).rem_euclid(7),
            yearday: days - days_from_civil(year, 1, 1) + 1,
        }
    }

    fn days_in_month(&self) -> i128 {
        let (next_year, next_month) = if self.month == 12 {
            (self.year + 1, 1)
        } else {
            (self.year, self.month + 1)
        };
        days_from_civil(next_year, next_month, 1) - days_from_civil(self.year, self.month, 1)
    }
}

#[expect(
    clippy::cast_precision_loss,
    reason = "a date part is far smaller than a float holds exactly"
)]
const fn float(value: i128) -> f64 {
    value as f64
}

/// The part of a date the function `name` answers.
pub(crate) fn part(name: &str) -> Option<fn(&Civil) -> f64> {
    Some(match name {
        "days_in_month" => |civil| float(civil.days_in_month()),
        "day_of_month" => |civil| float(civil.day),
        "day_of_week" => |civil| float(civil.weekday),
        "day_of_year" => |civil| float(civil.yearday),
        "hour" => |civil| float(civil.hour),
        "minute" => |civil| float(civil.minute),
        "month" => |civil| float(civil.month),
        "year" => |civil| float(civil.year),
        _ => return None,
    })
}

/// What a date function answers at the step `at`.
pub(crate) fn dated(part: fn(&Civil) -> f64, at: i64, vectors: &[Vec<Sample>]) -> Vec<Sample> {
    let Some(vector) = vectors.first() else {
        return vec![constant(part(&Civil::at(i128::from(at.div_euclid(1000)))))];
    };
    vector
        .iter()
        .map(|sample| Sample {
            labels: nameless(sample.labels.clone()),
            at_ms: sample.at_ms,
            value: part(&Civil::at(i128::from(whole_seconds(sample.value)))),
        })
        .collect()
}
