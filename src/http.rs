use core::fmt;

use crate::date::{DateTime, civil_from_days, split_days, time_of_day, weekday};

/// Length of an HTTP date such as `Sun, 06 Nov 1994 08:49:37 GMT`.
pub const HTTP_DATE_LEN: usize = 29;

// Names as little-endian words, so a lookup is one load. The tables are
// padded to a power of two and indexed with a mask, which drops the bounds
// check without unsafe.
const WEEKDAYS: [u32; 8] = [
    u32::from_le_bytes(*b"Sun,"),
    u32::from_le_bytes(*b"Mon,"),
    u32::from_le_bytes(*b"Tue,"),
    u32::from_le_bytes(*b"Wed,"),
    u32::from_le_bytes(*b"Thu,"),
    u32::from_le_bytes(*b"Fri,"),
    u32::from_le_bytes(*b"Sat,"),
    0,
];

const MONTHS: [u32; 16] = [
    0,
    u32::from_le_bytes(*b"Jan "),
    u32::from_le_bytes(*b"Feb "),
    u32::from_le_bytes(*b"Mar "),
    u32::from_le_bytes(*b"Apr "),
    u32::from_le_bytes(*b"May "),
    u32::from_le_bytes(*b"Jun "),
    u32::from_le_bytes(*b"Jul "),
    u32::from_le_bytes(*b"Aug "),
    u32::from_le_bytes(*b"Sep "),
    u32::from_le_bytes(*b"Oct "),
    u32::from_le_bytes(*b"Nov "),
    u32::from_le_bytes(*b"Dec "),
    0,
    0,
    0,
];

// Two ASCII digits for every number below 100, first digit in the low byte.
// The table from version 1 is back: splitting digits with multiplications
// (x * 103 >> 10 is x / 10) looks clever, but it put eighteen of them into
// one date and the CPU has one multiplier. Loads run two per cycle.
// Padded to 128 so that an index masked with & 127 needs no bounds check.
const DIGITS: [u16; 128] = {
    let mut table = [0u16; 128];
    let mut i = 0;
    while i < 100 {
        table[i] = (b'0' + (i / 10) as u8) as u16 | ((b'0' + (i % 10) as u8) as u16) << 8;
        i += 1;
    }
    table
};

#[inline(always)]
fn digits(x: u8) -> u64 {
    DIGITS[(x & 127) as usize] as u64
}

// Everything is assembled in integers and stored eight bytes at a time.

/// "HH:MM:SS", first character in the lowest byte.
#[inline(always)]
fn time_word(hour: u8, minute: u8, second: u8) -> u64 {
    const COLONS: u64 = (b':' as u64) << 16 | (b':' as u64) << 40;
    digits(hour) | digits(minute) << 24 | digits(second) << 48 | COLONS
}

/// "Sun, 06 " and "Nov 1994".
#[inline(always)]
fn date_words(year: i64, month: u8, day: u8, weekday: u8) -> (u64, u64) {
    let first = WEEKDAYS[(weekday & 7) as usize] as u64
        | (b' ' as u64) << 32
        | digits(day) << 40
        | (b' ' as u64) << 56;

    // IMF-fixdate has room for four digits. Other years keep their last four
    // rather than overrun the buffer; real clocks never get there.
    let year = if (0..=9999).contains(&year) {
        year as u32
    } else {
        year.rem_euclid(10_000) as u32
    };
    // Two 2-digit chunks, like in version 1. Only now somebody remembers why:
    // that is what the table holds.
    let hi = year / 100;
    let year = digits(hi as u8) | digits((year - hi * 100) as u8) << 16;
    let second = MONTHS[(month & 15) as usize] as u64 | year << 32;

    (first, second)
}

#[inline(always)]
fn store(buf: &mut [u8], at: usize, word: u64) {
    buf[at..at + 8].copy_from_slice(&word.to_le_bytes());
}

/// Writes `secs` as an HTTP date (the IMF-fixdate format of RFC 9110),
/// for example `Sun, 06 Nov 1994 08:49:37 GMT`.
///
/// Only the last four digits of years outside 0 to 9999 are written, since
/// the format has no room for more.
#[inline]
pub fn write_http_date(secs: i64, out: &mut [u8; HTTP_DATE_LEN]) {
    let dt = DateTime::from_unix(secs);
    let (first, second) = date_words(dt.year, dt.month, dt.day, dt.weekday);
    let time = time_word(dt.hour, dt.minute, dt.second);
    store(out, 0, first);
    store(out, 8, second);
    store(out, 16, time << 8 | b' ' as u64);
    // " GMT" is hardcoded because we don't do timezones here. Ain't nobody got
    // time for that. Bytes 21..24 get written twice, with the same values.
    store(
        out,
        21,
        time >> 32 | (u32::from_le_bytes(*b" GMT") as u64) << 32,
    );
}

const LINE: &[u8; 37] = b"Date: Thu, 01 Jan 1970 00:00:00 GMT\r\n";
const DATE_AT: usize = 6;
const TIME_AT: usize = DATE_AT + 17;

/// A formatted HTTP `Date` header that is rebuilt only when the second changes.
///
/// A server sends the same date in every response for a whole second, so it
/// pays to keep it formatted. When the second has not changed, [`update`]
/// is one clock read and one comparison. When it has, only the eight bytes
/// of `HH:MM:SS` are rewritten, and the rest only once a day.
///
/// Keep one per worker thread and copy [`header`] into responses.
///
/// [`update`]: HttpDate::update
/// [`header`]: HttpDate::header
#[derive(Clone)]
pub struct HttpDate {
    secs: i64,
    days: i64,
    line: [u8; 37],
}

impl HttpDate {
    /// The current time.
    pub fn now() -> HttpDate {
        HttpDate::at(crate::unix_time())
    }

    /// A fixed time, in seconds since the Unix epoch.
    pub fn at(secs: i64) -> HttpDate {
        let mut date = HttpDate {
            secs,
            // No timestamp maps to this day, so the date part gets written.
            days: i64::MAX,
            line: *LINE,
        };
        date.rebuild(secs);
        date
    }

    /// Reads the clock and rebuilds the text if the second has changed.
    /// Returns `true` if it did.
    #[inline]
    pub fn update(&mut self) -> bool {
        self.set(crate::unix_time())
    }

    /// Sets the time to `secs` and rebuilds the text if it differs from the
    /// current one. Returns `true` if it did.
    #[inline]
    pub fn set(&mut self, secs: i64) -> bool {
        if secs == self.secs {
            return false;
        }
        self.rebuild(secs);
        true
    }

    #[inline(never)]
    fn rebuild(&mut self, secs: i64) {
        let (days, secs_of_day) = split_days(secs);
        if days != self.days {
            let (year, month, day) = civil_from_days(days);
            let (first, second) = date_words(year, month, day, weekday(days));
            store(&mut self.line, DATE_AT, first);
            store(&mut self.line, DATE_AT + 8, second);
            self.days = days;
        }
        let (hour, minute, second) = time_of_day(secs_of_day);
        store(&mut self.line, TIME_AT, time_word(hour, minute, second));
        self.secs = secs;
    }

    /// The date alone, e.g. `Sun, 06 Nov 1994 08:49:37 GMT`.
    #[inline]
    pub fn as_bytes(&self) -> &[u8; HTTP_DATE_LEN] {
        self.line[DATE_AT..DATE_AT + HTTP_DATE_LEN]
            .try_into()
            .unwrap()
    }

    /// The whole header line, `Date: Sun, 06 Nov 1994 08:49:37 GMT\r\n`.
    #[inline]
    pub fn header(&self) -> &[u8; 37] {
        &self.line
    }

    /// The time this date was built from, in seconds since the Unix epoch.
    #[inline]
    pub fn timestamp(&self) -> i64 {
        self.secs
    }
}

impl Default for HttpDate {
    fn default() -> HttpDate {
        HttpDate::now()
    }
}

impl fmt::Display for HttpDate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(core::str::from_utf8(self.as_bytes()).map_err(|_| fmt::Error)?)
    }
}

impl fmt::Debug for HttpDate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "HttpDate({self})")
    }
}
