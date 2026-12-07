//! Dates and times for app logic: [`jiff`] for the computation (time zones, daylight saving,
//! arithmetic, parsing) and, with the default features, ICU4X for writing dates, times, relative
//! times and numbers the way the app's language writes them. Pure Rust: no platform adapter, the same
//! output on iOS and Android.
//!
//! Features (both on by default):
//! - `format`: [`Formatter`] and the free functions [`date`], [`time`], [`number`], … (ICU4X, about
//!   0.95 MB of code and locale data).
//! - `relative`: [`Formatter::relative`] and [`relative`] ("yesterday", "in 2 weeks"; ICU4X's
//!   pre-release `icu_experimental`, about 0.27 MB more). Implies `format`.
//!
//! Without them (`default-features = false`) the crate is jiff plus [`now`] and [`time_zone`], which
//! read the device's time zone on every Android version.
use jiff::civil;

pub use jiff;
pub use jiff::{Span, Timestamp, ToSpan, ZonedDateTime, tz::TimeZone};

#[cfg(feature = "format")]
mod format;
#[cfg(feature = "format")]
pub use format::*;

/// Something with a calendar date and a wall-clock time: [`ZonedDateTime`] (its own time zone),
/// `civil::DateTime`, `civil::Date` (midnight), `civil::Time` (formatting a date from it uses
/// 1970-01-01) and [`Timestamp`] (the device's time zone).
pub trait Civil {
    fn civil(&self) -> civil::DateTime;
}

impl Civil for ZonedDateTime {
    fn civil(&self) -> civil::DateTime {
        self.datetime()
    }
}
impl Civil for civil::DateTime {
    fn civil(&self) -> civil::DateTime {
        *self
    }
}
impl Civil for civil::Date {
    fn civil(&self) -> civil::DateTime {
        self.to_datetime(civil::Time::midnight())
    }
}
impl Civil for civil::Time {
    fn civil(&self) -> civil::DateTime {
        civil::date(1970, 1, 1).to_datetime(*self)
    }
}
impl Civil for Timestamp {
    fn civil(&self) -> civil::DateTime {
        self.to_zoned_datetime(time_zone()).datetime()
    }
}
impl<T: Civil + ?Sized> Civil for &T {
    fn civil(&self) -> civil::DateTime {
        (**self).civil()
    }
}

/// The current time in the device's time zone ([`time_zone`]).
pub fn now() -> ZonedDateTime {
    Timestamp::now().to_zoned_datetime(time_zone())
}

/// The device's time zone. Use it (or [`now`]) instead of `TimeZone::system()` / `Zoned::now()`: on
/// Android 7 and 7.1 (API 24, 25) jiff cannot read the system setting and falls back to UTC; this
/// reads it there with the call those versions have.
pub fn time_zone() -> TimeZone {
    #[cfg(target_os = "android")]
    if TimeZone::try_system().is_err()
        && let Some(tz) = android::time_zone()
    {
        return tz;
    }
    TimeZone::system()
}

#[cfg(target_os = "android")]
mod android {
    use super::TimeZone;
    use std::ffi::{CStr, c_char, c_int};

    unsafe extern "C" {
        /// Bionic, every API level (deprecated in favor of a callback that arrived in API 26).
        fn __system_property_get(name: *const c_char, value: *mut c_char) -> c_int;
    }

    /// `persist.sys.timezone` looked up in the time zone database.
    pub(super) fn time_zone() -> Option<TimeZone> {
        // PROP_VALUE_MAX
        let mut value = [0 as c_char; 92];
        // SAFETY: a NUL-terminated name and a buffer of PROP_VALUE_MAX bytes, as the call requires.
        let len = unsafe { __system_property_get(c"persist.sys.timezone".as_ptr(), value.as_mut_ptr()) };
        if len <= 0 {
            return None;
        }
        // SAFETY: the call wrote a NUL-terminated string into `value`.
        let name = unsafe { CStr::from_ptr(value.as_ptr()) }.to_str().ok()?;
        TimeZone::get(name).ok()
    }
}

/// The unit a relative time is written in (see [`relative_unit`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RelativeUnit {
    Second,
    Minute,
    Hour,
    Day,
    Week,
    Month,
    Year,
}

/// The unit and signed count to write `t` relative to `base` in (negative: in the past), the largest
/// that fits: seconds under a minute, minutes under an hour, hours under a day, then calendar days in
/// `base`'s time zone under a week, weeks under four, calendar months under a year, years. The ICU4X
/// and the platform formatters both use it, so they pick the same unit.
pub fn relative_unit(t: &ZonedDateTime, base: &ZonedDateTime) -> (RelativeUnit, i64) {
    let secs = t.timestamp().as_second() - base.timestamp().as_second();
    let round = |x: i64, by: i64| (x as f64 / by as f64).round() as i64;
    match secs.abs() {
        s if s < 60 => return (RelativeUnit::Second, secs),
        s if s < 3600 => return (RelativeUnit::Minute, round(secs, 60)),
        s if s < 86_400 => return (RelativeUnit::Hour, round(secs, 3600)),
        _ => {}
    }
    let (from, to) = (
        base.date(),
        t.with_time_zone(base.time_zone().clone()).date(),
    );
    let days = from
        .until(to)
        .map_or(round(secs, 86_400), |s| i64::from(s.get_days()));
    if days.abs() < 7 {
        return (RelativeUnit::Day, days);
    }
    if days.abs() < 28 {
        return (RelativeUnit::Week, round(days, 7));
    }
    let months = from
        .until((jiff::Unit::Month, to))
        .map_or(round(days, 30), |s| i64::from(s.get_months()));
    if months.abs() < 12 {
        // Under four weeks of days but a month boundary away by calendar: still one month.
        return (
            RelativeUnit::Month,
            if months == 0 { days.signum() } else { months },
        );
    }
    let years = from
        .until((jiff::Unit::Year, to))
        .map_or(round(days, 365), |s| i64::from(s.get_years()));
    (RelativeUnit::Year, years)
}

/// The jiff calls the guide's migration table names.
#[cfg(test)]
mod guide_calls {
    #[test]
    fn compile_and_behave() {
        use crate::{ToSpan, ZonedDateTime, jiff::Unit, Timestamp};
        let a: ZonedDateTime = "2026-03-29T09:30[Europe/Berlin]".parse().unwrap();
        let b = a.checked_sub(3.days()).unwrap();
        let _ = a.checked_add(1.week()).unwrap();
        let _ = a.checked_sub(2.hours()).unwrap();
        assert_eq!(b.until((Unit::Day, &a)).unwrap().get_days(), 3);
        assert_eq!(a.start_of_day().unwrap().hour(), 0);
        assert_eq!(a.strftime("%Y-%m-%d").to_string(), "2026-03-29");
        assert_eq!(a.date().to_string(), "2026-03-29");
        let _: Timestamp = "2026-03-29T07:30:00Z".parse().unwrap();
        let _ = a.in_tz("Asia/Tokyo").unwrap();
        assert!(b < a);
        let _ = crate::now().until(&a).unwrap();
    }
}

