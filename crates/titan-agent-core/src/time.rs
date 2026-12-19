//! Relative times shown in the interface ("hace 3 min").

/// Formats the time elapsed from `since_ms` to `now_ms` in Spanish.
pub fn ago(since_ms: i64, now_ms: i64) -> String {
    let seconds = ((now_ms - since_ms).max(0)) / 1000;
    match seconds {
        0..=9 => "ahora".to_string(),
        10..=59 => format!("hace {seconds} s"),
        60..=3599 => format!("hace {} min", seconds / 60),
        3600..=86_399 => format!("hace {} h", seconds / 3600),
        _ => format!("hace {} d", seconds / 86_400),
    }
}

const MONTHS: [&str; 12] = [
    "ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sep", "oct", "nov", "dic",
];

/// The day of `at_ms` as the history shows it, in local time (`offset_s`
/// east of UTC): «hoy 18:40», «ayer 09:05», «16 dic» or, another year,
/// «16 dic 2025».
pub fn day_label(at_ms: i64, now_ms: i64, offset_s: i64) -> String {
    let local = |ms: i64| ms.div_euclid(1000) + offset_s;
    let (at, now) = (local(at_ms), local(now_ms));
    let (day, today) = (at.div_euclid(86_400), now.div_euclid(86_400));
    let clock = || {
        let minutes = at.rem_euclid(86_400) / 60;
        format!("{:02}:{:02}", minutes / 60, minutes % 60)
    };
    if day == today {
        return format!("hoy {}", clock());
    }
    if day == today - 1 {
        return format!("ayer {}", clock());
    }
    let (year, month, date) = civil(day);
    let month = MONTHS[(month - 1) as usize];
    if year == civil(today).0 {
        format!("{date} {month}")
    } else {
        format!("{date} {month} {year}")
    }
}

/// Year, month and day of a day counted from 1970-01-01 (H. Hinnant's
/// `civil_from_days`).
fn civil(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

#[cfg(test)]
mod day_tests {
    use super::day_label;

    // 2026-12-19 10:00:00 UTC.
    const NOW: i64 = 1_797_674_400_000;
    const HOUR: i64 = 3_600_000;

    #[test]
    fn today_yesterday_and_older_days() {
        assert_eq!(day_label(NOW - HOUR, NOW, 3600), "hoy 10:00");
        assert_eq!(day_label(NOW - 16 * HOUR, NOW, 3600), "ayer 19:00");
        assert_eq!(day_label(NOW - 3 * 24 * HOUR, NOW, 3600), "16 dic");
        assert_eq!(day_label(NOW - 365 * 24 * HOUR, NOW, 0), "19 dic 2025");
        // Just past local midnight it is another day.
        assert_eq!(day_label(NOW - 10 * HOUR - 60_000, NOW, 0), "ayer 23:59");
        assert_eq!(day_label(NOW - 10 * HOUR - 60_000, NOW, 3600), "hoy 00:59");
    }
}
