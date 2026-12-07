//! Formatting with ICU4X (feature `format`).
//!
//! The free functions format in [`Formatter::current`]: the app's language (Locon), with the device's
//! region when the device uses the same language. A [`Formatter`] made with [`Formatter::new`] formats
//! in a locale you name.
//!
//! ```
//! use datetime::{Formatter, Length, jiff::civil::date};
//!
//! let f = Formatter::new("de-DE").unwrap();
//! let t = date(2026, 3, 29).at(14, 5, 0, 0);
//! assert_eq!(f.date(t, Length::Medium), "29.03.2026");
//! assert_eq!(f.time(t), "14:05");
//! assert_eq!(f.decimal(1234.5, 2), "1.234,50");
//! ```
use crate::Civil;
#[cfg(feature = "relative")]
use crate::{RelativeUnit, Timestamp, ZonedDateTime, relative_unit};
use fixed_decimal::{Decimal, FloatPrecision, SignedRoundingMode, UnsignedRoundingMode};
use icu_datetime::DateTimeFormatter;
use icu_datetime::fieldsets::{self, enums::*};
use icu_datetime::options::TimePrecision;
use icu_decimal::DecimalFormatter;
#[cfg(feature = "relative")]
use icu_experimental::relativetime::{RelativeTimeFormatter, RelativeTimeFormatterOptions, options::Numeric};
use icu_locale_core::Locale;
use jiff_icu::ConvertFrom;

/// How much a date or date and time spells out (`en`):
/// `Short` "3/29/26", `Medium` "Mar 29, 2026", `Long` "March 29, 2026".
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Length {
    Short,
    #[default]
    Medium,
    Long,
}

/// Formats in one locale. Making one is cheap; the locale data is compiled in.
#[derive(Clone, Debug)]
pub struct Formatter {
    locale: Locale,
}

/// A locale tag that does not parse as BCP 47.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidLocale(pub String);

impl std::fmt::Display for InvalidLocale {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "not a locale: {:?}", self.0)
    }
}
impl std::error::Error for InvalidLocale {}

impl Formatter {
    /// A formatter for a BCP 47 locale (`"de"`, `"en-GB"`, `"de-CH"`, `"ar-EG"`). Unicode extensions
    /// apply: `"en-US-u-hc-h23"` writes 24-hour times.
    pub fn new(locale: &str) -> Result<Self, InvalidLocale> {
        let tag = locale.replace('_', "-");
        tag.parse::<Locale>()
            .map(|locale| Self { locale })
            .map_err(|_| InvalidLocale(locale.to_string()))
    }

    /// The app's language (Locon, follows `realnative_l10n::set_language`), with the device's region
    /// when the device uses the same language.
    pub fn current() -> Self {
        Self::new(&realnative_l10n::format_locale()).unwrap_or(Self {
            locale: Locale::UNKNOWN,
        })
    }

    /// The locale this formatter writes in.
    pub fn locale(&self) -> String {
        self.locale.to_string()
    }

    fn format(&self, fields: CompositeDateTimeFieldSet, t: &impl Civil) -> String {
        let dt = t.civil();
        match DateTimeFormatter::try_new((&self.locale).into(), fields) {
            Ok(f) => f
                .format(&icu_time::DateTime::<icu_calendar::Iso>::convert_from(dt))
                .to_string(),
            // Compiled data covers every locale (with fallback): not reached in practice.
            Err(_) => dt.to_string(),
        }
    }

    /// The date: `Medium` "Mar 29, 2026", "29.03.2026".
    pub fn date(&self, t: impl Civil, length: Length) -> String {
        let f = match length {
            Length::Short => fieldsets::YMD::short(),
            Length::Medium => fieldsets::YMD::medium(),
            Length::Long => fieldsets::YMD::long(),
        };
        self.format(CompositeDateTimeFieldSet::Date(DateFieldSet::YMD(f)), &t)
    }

    /// The date with the weekday: `Medium` "Sun, Mar 29, 2026", `Long` "Sunday, March 29, 2026".
    pub fn weekday_date(&self, t: impl Civil, length: Length) -> String {
        let f = match length {
            Length::Short => fieldsets::YMDE::short(),
            Length::Medium => fieldsets::YMDE::medium(),
            Length::Long => fieldsets::YMDE::long(),
        };
        self.format(CompositeDateTimeFieldSet::Date(DateFieldSet::YMDE(f)), &t)
    }

    /// Day and month without the year: `Medium` "Mar 29", "29. März".
    pub fn month_day(&self, t: impl Civil, length: Length) -> String {
        let f = match length {
            Length::Short => fieldsets::MD::short(),
            Length::Medium => fieldsets::MD::medium(),
            Length::Long => fieldsets::MD::long(),
        };
        self.format(CompositeDateTimeFieldSet::Date(DateFieldSet::MD(f)), &t)
    }

    /// Month and year: `Long` "March 2026", "März 2026", "март 2026 г.".
    pub fn month_year(&self, t: impl Civil, length: Length) -> String {
        let f = match length {
            Length::Short => fieldsets::YM::short(),
            Length::Medium => fieldsets::YM::medium(),
            Length::Long => fieldsets::YM::long(),
        };
        self.format(
            CompositeDateTimeFieldSet::CalendarPeriod(CalendarPeriodFieldSet::YM(f)),
            &t,
        )
    }

    /// The weekday: `Long` "Sunday", `Medium` "Sun", `Short` "Su".
    pub fn weekday(&self, t: impl Civil, length: Length) -> String {
        let f = match length {
            Length::Short => fieldsets::E::short(),
            Length::Medium => fieldsets::E::medium(),
            Length::Long => fieldsets::E::long(),
        };
        self.format(CompositeDateTimeFieldSet::Date(DateFieldSet::E(f)), &t)
    }

    /// Hours and minutes, in the locale's clock: "2:05 PM", "14:05".
    pub fn time(&self, t: impl Civil) -> String {
        let f = fieldsets::T::medium().with_time_precision(TimePrecision::Minute);
        self.format(CompositeDateTimeFieldSet::Time(TimeFieldSet::T(f)), &t)
    }

    /// Hours, minutes and seconds: "2:05:09 PM", "14:05:09".
    pub fn time_with_seconds(&self, t: impl Civil) -> String {
        let f = fieldsets::T::medium().with_time_precision(TimePrecision::Second);
        self.format(CompositeDateTimeFieldSet::Time(TimeFieldSet::T(f)), &t)
    }

    /// Date and time (minutes): `Medium` "Mar 29, 2026, 2:05 PM", "29.03.2026, 14:05".
    pub fn date_time(&self, t: impl Civil, length: Length) -> String {
        let f = match length {
            Length::Short => fieldsets::YMDT::short(),
            Length::Medium => fieldsets::YMDT::medium(),
            Length::Long => fieldsets::YMDT::long(),
        }
        .with_time_precision(TimePrecision::Minute);
        self.format(
            CompositeDateTimeFieldSet::DateTime(DateAndTimeFieldSet::YMDT(f)),
            &t,
        )
    }

    #[cfg(feature = "relative")]
    /// `t` relative to now: "in 5 minutes", "yesterday", "3 weeks ago". See [`Self::relative_to`].
    pub fn relative(&self, t: &ZonedDateTime) -> String {
        self.relative_to(
            t,
            &Timestamp::now().to_zoned_datetime(t.time_zone().clone()),
        )
    }

    #[cfg(feature = "relative")]
    /// `t` relative to `base`, in the largest unit that fits: seconds under a minute ("now" at 0),
    /// minutes under an hour, hours under a day, then calendar days in `base`'s time zone under a week
    /// ("yesterday", "tomorrow", "in 3 days"), weeks under four, calendar months under a year, years.
    pub fn relative_to(&self, t: &ZonedDateTime, base: &ZonedDateTime) -> String {
        let (unit, n) = relative_unit(t, base);
        let prefs = (&self.locale).into();
        let mut options = RelativeTimeFormatterOptions::default();
        options.numeric = Some(Numeric::Auto);
        let f = match unit {
            RelativeUnit::Second => RelativeTimeFormatter::try_new_long_second(prefs, options),
            RelativeUnit::Minute => RelativeTimeFormatter::try_new_long_minute(prefs, options),
            RelativeUnit::Hour => RelativeTimeFormatter::try_new_long_hour(prefs, options),
            RelativeUnit::Day => RelativeTimeFormatter::try_new_long_day(prefs, options),
            RelativeUnit::Week => RelativeTimeFormatter::try_new_long_week(prefs, options),
            RelativeUnit::Month => RelativeTimeFormatter::try_new_long_month(prefs, options),
            RelativeUnit::Year => RelativeTimeFormatter::try_new_long_year(prefs, options),
        };
        match f {
            Ok(f) => f.format(Decimal::from(n)).to_string(),
            Err(_) => format!("{n:+} {unit:?}"),
        }
    }

    /// A whole number with the locale's grouping: "1,234,567", "1.234.567", "1 234 567".
    pub fn number(&self, n: i64) -> String {
        self.decimal_of(Decimal::from(n))
    }

    /// A number rounded to `fraction_digits` places (halves away from zero), always showing them: `decimal(1.23456, 2)` "1.23",
    /// "1,23". Not a number or infinite: "NaN" / "∞" / "-∞".
    pub fn decimal(&self, x: f64, fraction_digits: u8) -> String {
        if x.is_nan() {
            return "NaN".into();
        }
        if x.is_infinite() {
            return if x > 0.0 { "∞".into() } else { "-∞".into() };
        }
        let Ok(mut d) = Decimal::try_from_f64(x, FloatPrecision::RoundTrip) else {
            return x.to_string();
        };
        let p = -i16::from(fraction_digits);
        d.round_with_mode(
            p,
            SignedRoundingMode::Unsigned(UnsignedRoundingMode::HalfExpand),
        );
        d.absolute.pad_end(p);
        self.decimal_of(d)
    }

    fn decimal_of(&self, d: Decimal) -> String {
        match DecimalFormatter::try_new((&self.locale).into(), Default::default()) {
            Ok(f) => f.format(&d).to_string(),
            Err(_) => d.to_string(),
        }
    }
}

/// [`Formatter::date`] in the app's language.
pub fn date(t: impl Civil, length: Length) -> String {
    Formatter::current().date(t, length)
}
/// [`Formatter::weekday_date`] in the app's language.
pub fn weekday_date(t: impl Civil, length: Length) -> String {
    Formatter::current().weekday_date(t, length)
}
/// [`Formatter::month_day`] in the app's language.
pub fn month_day(t: impl Civil, length: Length) -> String {
    Formatter::current().month_day(t, length)
}
/// [`Formatter::month_year`] in the app's language.
pub fn month_year(t: impl Civil, length: Length) -> String {
    Formatter::current().month_year(t, length)
}
/// [`Formatter::weekday`] in the app's language.
pub fn weekday(t: impl Civil, length: Length) -> String {
    Formatter::current().weekday(t, length)
}
/// [`Formatter::time`] in the app's language.
pub fn time(t: impl Civil) -> String {
    Formatter::current().time(t)
}
/// [`Formatter::time_with_seconds`] in the app's language.
pub fn time_with_seconds(t: impl Civil) -> String {
    Formatter::current().time_with_seconds(t)
}
/// [`Formatter::date_time`] in the app's language.
pub fn date_time(t: impl Civil, length: Length) -> String {
    Formatter::current().date_time(t, length)
}
#[cfg(feature = "relative")]
/// [`Formatter::relative`] in the app's language.
pub fn relative(t: &ZonedDateTime) -> String {
    Formatter::current().relative(t)
}
#[cfg(feature = "relative")]
/// [`Formatter::relative_to`] in the app's language.
pub fn relative_to(t: &ZonedDateTime, base: &ZonedDateTime) -> String {
    Formatter::current().relative_to(t, base)
}
/// [`Formatter::number`] in the app's language.
pub fn number(n: i64) -> String {
    Formatter::current().number(n)
}
/// [`Formatter::decimal`] in the app's language.
pub fn decimal(x: f64, fraction_digits: u8) -> String {
    Formatter::current().decimal(x, fraction_digits)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ZonedDateTime;
    use jiff::civil::date;

    fn f(l: &str) -> Formatter {
        Formatter::new(l).unwrap()
    }

    #[test]
    fn dates_and_times() {
        let t = date(2026, 3, 29).at(14, 5, 9, 0);
        let en = f("en");
        assert_eq!(en.date(t, Length::Short), "3/29/26");
        assert_eq!(en.date(t, Length::Medium), "Mar 29, 2026");
        assert_eq!(en.date(t, Length::Long), "March 29, 2026");
        assert_eq!(en.weekday_date(t, Length::Long), "Sunday, March 29, 2026");
        assert_eq!(en.month_day(t, Length::Medium), "Mar 29");
        assert_eq!(en.month_year(t, Length::Long), "March 2026");
        assert_eq!(en.weekday(t, Length::Long), "Sunday");
        assert_eq!(en.time(t), "2:05\u{202f}PM");
        assert_eq!(en.time_with_seconds(t), "2:05:09\u{202f}PM");
        assert_eq!(
            en.date_time(t, Length::Medium),
            "Mar 29, 2026, 2:05\u{202f}PM"
        );
        assert_eq!(f("en-GB").date(t, Length::Short), "29/03/2026");
        assert_eq!(f("en-US-u-hc-h23").time(t), "14:05");

        let de = f("de");
        assert_eq!(de.date(t, Length::Medium), "29.03.2026");
        assert_eq!(de.date(t, Length::Long), "29. März 2026");
        assert_eq!(de.time(t), "14:05");
        assert_eq!(de.weekday(t, Length::Long), "Sonntag");
        assert_eq!(f("ru").date(t, Length::Long), "29 марта 2026\u{202f}г.");
    }

    #[test]
    fn zoned_keeps_its_time_zone() {
        let t: ZonedDateTime = "2026-03-29T01:30:00Z[UTC]".parse().unwrap();
        let berlin = t.in_tz("Europe/Berlin").unwrap();
        let tokyo = t.in_tz("Asia/Tokyo").unwrap();
        // Berlin moved to summer time at 01:00 UTC that day.
        assert_eq!(f("de").time(&berlin), "03:30");
        assert_eq!(f("de").time(&tokyo), "10:30");
    }

    #[cfg(feature = "relative")]
    #[test]
    fn relative_times() {
        let base: ZonedDateTime = "2026-03-29T12:00:00+02:00[Europe/Berlin]".parse().unwrap();
        let en = f("en");
        let at = |s: &str| -> ZonedDateTime { s.parse().unwrap() };
        let r = |s: &str| en.relative_to(&at(s), &base);
        assert_eq!(r("2026-03-29T12:00:00+02:00[Europe/Berlin]"), "now");
        assert_eq!(
            r("2026-03-29T12:00:30+02:00[Europe/Berlin]"),
            "in 30 seconds"
        );
        assert_eq!(
            r("2026-03-29T11:55:00+02:00[Europe/Berlin]"),
            "5 minutes ago"
        );
        assert_eq!(r("2026-03-29T15:00:00+02:00[Europe/Berlin]"), "in 3 hours");
        assert_eq!(r("2026-03-28T09:00:00+01:00[Europe/Berlin]"), "yesterday");
        assert_eq!(r("2026-03-30T13:00:00+02:00[Europe/Berlin]"), "tomorrow");
        assert_eq!(r("2026-04-01T08:00:00+02:00[Europe/Berlin]"), "in 3 days");
        assert_eq!(r("2026-04-12T12:00:00+02:00[Europe/Berlin]"), "in 2 weeks");
        assert_eq!(
            r("2026-01-10T12:00:00+01:00[Europe/Berlin]"),
            "2 months ago"
        );
        assert_eq!(r("2028-05-01T12:00:00+02:00[Europe/Berlin]"), "in 2 years");
        assert_eq!(
            f("de").relative_to(&at("2026-03-28T09:00:00+01:00[Europe/Berlin]"), &base),
            "gestern"
        );
        assert_eq!(
            f("ru").relative_to(&at("2026-04-01T08:00:00+02:00[Europe/Berlin]"), &base),
            "через 3 дня"
        );
    }

    #[test]
    fn numbers() {
        assert_eq!(f("en").number(1_234_567), "1,234,567");
        assert_eq!(f("de").number(-1_234_567), "-1.234.567");
        assert_eq!(f("ru").number(1_234_567), "1\u{a0}234\u{a0}567");
        assert_eq!(f("en").decimal(1234.5, 2), "1,234.50");
        assert_eq!(f("de").decimal(1.23456, 2), "1,23");
        assert_eq!(f("en").decimal(2.5, 0), "3");
        assert_eq!(f("en").decimal(f64::NAN, 2), "NaN");
    }

    #[test]
    fn bad_locale() {
        assert!(Formatter::new("not a locale").is_err());
        assert_eq!(f("de_AT").locale(), "de-AT");
    }
}

