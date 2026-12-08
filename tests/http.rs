use std::time::{Duration, UNIX_EPOCH};

use nano_clock::{HTTP_DATE_LEN, HttpDate, write_http_date};

fn format(secs: i64) -> [u8; HTTP_DATE_LEN] {
    let mut buf = [0; HTTP_DATE_LEN];
    write_http_date(secs, &mut buf);
    buf
}

#[test]
fn rfc_example() {
    assert_eq!(&format(784_111_777), b"Sun, 06 Nov 1994 08:49:37 GMT");
    assert_eq!(&format(0), b"Thu, 01 Jan 1970 00:00:00 GMT");
    assert_eq!(&format(253_402_300_799), b"Fri, 31 Dec 9999 23:59:59 GMT");
}

#[test]
fn matches_httpdate_crate() {
    let mut x = 0x2545_F491_4F6C_DD1Du64;
    for i in 0..1_000_000u64 {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        // Mostly the whole four-digit range, some of it around today.
        let secs = if i % 4 == 0 {
            1_700_000_000 + x % 400_000_000
        } else {
            x % 253_402_300_800
        };
        let expected = httpdate::fmt_http_date(UNIX_EPOCH + Duration::from_secs(secs));
        assert_eq!(&format(secs as i64)[..], expected.as_bytes(), "secs {secs}");
    }
}

#[test]
fn years_outside_four_digits_do_not_panic() {
    assert_eq!(&format(-62_135_596_801), b"Sun, 31 Dec 0000 23:59:59 GMT");
    assert_eq!(&format(253_402_300_800)[..16], b"Sat, 01 Jan 0000");
    for secs in [i64::MIN, -1 << 40, 1 << 40, i64::MAX] {
        let s = format(secs);
        assert!(
            s.iter().all(|&b| b.is_ascii_graphic() || b == b' '),
            "{s:?}"
        );
        assert_eq!(&s[25..], b" GMT");
    }
}

#[test]
fn header_line() {
    let date = HttpDate::at(784_111_777);
    assert_eq!(date.header(), b"Date: Sun, 06 Nov 1994 08:49:37 GMT\r\n");
    assert_eq!(date.as_bytes(), b"Sun, 06 Nov 1994 08:49:37 GMT");
    assert_eq!(date.to_string(), "Sun, 06 Nov 1994 08:49:37 GMT");
    assert_eq!(date.timestamp(), 784_111_777);
}

#[test]
fn set_rebuilds_only_on_change() {
    let mut date = HttpDate::at(1_000);
    assert!(!date.set(1_000));
    assert!(date.set(1_001));
    assert!(!date.set(1_001));
    assert_eq!(date.as_bytes(), &format(1_001));
}

// The cache keeps the date part between calls, so walk across midnights,
// month and year ends, and backwards in time.
#[test]
fn cached_matches_direct() {
    let mut date = HttpDate::at(0);
    let starts = [
        1_704_067_195i64, // 2023-12-31 23:59:55
        951_868_795,      // 2000-02-29 23:59:55
        4_107_542_395,    // 2100-02-28 23:59:55
        -5,
        86_395,
        1_704_067_195,
    ];
    for start in starts {
        for secs in start..start + 10 {
            date.set(secs);
            assert_eq!(date.as_bytes(), &format(secs), "secs {secs}");
        }
    }
    for step in [1i64, 59, 3_601, 86_399, 86_401, -1, -86_400, 31_557_600] {
        let mut secs = 1_765_209_600;
        for _ in 0..1_000 {
            secs += step;
            date.set(secs);
            assert_eq!(date.as_bytes(), &format(secs), "secs {secs}");
        }
    }
}

#[test]
fn update_reads_the_clock() {
    let mut date = HttpDate::at(0);
    assert!(date.update());
    let now = nano_clock::unix_time();
    assert!((date.timestamp() - now).abs() <= 1);
}
