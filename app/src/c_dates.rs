//! Dates and times where the computer is: connecting code for `c/src/dates.h`. A time is in milliseconds since the start
//! of 1970 in UTC.

use crate::export::c_api::{buf_free, Buf};
use std::ffi::{c_char, CStr};
use std::time::{SystemTime, UNIX_EPOCH};

extern "C" {
    fn dates_now() -> i64;
    fn dates_write(out: *mut Buf, format: *const c_char, time: i64);
    fn dates_day(time: i64) -> i64;
}

pub fn now() -> i64 {
    // SAFETY: it only asks for the time.
    unsafe { dates_now() }
}

/// The time of a file.
pub fn of(t: SystemTime) -> i64 {
    match t.duration_since(UNIX_EPOCH) {
        Ok(d) => d.as_millis() as i64,
        Err(e) => -(e.duration().as_nanos().div_ceil(1_000_000) as i64),
    }
}

/// `format` is as for strftime().
pub fn local(format: &CStr, time: i64) -> String {
    // SAFETY: zeros are an empty buffer; its bytes are copied before it is freed.
    unsafe {
        let mut b: Buf = std::mem::zeroed();
        dates_write(&mut b, format.as_ptr(), time);
        let s = if b.len == 0 { String::new() } else { String::from_utf8_lossy(std::slice::from_raw_parts(b.data, b.len)).into_owned() };
        buf_free(&mut b);
        s
    }
}

/// "2026-12-31".
pub fn day_of(time: i64) -> String {
    local(c"%Y-%m-%d", time)
}

pub fn today() -> String {
    day_of(now())
}

/// Counts days: 1 is the first day of the year 1.
pub fn day_number(time: i64) -> i64 {
    // SAFETY: it only works with numbers.
    unsafe { dates_day(time) }
}

/// How the app did this before, with the crate `chrono`, to compare with.
#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{Datelike, Local, TimeZone};
    use rand::{rngs::StdRng, Rng, SeedableRng};

    #[test]
    fn dates_are_as_before() {
        let mut r = StdRng::seed_from_u64(3);
        for i in 0..5000i64 {
            let time = if i < 2000 { r.gen_range(-3_000_000_000_000..9_000_000_000_000) } else { 1_600_000_000_000 + i * 7_654_321_987 % 400_000_000_000 };
            let old = Local.timestamp_millis_opt(time).unwrap();
            for (new, format) in [(c"%Y-%m-%d", "%Y-%m-%d"), (c"%Y%m%d%H%M%S", "%Y%m%d%H%M%S"), (c"%Y-%m-%d %I:%M %p", "%Y-%m-%d %I:%M %p"), (c"%-H:%M", "%-H:%M")] {
                assert_eq!(local(new, time), old.format(format).to_string(), "{time}");
            }
            assert_eq!(day_number(time), old.date_naive().num_days_from_ce() as i64, "{time}");
            let file = if time >= 0 { UNIX_EPOCH + std::time::Duration::from_millis(time as u64) } else { UNIX_EPOCH - std::time::Duration::from_millis(-time as u64) };
            assert_eq!(of(file), time);
        }
        assert_eq!(of(UNIX_EPOCH - std::time::Duration::from_nanos(1)), -1);
        assert!((now() - Local::now().timestamp_millis()).abs() < 1000);
    }
}
