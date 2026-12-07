//! Platform contract: dates, times, relative times and numbers formatted by the platform with the
//! user's system settings (`DateFormatter`, `RelativeDateTimeFormatter` and `NumberFormatter` on iOS;
//! `android.icu.text` on Android, with the system's 12/24-hour setting). The app's language still
//! decides the words; the system decides the rest (region formats, the clock).
//!
//! For output that is the same on every device, format with the `datetime` crate (ICU4X) instead.
//! This module needs only its jiff part: an app that formats with the platform alone carries no ICU4X.
//! Without an adapter (unit tests) these functions write plain ISO 8601 text.
use datetime::{RelativeUnit, ZonedDateTime, jiff::tz::TimeZone};
use realnative::rn;

uniffi::setup_scaffolding!();

/// How much a date or a time spells out, as the platform styles it (`en-US`): dates `Short`
/// "3/29/26", `Medium` "Mar 29, 2026", `Long` "March 29, 2026", `Full` "Sunday, March 29, 2026";
/// times `Short` "2:05 PM", `Medium` "2:05:09 PM", `Long` and `Full` add the time zone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum Style {
    /// Left out (a date without the time, a time without the date).
    None,
    Short,
    Medium,
    Long,
    Full,
}

/// The unit of a relative time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum TimeUnit {
    Second,
    Minute,
    Hour,
    Day,
    Week,
    Month,
    Year,
}

impl From<RelativeUnit> for TimeUnit {
    fn from(u: RelativeUnit) -> Self {
        match u {
            RelativeUnit::Second => Self::Second,
            RelativeUnit::Minute => Self::Minute,
            RelativeUnit::Hour => Self::Hour,
            RelativeUnit::Day => Self::Day,
            RelativeUnit::Week => Self::Week,
            RelativeUnit::Month => Self::Month,
            RelativeUnit::Year => Self::Year,
        }
    }
}

/// `language`: the app's language (BCP 47); the adapter keeps the system's region and format
/// settings and changes only the language. Empty: the system's own language.
#[rn::platform]
pub trait SystemFormat: Send + Sync {
    /// The instant `epoch_ms` (milliseconds since 1970 UTC) in `time_zone` (an IANA name), with the
    /// date and the time styled by the platform. Both `None`: empty.
    fn date_time(
        &self,
        epoch_ms: i64,
        time_zone: String,
        date: Style,
        time: Style,
        language: String,
    ) -> String;
    /// `value` units from now (negative: past), with words where the language has them
    /// ("yesterday", "next week", "now").
    fn relative(&self, value: i64, unit: TimeUnit, language: String) -> String;
    /// `value` rounded to `fraction_digits` places (halves away from zero), always showing them,
    /// with the system's separators.
    fn decimal(&self, value: f64, fraction_digits: u8, language: String) -> String;
    /// The system's clock setting: `true` for 24-hour time.
    fn uses_24_hour_clock(&self) -> bool;
    /// The device's time zone (IANA name, "Europe/Berlin").
    fn time_zone(&self) -> String;
    /// The system's locale for formats (BCP 47, "en-US").
    fn locale(&self) -> String;
}

fn language() -> String {
    realnative_l10n::format_locale()
}

/// `t` (in its own time zone) with the date and the time styled by the platform.
///
/// Without an adapter: ISO 8601 ("2026-03-29", "14:05", "2026-03-29 14:05").
pub fn date_time(t: &ZonedDateTime, date: Style, time: Style) -> String {
    if let Some(p) = system_format() {
        let tz = t.time_zone().iana_name().unwrap_or("UTC").to_string();
        return p.date_time(t.timestamp().as_millisecond(), tz, date, time, language());
    }
    let clock = if time == Style::Short { "%H:%M" } else { "%H:%M:%S" };
    match (date, time) {
        (Style::None, Style::None) => String::new(),
        (Style::None, _) => t.strftime(clock).to_string(),
        (_, Style::None) => t.strftime("%Y-%m-%d").to_string(),
        _ => t.strftime(&format!("%Y-%m-%d {clock}")).to_string(),
    }
}

/// The date of `t`, styled by the platform.
pub fn date(t: &ZonedDateTime, style: Style) -> String {
    date_time(t, style, Style::None)
}

/// The time of `t` (hours and minutes), in the system's 12- or 24-hour clock.
pub fn time(t: &ZonedDateTime) -> String {
    date_time(t, Style::None, Style::Short)
}

/// `t` relative to now, in the unit [`datetime::relative_unit`] picks.
pub fn relative(t: &ZonedDateTime) -> String {
    relative_to(
        t,
        &datetime::Timestamp::now().to_zoned_datetime(t.time_zone().clone()),
    )
}

/// `t` relative to `base`. Without an adapter: the count and the unit ("-22 Hour", "3 Week").
pub fn relative_to(t: &ZonedDateTime, base: &ZonedDateTime) -> String {
    let (unit, n) = datetime::relative_unit(t, base);
    match system_format() {
        Some(p) => p.relative(n, unit.into(), language()),
        None => format!("{n} {unit:?}"),
    }
}

/// `x` with `fraction_digits` places and the system's separators.
pub fn decimal(x: f64, fraction_digits: u8) -> String {
    match system_format() {
        Some(p) => p.decimal(x, fraction_digits, language()),
        None => format!("{x:.0$}", usize::from(fraction_digits)),
    }
}

/// The system's 12/24-hour setting; `None` without an adapter.
pub fn uses_24_hour_clock() -> Option<bool> {
    system_format().map(|p| p.uses_24_hour_clock())
}

/// The device's time zone as the platform reports it; [`datetime::time_zone`] without an adapter or when
/// the name is unknown to the time zone database.
pub fn time_zone() -> TimeZone {
    system_format()
        .and_then(|p| TimeZone::get(&p.time_zone()).ok())
        .unwrap_or_else(datetime::time_zone)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_text_without_an_adapter() {
        let t: ZonedDateTime = "2026-03-29T14:05:09+02:00[Europe/Berlin]".parse().unwrap();
        assert_eq!(date_time(&t, Style::None, Style::None), "");
        assert_eq!(date(&t, Style::Medium), "2026-03-29");
        assert_eq!(time(&t), "14:05");
        assert_eq!(date_time(&t, Style::Long, Style::Medium), "2026-03-29 14:05:09");
        assert_eq!(decimal(8918.44, 1), "8918.4");
        assert_eq!(uses_24_hour_clock(), None);
        let base: ZonedDateTime = "2026-03-30T12:00:00+02:00[Europe/Berlin]".parse().unwrap();
        assert_eq!(relative_to(&t, &base), "-22 Hour");
    }
}
