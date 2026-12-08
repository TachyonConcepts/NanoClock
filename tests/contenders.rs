// A benchmark is only a proof if everybody computes the same thing.
// This checks every contender in benches/speed against nano_clock.

#[path = "../benches/speed/contenders.rs"]
mod contenders;

use contenders::*;

type FieldsFn = fn(i64) -> Fields;
type HttpFn = fn(i64, &mut [u8; 29]);

// Spread over 1970 to 9999-12-30 (jiff stops there to leave room for time
// zones), plus a stretch of consecutive seconds around today.
fn timestamps() -> impl Iterator<Item = i64> {
    let spread = (0..100_000i64).map(|i| i * 2_534_023_007 % 253_402_207_200);
    let today = 1_765_209_600 - 50_000..1_765_209_600 + 50_000;
    spread.chain(today)
}

#[test]
fn same_date_fields() {
    let contenders: [(&str, FieldsFn); 5] = [
        ("datealgo", datealgo_fields),
        ("chrono", chrono_fields),
        ("time", time_fields),
        ("jiff", jiff_fields),
        ("nano_clock 1.0", v1::fields),
    ];
    for t in timestamps() {
        let expected = nano_clock_fields(t);
        for (name, f) in contenders {
            assert_eq!(f(t), expected, "{name} at {t}");
        }
    }
}

#[test]
fn same_http_dates() {
    let contenders: [(&str, HttpFn); 6] = [
        ("date_header", date_header_http),
        ("httpdate", httpdate_http),
        ("chrono", chrono_http),
        ("time", time_http),
        ("jiff", jiff_http),
        ("nano_clock 1.0", v1::http),
    ];
    let (mut expected, mut got) = ([0; 29], [0; 29]);
    for t in timestamps() {
        nano_clock_http(t, &mut expected);
        for (name, f) in contenders {
            got.fill(0);
            f(t, &mut got);
            assert_eq!(
                String::from_utf8_lossy(&got),
                String::from_utf8_lossy(&expected),
                "{name} at {t}"
            );
        }
    }
}

#[test]
fn same_header_as_hyper() {
    let hyper = HyperDate::new();
    let ours = nano_clock::HttpDate::now();
    // Both read the clock; allow for a second boundary in between.
    let theirs = httpdate::parse_http_date(std::str::from_utf8(&hyper.bytes).unwrap()).unwrap();
    let theirs = theirs
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;
    assert!((ours.timestamp() - theirs).abs() <= 1);
}
