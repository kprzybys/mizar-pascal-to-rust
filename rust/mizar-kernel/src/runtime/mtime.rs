// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! base/mtime.pas: TimeMark, ElapsedTime, MUnpackTime, ReportTime and
//! gStartTime. A time mark is the time of day in hundredths of a second
//! (cmSecs = 100 of FPC's dos.GetTime). Pascal reads the local time; the
//! Rust reads the UTC time of day, which gives the same ElapsedTime (a
//! difference of times of day, taken modulo a day) except across a
//! daylight-saving change.

use std::sync::OnceLock;

/// cmSecs of FPC: hundredths
pub const CM_SECS: i32 = 100;

/// TimeMark: the time of day in hundredths
pub fn time_mark() -> i32 {
    let d = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    ((d.as_secs() % 86400) as i32) * CM_SECS + (d.subsec_millis() / 10) as i32
}

/// ElapsedTime(W), now as `now`
pub fn elapsed_time_at(w: i32, now: i32) -> i32 {
    let t = now - w;
    if t < 0 {
        86400 * CM_SECS + t
    } else {
        t
    }
}

/// ElapsedTime(W)
pub fn elapsed_time(w: i32) -> i32 {
    elapsed_time_at(w, time_mark())
}

/// MUnpackTime: hours, minutes, seconds, hundredths
pub fn munpack_time(w: i32) -> (i32, i32, i32, i32) {
    let h = w / (3600 * CM_SECS);
    let m = (w - h * 3600 * CM_SECS) / (60 * CM_SECS);
    let s = (w - h * 3600 * CM_SECS - m * 60 * CM_SECS) / CM_SECS;
    let f = w - h * 3600 * CM_SECS - m * 60 * CM_SECS - s * CM_SECS;
    (h, m, s, f)
}

/// ReportTime for an elapsed time: "H.MM:SS", or " M:SS" (minutes in
/// two columns) under an hour. The seconds are rounded up from half a
/// second without a carry, so 59.5 s gives " 0:60" (as in Pascal).
pub fn format_time(elapsed: i32) -> String {
    let mut s = String::new();
    let _ = write_time(&mut s, elapsed);
    s
}

/// `format_time` written to `w` (without allocating: also for the signal
/// handler)
pub fn write_time(w: &mut impl std::fmt::Write, elapsed: i32) -> std::fmt::Result {
    let (h, m, mut s, f) = munpack_time(elapsed);
    if f >= CM_SECS / 2 {
        s += 1;
    }
    if h != 0 {
        write!(w, "{h}.{m:02}:{s:02}")
    } else {
        write!(w, "{m:>2}:{s:02}")
    }
}

/// ReportTime(W)
pub fn report_time(w: i32) -> String {
    format_time(elapsed_time(w))
}

static START: OnceLock<i32> = OnceLock::new();

/// gStartTime (the initialization of mtime): the mark of the first call,
/// so a program calls it at its start
pub fn start_time() -> i32 {
    *START.get_or_init(time_mark)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn report() {
        assert_eq!(format_time(0), " 0:00");
        assert_eq!(format_time(49), " 0:00");
        assert_eq!(format_time(50), " 0:01");
        assert_eq!(format_time(5950), " 0:60");
        assert_eq!(format_time(61 * 100), " 1:01");
        assert_eq!(format_time(12 * 6000 + 300), "12:03");
        assert_eq!(format_time(3600 * 100 + 5 * 6000 + 7 * 100), "1.05:07");
        assert_eq!(format_time(25 * 360000), "25.00:00");
    }

    #[test]
    fn elapsed_wraps_at_midnight() {
        assert_eq!(elapsed_time_at(86400 * 100 - 10, 5), 15);
        assert_eq!(elapsed_time_at(100, 350), 250);
    }
}
