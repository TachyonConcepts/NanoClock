# Changelog

## 2.0.0

Rewritten from scratch; the API is different.

- Date conversion uses Ben Joffe's algorithm with a few tweaks of my own:
  about 3x faster than 1.0, and HTTP dates about 2x.
- `DateTime::from_unix` converts any `i64` timestamp, not only the current
  time.
- New `HttpDate` keeps the header formatted and rebuilds only what changed.
- Builds everywhere. 1.0 did not compile on Windows (no `CLOCK_MONOTONIC`)
  and its assembly was x86_64-only.
- Nothing in the public API is `unsafe`.
- The inline assembly is gone. It was slower than the Rust code next to it,
  and it declared `preserves_flags` while changing flags, which is undefined
  behaviour. Mordor is closed.
- `unix_time()` reads `CLOCK_REALTIME_COARSE` on Linux, and on Windows the
  clocks call kernel32 directly. `libc` is only a dependency on Unix.
- Tests against an independent reference. A criterion benchmark against
  datealgo, jiff, time, chrono, httpdate, date_header and hyper's date cache,
  with a test that checks they all give the same answers.

Moving from 1.0:

| 1.0 | 2.0 |
|---|---|
| `nano_clock()`, `nano_clock_asm()` | `DateTime::now()` |
| `nano_http_date(&mut [u8; 35], _)` | `HttpDate::header()` (37 bytes, ends with `\r\n`) or `write_http_date` |
| `timestamp()` | `unix_time()` |
| `nano_timestamp() -> i64` | `monotonic_nanos() -> u64` |

## 1.0.0

First release.
