// cargo bench
//
// nano_clock against the crates people use for the same jobs. Every
// contender gets the same inputs: a timestamp that moves on by 37 seconds per
// call, so nothing carries over from the previous one. tests/contenders.rs
// checks that they all produce identical output.
//
// Think something is faster? Add it to contenders.rs and send a PR.

mod contenders;

use std::hint::black_box;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use contenders::*;
use criterion::measurement::WallTime;
use criterion::{BenchmarkGroup, Criterion, criterion_group, criterion_main};

const T0: i64 = 1_765_209_600;

// Cycles through about 20 years starting from T0.
#[inline(always)]
fn next(i: &mut u64) -> i64 {
    *i = i.wrapping_add(1);
    T0 + ((*i & 0xFF_FFFF) * 37) as i64
}

fn fields(c: &mut Criterion) {
    fn run(g: &mut BenchmarkGroup<WallTime>, name: &str, f: impl Fn(i64) -> Fields) {
        let mut i = 0;
        g.bench_function(name, |b| b.iter(|| f(black_box(next(&mut i)))));
    }
    let mut g = c.benchmark_group("timestamp to date fields");
    run(&mut g, "nano_clock", nano_clock_fields);
    run(&mut g, "datealgo", datealgo_fields);
    run(&mut g, "chrono", chrono_fields);
    run(&mut g, "time", time_fields);
    run(&mut g, "jiff", jiff_fields);
    run(&mut g, "nano_clock 1.0", v1::fields);
    g.finish();
}

fn http_date(c: &mut Criterion) {
    fn run(g: &mut BenchmarkGroup<WallTime>, name: &str, f: impl Fn(i64, &mut [u8; 29])) {
        let (mut i, mut buf) = (0, [0u8; 29]);
        g.bench_function(name, |b| {
            b.iter(|| {
                f(black_box(next(&mut i)), &mut buf);
                black_box(&buf);
            })
        });
    }
    let mut g = c.benchmark_group("timestamp to HTTP date");
    run(&mut g, "nano_clock", nano_clock_http);
    run(&mut g, "date_header", date_header_http);
    run(&mut g, "httpdate", httpdate_http);
    run(&mut g, "chrono", chrono_http);
    run(&mut g, "time", time_http);
    run(&mut g, "jiff", jiff_http);
    run(&mut g, "nano_clock 1.0", v1::http);
    g.finish();
}

// What a server pays per response to put a current Date header in it.
// Both read the real clock, so this is the real cost. (With a fixed timestamp
// LLVM notices the second never changes and reports 0.00 ns. Very fast,
// completely fake.)
fn per_response(c: &mut Criterion) {
    let mut g = c.benchmark_group("Date header per response");
    let mut out = [0u8; 37];

    let mut date = nano_clock::HttpDate::now();
    g.bench_function("nano_clock HttpDate", |b| {
        b.iter(|| {
            date.update();
            out.copy_from_slice(date.header());
            black_box(&out);
        })
    });

    let mut hyper = HyperDate::new();
    g.bench_function("hyper's cache (SystemTime + httpdate)", |b| {
        b.iter(|| {
            hyper.check();
            out[..6].copy_from_slice(b"Date: ");
            out[6..35].copy_from_slice(&hyper.bytes);
            out[35..].copy_from_slice(b"\r\n");
            black_box(&out);
        })
    });
    g.finish();
}

fn clocks(c: &mut Criterion) {
    let mut g = c.benchmark_group("clock reads");
    g.bench_function("nano_clock::unix_time", |b| b.iter(nano_clock::unix_time));
    g.bench_function("SystemTime::now", |b| {
        b.iter(|| {
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_secs()
        })
    });
    g.bench_function("nano_clock::monotonic_nanos", |b| {
        b.iter(nano_clock::monotonic_nanos)
    });
    g.bench_function("Instant::now", |b| b.iter(Instant::now));
    g.finish();
}

criterion_group! {
    name = benches;
    config = Criterion::default()
        .warm_up_time(Duration::from_secs(1))
        .measurement_time(Duration::from_secs(3));
    targets = fields, http_date, per_response, clocks
}
criterion_main!(benches);
