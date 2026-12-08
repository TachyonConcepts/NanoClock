# nano_clock

[![crates.io](https://img.shields.io/crates/v/nano_clock.svg)](https://crates.io/crates/nano_clock)
[![docs.rs](https://img.shields.io/docsrs/nano_clock)](https://docs.rs/nano_clock)
[![CI](https://github.com/TachyonConcepts/NanoClock/actions/workflows/ci.yml/badge.svg)](https://github.com/TachyonConcepts/NanoClock/actions/workflows/ci.yml)
[![Benchmarks](https://github.com/TachyonConcepts/NanoClock/actions/workflows/bench.yml/badge.svg)](https://github.com/TachyonConcepts/NanoClock/actions/workflows/bench.yml)
[![speed](https://img.shields.io/badge/speed-fastest_until_proven_otherwise-brightgreen)](#speed)
[![downloads](https://img.shields.io/crates/d/nano_clock.svg)](https://crates.io/crates/nano_clock)
[![MSRV](https://img.shields.io/badge/MSRV-1.85-blue)](#minimum-rust-version)
[![license](https://img.shields.io/badge/license-MIT_OR_Apache--2.0-blue)](#license)
[![OpenSSF Scorecard](https://api.scorecard.dev/projects/github.com/TachyonConcepts/NanoClock/badge)](https://scorecard.dev/viewer/?uri=github.com/TachyonConcepts/NanoClock)

Unix timestamp to calendar date and HTTP `Date` header in a few nanoseconds.
No allocations, no `String`, no `chrono`, no nonsense.

```toml
[dependencies]
nano_clock = "2"
```

```rust
use nano_clock::{DateTime, HttpDate};

let now = DateTime::now();
println!("{}-{:02}-{:02} {:02}:{:02}", now.year, now.month, now.day, now.hour, now.minute);

// One per worker thread. update() is a clock read and a comparison;
// the text is rebuilt only when the second changes.
let mut date = HttpDate::now();
loop {
    date.update();
    response.extend_from_slice(date.header()); // b"Date: Mon, 08 Dec 2025 16:00:00 GMT\r\n"
    // ...
}
```

## What's in it

- `DateTime::from_unix(secs)`, `DateTime::now()`: year, month, day, hour,
  minute, second and weekday. Any `i64` works, negative ones included.
- `write_http_date(secs, &mut [u8; 29])`: `Sun, 06 Nov 1994 08:49:37 GMT`.
- `HttpDate`: the same, kept formatted. `update()`, `set(secs)`, `as_bytes()`,
  and `header()` for the whole `Date: ...\r\n` line.
- `unix_time()`: seconds, from the cheapest clock the OS has.
- `monotonic_nanos()`: for measuring intervals.

## Speed

As far as I know, this is the fastest way in Rust to turn a Unix timestamp
into a date or an HTTP `Date` header. It stays the fastest until proven
otherwise ;) Found something quicker? Add it to
[`benches/speed/contenders.rs`](benches/speed/contenders.rs) and send a PR.
It goes into the table, and I go looking for the next trick.

The proof is in the repository:

```sh
cargo test --test contenders   # everyone gives the same answers
cargo bench                    # and here is how fast
```

The test checks that every contender produces exactly the same output as
nano_clock on 200,000 timestamps, so nobody wins by doing less. Each crate is
used the fastest way its API allows: format descriptions built at compile
time, output into a stack buffer, no `String`s. The timestamp moves on by 37
seconds every call, so nothing carries over from the previous one.

Measured with criterion on an i9-10900KF, Windows 10 and Ubuntu 24.04 under
WSL2. Nanoseconds per call, lower is better.

One machine proves little, so GitHub runs the same benchmark on its Linux
(x86_64 and ARM), macOS and Windows machines after every change to the code.
The tables are on the summary page of each
[Benchmarks run](https://github.com/TachyonConcepts/NanoClock/actions/workflows/bench.yml).
Shared runners are noisy, so trust the order more than the digits.

**Timestamp to date fields** (year, month, day, hour, minute, second, weekday)

| | Windows | Linux |
|---|---:|---:|
| **nano_clock** | **4.6** | **5.0** |
| datealgo 0.2 | 5.7 | 5.8 |
| jiff 1.1 | 9.3 | 9.5 |
| nano_clock 1.0 | 13.1 | 13.6 |
| time 0.3 | 13.5 | 13.7 |
| chrono 0.4 | 32.0 | 31.5 |

datealgo is the one to beat. It runs on Neri-Schneider, and works with
`i32` day numbers, about 1.46 million years either way. nano_clock takes any
`i64`.

**Timestamp to HTTP date** (`Sun, 06 Nov 1994 08:49:37 GMT` into a buffer)

| | Windows | Linux |
|---|---:|---:|
| **nano_clock** | **8.0** | **7.9** |
| nano_clock 1.0 | 15.4 | 15.7 |
| date_header 1.0 | 19.1 | 19.8 |
| jiff 1.1 | 21.0 | 34.1 |
| httpdate 1.0 | 44.2 | 54.1 |
| time 0.3 | 108.8 | 297.9 |
| chrono 0.4 | 318.3 | 388.9 |

**A current `Date` header for every response**, clock read included

| | Windows | Linux |
|---|---:|---:|
| **nano_clock `HttpDate::update`** | **5.4** | **3.7** |
| hyper's date cache (`SystemTime::now` + httpdate) | 17.0 | 16.3 |

The hyper row is hyper 1.x's own approach, given a head start: owned
directly instead of reached through a thread local.

**Clock reads**

| | Windows | Linux |
|---|---:|---:|
| **`unix_time`** | **4.9** | **3.4** |
| `SystemTime::now` | 21.6 | 21.2 |
| **`monotonic_nanos`** | **11.1** | 14.0 |
| `Instant::now` | 27.3 | 14.3 |

On Linux `monotonic_nanos` and `Instant::now` make the same
`clock_gettime` call, so that one is a draw.

## How

**Date.** Ben Joffe's algorithm from 2025
([article](https://benjoffe.com/fast-date-64)). It counts years backwards
from a date far in the future, which folds the leap year corrections into a
single subtraction and leaves four multiplications. Neri-Schneider needs seven,
Hinnant's algorithm (used by version 1) around ten. On top of that, splitting
off the days, the weekday and the day of the month each get by with a 64-bit
multiplication where the plain code needs a 128-bit one. Correct for about
1.89 trillion years either side of 1970, so every `i64` timestamp is covered.

**Time of day.** Hours and minutes are divided out side by side instead of
one after the other, then `60x + r` and `64x + r` differ by `4x`, so
`(t + 4x) & 63` gives the remainder without another multiplication
([article](https://benjoffe.com/fast-time-of-day)).

**Formatting.** Digits come from a table of all two-digit pairs, the one
from version 1. It turned out to be right: splitting digits with
multiplications put eighteen of them into one date, and the CPU has one
multiplier, while table loads run two per cycle. Everything is put together
in integers and written eight bytes at a time. Weekday and month names are
`u32` loads from tables padded to a power of two and indexed with a mask,
so there are no bounds checks and no `unsafe`.

**Caching.** `HttpDate` rewrites eight bytes once a second and the date part
once a day. In between, `set` is a comparison.

**Clock.** On Linux `unix_time()` reads `CLOCK_REALTIME_COARSE`, which the
vDSO answers from shared memory without reading the TSC. On Windows the
clocks call `GetSystemTimeAsFileTime` and `QueryPerformanceCounter` directly
instead of going through the C runtime or std.

### Why no assembly any more

Version 1 had a hand-written x86_64 version of the date conversion. It was
slower than the Rust one it sat next to, because an `asm!` block is a black
box to the compiler: it can't be inlined or constant-folded, nothing is
scheduled around it, and the callee-saved registers it clobbers get pushed
and popped on every call. For straight-line integer code like this LLVM
already picks the same instructions a person would. It even turns the
January/February year adjustment into an `adc` on the comparison's carry.
The speed comes from doing fewer multiplications, not from writing them by
hand.

The old assembly came with a warning: not for beginners, not for mortals,
not for debugging. It turned out it was not for speed either.

## Minimum Rust version

1.85 (edition 2024). That is for the library itself; the tests and
benchmarks bring along the other crates, and some of them want newer Rust.

## License

MIT or Apache-2.0, at your option.
