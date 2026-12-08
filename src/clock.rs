// The clock reads are the only unsafe code in the crate.
#![allow(unsafe_code)]

/// Seconds since the Unix epoch.
///
/// Reads `CLOCK_REALTIME_COARSE`: the time as of the last timer tick, which
/// the kernel keeps in memory shared with the vDSO. No system call and no TSC
/// read, so it costs a few nanoseconds where `SystemTime::now()` costs around 20.
/// It can trail the precise clock by one tick (a few milliseconds), which
/// does not matter at one-second resolution.
#[cfg(any(target_os = "linux", target_os = "android"))]
#[inline]
pub fn unix_time() -> i64 {
    // The kernel never even hears about this call. Version 1 had it weeping.
    // SAFETY: timespec is plain integers, and the coarse clocks exist since Linux 2.6.32.
    let ts = unsafe {
        let mut ts: libc::timespec = core::mem::zeroed();
        libc::clock_gettime(libc::CLOCK_REALTIME_COARSE, &mut ts);
        ts
    };
    ts.tv_sec as i64
}

/// Seconds since the Unix epoch, from `time()` in the C library.
#[cfg(all(unix, not(any(target_os = "linux", target_os = "android"))))]
#[inline]
pub fn unix_time() -> i64 {
    // SAFETY: time() accepts a null pointer and then only returns the value.
    unsafe { libc::time(core::ptr::null_mut()) as i64 }
}

#[cfg(windows)]
#[link(name = "kernel32")]
unsafe extern "system" {
    // FILETIME is two u32 halves, laid out like a little-endian u64.
    fn GetSystemTimeAsFileTime(time: *mut u64);
    fn QueryPerformanceCounter(count: *mut i64) -> i32;
    fn QueryPerformanceFrequency(frequency: *mut i64) -> i32;
}

/// Seconds since the Unix epoch.
///
/// Reads `GetSystemTimeAsFileTime`, which copies the time as of the last
/// timer tick out of memory the kernel shares with every process. The C
/// library's `time()` ends up there too, after a few more layers.
#[cfg(windows)]
#[inline]
pub fn unix_time() -> i64 {
    let mut filetime = 0u64;
    // SAFETY: a plain out-parameter.
    unsafe { GetSystemTimeAsFileTime(&mut filetime) };
    // 100 ns ticks since 1601-01-01.
    (filetime / 10_000_000) as i64 - 11_644_473_600
}

/// Seconds since the Unix epoch.
#[cfg(not(any(unix, windows)))]
#[inline]
pub fn unix_time() -> i64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(d) => d.as_secs() as i64,
        Err(e) => {
            let d = e.duration();
            -(d.as_secs() as i64) - (d.subsec_nanos() > 0) as i64
        }
    }
}

/// Nanoseconds from a monotonic clock.
///
/// The starting point is unspecified, so only the difference between two
/// readings means anything.
#[cfg(unix)]
#[inline]
pub fn monotonic_nanos() -> u64 {
    // SAFETY: timespec is plain integers, and CLOCK_MONOTONIC is always there.
    let ts = unsafe {
        let mut ts: libc::timespec = core::mem::zeroed();
        libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut ts);
        ts
    };
    ts.tv_sec as u64 * 1_000_000_000 + ts.tv_nsec as u64
}

/// Nanoseconds from a monotonic clock.
///
/// The starting point is unspecified, so only the difference between two
/// readings means anything.
#[cfg(windows)]
#[inline]
pub fn monotonic_nanos() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

    // The counter frequency is fixed at boot. On Windows 10 and later it is
    // usually 10 MHz, and then the conversion is a single multiplication.
    static FREQUENCY: AtomicU64 = AtomicU64::new(0);

    let mut ticks = 0i64;
    // SAFETY: a plain out-parameter; the call cannot fail since Windows XP.
    unsafe { QueryPerformanceCounter(&mut ticks) };
    let ticks = ticks as u64;

    let mut frequency = FREQUENCY.load(Relaxed);
    if frequency == 0 {
        let mut f = 0i64;
        // SAFETY: as above.
        unsafe { QueryPerformanceFrequency(&mut f) };
        frequency = f as u64;
        FREQUENCY.store(frequency, Relaxed);
    }
    if frequency == 10_000_000 {
        ticks * 100
    } else {
        (ticks as u128 * 1_000_000_000 / frequency as u128) as u64
    }
}

/// Nanoseconds from a monotonic clock.
///
/// The starting point is unspecified, so only the difference between two
/// readings means anything.
#[cfg(not(any(unix, windows)))]
#[inline]
pub fn monotonic_nanos() -> u64 {
    use std::sync::OnceLock;
    use std::time::Instant;
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_nanos() as u64
}
