# datetime

Dates and times for app logic: [jiff](https://docs.rs/jiff) for the computation (time zones,
daylight saving, calendar arithmetic, parsing) and [ICU4X](https://icu4x.unicode.org) for writing dates,
times, relative times and numbers the way the app's language writes them. Pure Rust: no adapter, no
setup, the same output on iOS and Android.

For formats that follow the user's system settings (12/24-hour clock, region formats), see the
[`system_format`](../system_format) module.

## Setup

`app-logic/Cargo.toml`:

```toml
datetime = { package = "realnative-datetime", version = "0.1.0-alpha.10" }   # or { path = "<framework>/modules/datetime" }
```

## Features

| Feature | What | Size in the app's library |
|---|---|---|
| (none: `default-features = false`) | jiff, `now()`, `time_zone()` | jiff only |
| `format` (default) | `Formatter`, `date`, `time`, `date_time`, `number`, `decimal`, … (ICU4X, locale data of every language compiled in) | about +0.95 MB |
| `relative` (default, implies `format`) | `relative`, `relative_to` ("yesterday", "in 2 weeks"; ICU4X's pre-release `icu_experimental`, pinned) | about +0.27 MB |

```toml
datetime = { package = "realnative-datetime", version = "0.1.0-alpha.10", default-features = false, features = ["format"] }
```

## Use

```rust
use datetime::{Length, ToSpan, ZonedDateTime};

let now = datetime::now();                                   // in the device's time zone
let meeting: ZonedDateTime = now.in_tz("Asia/Tokyo")?;      // the same instant in Tokyo
let tomorrow = now.checked_add(1.day())?;

datetime::date(&now, Length::Medium);        // "Mar 29, 2026" · "29.03.2026" · "29 мар. 2026 г."
datetime::time(&meeting);                    // "4:30 PM" · "16:30"
datetime::date_time(&now, Length::Short);    // "3/29/26, 9:30 AM"
datetime::weekday_date(&now, Length::Long);  // "Sunday, March 29, 2026"
datetime::relative(&tomorrow);               // "tomorrow" · "morgen" · "завтра"
datetime::number(1_234_567);                 // "1,234,567" · "1.234.567" · "1 234 567"
datetime::decimal(1234.5, 2);                // "1,234.50" · "1.234,50"
```

The free functions format in the app's language (Locon, follows `realnative_l10n::set_language`),
with the device's region when the device uses the same language (`en-GB`: "29/03/2026"). For another
locale: `datetime::Formatter::new("de-CH")?.date(&now, Length::Long)`.

| Function | `en` | `de` |
|---|---|---|
| `date(t, Short / Medium / Long)` | 3/29/26 · Mar 29, 2026 · March 29, 2026 | 29.03.26 · 29.03.2026 · 29. März 2026 |
| `weekday_date(t, Long)` | Sunday, March 29, 2026 | Sonntag, 29. März 2026 |
| `month_day(t, Medium)` | Mar 29 | 29. März |
| `month_year(t, Long)` | March 2026 | März 2026 |
| `weekday(t, Long)` | Sunday | Sonntag |
| `time(t)` / `time_with_seconds(t)` | 2:05 PM · 2:05:09 PM | 14:05 · 14:05:09 |
| `date_time(t, Medium)` | Mar 29, 2026, 2:05 PM | 29.03.2026, 14:05 |
| `relative(t)` / `relative_to(t, base)` | now · in 5 minutes · yesterday · in 2 weeks | jetzt · in 5 Minuten · gestern · in 2 Wochen |
| `number(n)` / `decimal(x, digits)` | 1,234,567 · 1,234.50 | 1.234.567 · 1.234,50 |

Use `datetime::now()` and `datetime::time_zone()` for the device's time zone, not jiff's
`Zoned::now()` / `TimeZone::system()`: on Android 7.0 and 7.1 jiff cannot read the setting and falls
back to UTC.

`t` is a `ZonedDateTime` (in its own time zone), a `civil::DateTime`, `civil::Date`, `civil::Time` or
a `Timestamp` (in the device's time zone).
