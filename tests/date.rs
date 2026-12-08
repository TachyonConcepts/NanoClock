use nano_clock::DateTime;

fn dt(year: i64, month: u8, day: u8, hour: u8, minute: u8, second: u8, weekday: u8) -> DateTime {
    DateTime {
        year,
        month,
        day,
        hour,
        minute,
        second,
        weekday,
    }
}

#[test]
fn known_dates() {
    assert_eq!(DateTime::from_unix(0), dt(1970, 1, 1, 0, 0, 0, 4));
    assert_eq!(DateTime::from_unix(-1), dt(1969, 12, 31, 23, 59, 59, 3));
    assert_eq!(
        DateTime::from_unix(784_111_777),
        dt(1994, 11, 6, 8, 49, 37, 0)
    );
    assert_eq!(
        DateTime::from_unix(951_782_400),
        dt(2000, 2, 29, 0, 0, 0, 2)
    );
    assert_eq!(
        DateTime::from_unix(2_147_483_648),
        dt(2038, 1, 19, 3, 14, 8, 2)
    );
    assert_eq!(
        DateTime::from_unix(4_107_456_000),
        dt(2100, 2, 28, 0, 0, 0, 0)
    );
    assert_eq!(
        DateTime::from_unix(4_107_542_400),
        dt(2100, 3, 1, 0, 0, 0, 1)
    );
    assert_eq!(
        DateTime::from_unix(253_402_300_799),
        dt(9999, 12, 31, 23, 59, 59, 5)
    );
    assert_eq!(
        DateTime::from_unix(-62_135_596_800),
        dt(1, 1, 1, 0, 0, 0, 1)
    );
}

fn is_leap(year: i64) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

fn days_in_month(year: i64, month: u8) -> u8 {
    match month {
        2 if is_leap(year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

// Walks day by day and checks that every date follows the one before,
// using nothing but the leap year rule. Together with known_dates this pins
// down the whole range walked.
#[test]
fn consecutive_days() {
    let first = -2_000_000i64;
    let mut prev = DateTime::from_unix(first * 86_400);
    for days in first + 1..2_000_000 {
        let mut next = prev;
        next.weekday = (prev.weekday + 1) % 7;
        if prev.day < days_in_month(prev.year, prev.month) {
            next.day += 1;
        } else if prev.month < 12 {
            next.day = 1;
            next.month += 1;
        } else {
            next.day = 1;
            next.month = 1;
            next.year += 1;
        }
        let cur = DateTime::from_unix(days * 86_400);
        assert_eq!(cur, next, "day {days}");
        prev = cur;
    }
}

#[test]
fn every_second_of_a_day() {
    for start in [-86_400 * 1_000, -86_400, 0, 86_400 * 20_000] {
        for s in 0..86_400 {
            let t = DateTime::from_unix(start + s);
            let expected = ((s / 3600) as u8, (s / 60 % 60) as u8, (s % 60) as u8);
            assert_eq!((t.hour, t.minute, t.second), expected, "second {s}");
        }
    }
}

// Howard Hinnant's legendary algorithm, written for clarity. Version 1 of the
// crate was built on it; it has retired to be the second opinion for the whole
// i64 range. Thanks, Howard.
fn reference(secs: i64) -> DateTime {
    let days = secs.div_euclid(86_400);
    let sod = secs.rem_euclid(86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + (month <= 2) as i64;
    dt(
        year,
        month as u8,
        day as u8,
        (sod / 3600) as u8,
        (sod / 60 % 60) as u8,
        (sod % 60) as u8,
        (days + 4).rem_euclid(7) as u8,
    )
}

#[test]
fn whole_i64_range() {
    let mut x = 0x9E37_79B9_7F4A_7C15u64;
    for _ in 0..2_000_000 {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        let secs = x as i64;
        assert_eq!(DateTime::from_unix(secs), reference(secs), "secs {secs}");
    }
    let edges = [
        i64::MIN,
        i64::MIN + 1,
        i64::MAX - 1,
        i64::MAX,
        -86_401,
        -86_400,
        -86_399,
        // where the fast path for splitting off days ends
        (1 << 39) - 86_401,
        (1 << 39) - 1,
        1 << 39,
    ];
    for secs in edges {
        assert_eq!(DateTime::from_unix(secs), reference(secs), "secs {secs}");
    }
}

#[test]
fn now_is_sane() {
    let now = DateTime::now();
    assert!((2025..2200).contains(&now.year));
}
