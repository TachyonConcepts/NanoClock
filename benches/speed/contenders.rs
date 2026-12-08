// Everything nano_clock is compared against, wrapped to the same shape.
// The benchmark and tests/contenders.rs (which checks that they all give the
// same answers) both use this file, so what gets measured is what gets checked.
//
// Each crate is used the fastest way its API allows: format descriptions
// built at compile time, output into a stack buffer, no Strings.

#![allow(dead_code)]

use std::io::Write as _;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// (year, month, day, hour, minute, second, weekday), weekday 0 is Sunday.
pub type Fields = (i64, u8, u8, u8, u8, u8, u8);

pub fn nano_clock_fields(t: i64) -> Fields {
    let d = nano_clock::DateTime::from_unix(t);
    (
        d.year, d.month, d.day, d.hour, d.minute, d.second, d.weekday,
    )
}

pub fn datealgo_fields(t: i64) -> Fields {
    let (days, hour, minute, second) = datealgo::secs_to_dhms(t);
    let (year, month, day) = datealgo::rd_to_date(days);
    // datealgo counts weekdays from 1 = Monday to 7 = Sunday.
    let weekday = datealgo::rd_to_weekday(days) % 7;
    (year as i64, month, day, hour, minute, second, weekday)
}

pub fn chrono_fields(t: i64) -> Fields {
    use chrono::{Datelike, Timelike};
    let d = chrono::DateTime::from_timestamp(t, 0).unwrap();
    (
        d.year() as i64,
        d.month() as u8,
        d.day() as u8,
        d.hour() as u8,
        d.minute() as u8,
        d.second() as u8,
        d.weekday().num_days_from_sunday() as u8,
    )
}

pub fn time_fields(t: i64) -> Fields {
    let d = time::OffsetDateTime::from_unix_timestamp(t).unwrap();
    (
        d.year() as i64,
        d.month() as u8,
        d.day(),
        d.hour(),
        d.minute(),
        d.second(),
        d.weekday().number_days_from_sunday(),
    )
}

pub fn jiff_fields(t: i64) -> Fields {
    let d = jiff::tz::Offset::UTC.to_datetime(jiff::Timestamp::from_second(t).unwrap());
    (
        d.year() as i64,
        d.month() as u8,
        d.day() as u8,
        d.hour() as u8,
        d.minute() as u8,
        d.second() as u8,
        d.weekday().to_sunday_zero_offset() as u8,
    )
}

pub fn nano_clock_http(t: i64, out: &mut [u8; 29]) {
    nano_clock::write_http_date(t, out);
}

pub fn date_header_http(t: i64, out: &mut [u8; 29]) {
    date_header::format(t as u64, out).unwrap();
}

pub fn httpdate_http(t: i64, out: &mut [u8; 29]) {
    let date = httpdate::HttpDate::from(UNIX_EPOCH + Duration::from_secs(t as u64));
    write!(&mut out[..], "{date}").unwrap();
}

const CHRONO_HTTP: &[chrono::format::Item<'static>] = {
    use chrono::format::{Fixed, Item, Numeric, Pad};
    &[
        Item::Fixed(Fixed::ShortWeekdayName),
        Item::Literal(", "),
        Item::Numeric(Numeric::Day, Pad::Zero),
        Item::Literal(" "),
        Item::Fixed(Fixed::ShortMonthName),
        Item::Literal(" "),
        Item::Numeric(Numeric::Year, Pad::Zero),
        Item::Literal(" "),
        Item::Numeric(Numeric::Hour, Pad::Zero),
        Item::Literal(":"),
        Item::Numeric(Numeric::Minute, Pad::Zero),
        Item::Literal(":"),
        Item::Numeric(Numeric::Second, Pad::Zero),
        Item::Literal(" GMT"),
    ]
};

pub fn chrono_http(t: i64, out: &mut [u8; 29]) {
    let d = chrono::DateTime::from_timestamp(t, 0).unwrap();
    write!(&mut out[..], "{}", d.format_with_items(CHRONO_HTTP.iter())).unwrap();
}

pub fn time_http(t: i64, out: &mut [u8; 29]) {
    let format = time::macros::format_description!(
        "[weekday repr:short], [day] [month repr:short] [year] [hour]:[minute]:[second] GMT"
    );
    let d = time::OffsetDateTime::from_unix_timestamp(t).unwrap();
    d.format_into(&mut &mut out[..], format).unwrap();
}

pub fn jiff_http(t: i64, out: &mut [u8; 29]) {
    let ts = jiff::Timestamp::from_second(t).unwrap();
    jiff::fmt::rfc2822::DateTimePrinter::new()
        .print_timestamp_rfc9110(&ts, jiff::fmt::StdIoWrite(&mut out[..]))
        .unwrap();
}

/// hyper's date cache (hyper 1.x, src/common/date.rs): read SystemTime on
/// every request, render with httpdate when a new second has started.
/// hyper reaches it through a thread local; this one is owned directly,
/// which only makes it faster.
pub struct HyperDate {
    pub bytes: [u8; 29],
    next_update: SystemTime,
}

impl HyperDate {
    pub fn new() -> HyperDate {
        let mut date = HyperDate {
            bytes: [0; 29],
            next_update: UNIX_EPOCH,
        };
        date.check();
        date
    }

    pub fn check(&mut self) {
        let now = SystemTime::now();
        if now > self.next_update {
            let nanos = now
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .subsec_nanos();
            write!(&mut self.bytes[..], "{}", httpdate::HttpDate::from(now)).unwrap();
            self.next_update = now + Duration::new(1, 0) - Duration::from_nanos(u64::from(nanos));
        }
    }
}

/// Version 1.0.0 of this crate, to show where it started: the same code minus
/// the clock read, writing the 29-byte date without the "Date: " prefix.
/// Correct for timestamps from 1970 on only, like the original.
// Kept as it was, clippy's opinions about it included.
#[allow(clippy::obfuscated_if_else, clippy::unnecessary_lazy_evaluations)]
pub mod v1 {
    use std::ptr;

    const DIGITS2: [u8; 200] = {
        let mut t = [0u8; 200];
        let mut i = 0;
        while i < 100 {
            t[2 * i] = b'0' + (i / 10) as u8;
            t[2 * i + 1] = b'0' + (i % 10) as u8;
            i += 1;
        }
        t
    };

    const WEEKDAYS: [[u8; 3]; 7] = [
        *b"Sun", *b"Mon", *b"Tue", *b"Wed", *b"Thu", *b"Fri", *b"Sat",
    ];

    const MONTHS: [[u8; 3]; 12] = [
        *b"Jan", *b"Feb", *b"Mar", *b"Apr", *b"May", *b"Jun", *b"Jul", *b"Aug", *b"Sep", *b"Oct",
        *b"Nov", *b"Dec",
    ];

    #[inline(always)]
    pub fn fields(mut z: i64) -> super::Fields {
        let secs_of_day: u32 = (z % 86_400) as u32;
        z /= 86_400;
        let wday: u8 = ((z + 4) % 7) as u8;
        z += 719_468;
        let era: i64 = (z >= 0).then(|| z).unwrap_or(z - 146_096) / 146_097;
        let doe: i64 = z - era * 146_097;
        let yoe: i64 = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
        let mut y: i64 = yoe + era * 400;
        let doy: i64 = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp: i64 = (5 * doy + 2) / 153;
        let d: u8 = (doy - (153 * mp + 2) / 5 + 1) as u8;
        let m: i64 = (mp + 2) % 12 + 1;
        y += mp / 10;
        let (h, mnt, s): (u8, u8, u8) = (
            (secs_of_day / 3600) as u8,
            ((secs_of_day / 60) % 60) as u8,
            (secs_of_day % 60) as u8,
        );
        (y as i32 as i64, m as u8, d, h, mnt, s, wday)
    }

    #[inline(always)]
    unsafe fn put2(dst: *mut u8, val: u8) {
        unsafe { ptr::copy_nonoverlapping(DIGITS2.as_ptr().add(val as usize * 2), dst, 2) };
    }

    pub fn http(t: i64, buf: &mut [u8; 29]) {
        let (year, mon, mday, hh, mm, ss, wday) = fields(t);
        unsafe {
            let p = buf.as_mut_ptr();
            ptr::copy_nonoverlapping(WEEKDAYS[wday as usize].as_ptr(), p, 3);
            *buf.get_unchecked_mut(3) = b',';
            *buf.get_unchecked_mut(4) = b' ';
            put2(p.add(5), mday);
            *buf.get_unchecked_mut(7) = b' ';
            ptr::copy_nonoverlapping(MONTHS[(mon - 1) as usize].as_ptr(), p.add(8), 3);
            *buf.get_unchecked_mut(11) = b' ';
            let y = year as u32;
            put2(p.add(12), (y / 100) as u8);
            put2(p.add(14), (y % 100) as u8);
            *buf.get_unchecked_mut(16) = b' ';
            put2(p.add(17), hh);
            *buf.get_unchecked_mut(19) = b':';
            put2(p.add(20), mm);
            *buf.get_unchecked_mut(22) = b':';
            put2(p.add(23), ss);
            ptr::copy_nonoverlapping(b" GMT".as_ptr(), p.add(25), 4);
        }
    }
}
