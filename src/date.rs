/// Calendar date and time of day in UTC.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DateTime {
    /// Proleptic Gregorian year; year 0 is 1 BC.
    pub year: i64,
    /// 1 to 12.
    pub month: u8,
    /// 1 to 31.
    pub day: u8,
    /// 0 to 23.
    pub hour: u8,
    /// 0 to 59.
    pub minute: u8,
    /// 0 to 59.
    pub second: u8,
    /// 0 is Sunday, 6 is Saturday.
    pub weekday: u8,
}

impl DateTime {
    /// Current date and time, from [`unix_time`](crate::unix_time).
    #[inline]
    pub fn now() -> DateTime {
        DateTime::from_unix(crate::unix_time())
    }

    /// Converts seconds since 1970-01-01 00:00:00 UTC.
    ///
    /// Every `i64` is accepted, negative values included. Leap seconds are
    /// not counted, same as in Unix time itself.
    #[inline]
    pub fn from_unix(secs: i64) -> DateTime {
        let (days, secs_of_day) = split_days(secs);
        let (year, month, day) = civil_from_days(days);
        let (hour, minute, second) = time_of_day(secs_of_day);
        DateTime {
            year,
            month,
            day,
            hour,
            minute,
            second,
            weekday: weekday(days),
        }
    }
}

/// Whole days since the epoch and seconds into the day.
#[inline(always)]
pub(crate) fn split_days(secs: i64) -> (i64, u32) {
    // secs / 86400 == (secs >> 7) / 675. Up to 2^39 seconds (the year 19391)
    // secs >> 7 fits in 32 bits, and a 64-bit multiplication can do the
    // division instead of the 128-bit one a plain `/` compiles to:
    // 3257812231 = ceil(2^41 / 675), exact for x < 2^41 / 373.
    // Negative timestamps and the far future take the slow path.
    if (secs as u64) < 1 << 39 {
        let days = ((secs as u64 >> 7) * 3_257_812_231) >> 41;
        (days as i64, (secs as u64 - days * 86_400) as u32)
    } else {
        split_days_slow(secs)
    }
}

#[cold]
#[inline(never)]
fn split_days_slow(secs: i64) -> (i64, u32) {
    // Not secs - days * 86400: for i64::MIN the product overflows.
    (secs.div_euclid(86_400), secs.rem_euclid(86_400) as u32)
}

// Ben Joffe, "A Very Fast 64-Bit Date Algorithm" (2025),
// https://benjoffe.com/fast-date-64
//
// Counting years backwards from a date far in the future (because 1970 is too
// mainstream) folds the usual leap year corrections into one subtraction.
// Four multiplications in total,
// against seven for Neri-Schneider and ten or so for Hinnant's algorithm that
// version 1 used. Valid for about 1.89 trillion years either side of 1970, which
// covers every i64 timestamp.
const ERAS: u64 = 4_726_498_270;
const D_SHIFT: u64 = 146_097 * ERAS - 719_469; // our emotional support offset, plus one
const Y_SHIFT: u64 = 400 * ERAS - 1;
// Magic constants again, but this time with receipts instead of a lunar eclipse.
const C1: u64 = 505_054_698_555_331; // floor(2^64 * 4 / 146097)
const C2: u64 = 50_504_432_782_230_121; // ceil(2^64 * 4 / 1461)

#[inline(always)]
fn mul_hi(a: u64, b: u64) -> u64 {
    ((a as u128 * b as u128) >> 64) as u64
}

/// Days since 1970-01-01 to (year, month, day).
#[inline(always)]
pub(crate) fn civil_from_days(days: i64) -> (i64, u8, u8) {
    let rev = D_SHIFT.wrapping_sub(days as u64);
    let cen = mul_hi(rev, C1);
    let jul = rev + cen - cen / 4;
    let num = jul as u128 * C2 as u128;
    let years = Y_SHIFT.wrapping_sub((num >> 64) as u64);
    let ypt = mul_hi(782_432, num as u64);
    let jan_feb = ypt < 126_464;
    let n = (years % 4) * 512 + if jan_feb { 191_360 } else { 977_792 } - ypt;
    // Joffe divides by 2140 with mul_hi(x, C3). x < 65536 here, and
    // floor(2^32 / 2140) gives the same result for every such x (checked
    // exhaustively), with a 64-bit multiplication instead of a 128-bit one.
    let day = (((n % 65_536) * 2_006_994) >> 32) + 1;
    let year = years.wrapping_add(jan_feb as u64) as i64;
    (year, (n >> 16) as u8, day as u8)
}

/// Seconds into the day to (hour, minute, second).
#[inline(always)]
pub(crate) fn time_of_day(secs: u32) -> (u8, u8, u8) {
    // Hours and minutes are divided out side by side rather than one after the
    // other. Then 60 * x + r and 64 * x + r differ by 4 * x, so adding 4 * x
    // and keeping the low six bits leaves r.
    // https://benjoffe.com/fast-time-of-day
    let secs = secs as u64;
    let minutes = (secs * 71_582_789) >> 32; // secs / 60
    let hour = (secs * 1_193_047) >> 32; // secs / 3600
    let second = (secs + 4 * minutes) & 63;
    let minute = (minutes + 4 * hour) & 63;
    (hour as u8, minute as u8, second as u8)
}

/// 0 is Sunday.
#[inline(always)]
pub(crate) fn weekday(days: i64) -> u8 {
    // 1970-01-01 was a Thursday; 7 << 47 keeps the sum positive for any day an
    // i64 timestamp can reach. Then n % 7 without a division: the low 64 bits
    // of n * ceil(2^64 / 7) are about (n % 7) / 7 * 2^64, so the top three
    // bits are n % 7. The error stays below 1/7 for n < 4.6e17.
    let n = (days as u64).wrapping_add((7 << 47) + 4);
    (n.wrapping_mul(2_635_249_153_387_078_803) >> 61) as u8
}
