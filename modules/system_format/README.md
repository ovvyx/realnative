# system_format

Dates, times, relative times and numbers formatted by the platform with the user's system settings:
`DateFormatter`, `RelativeDateTimeFormatter` and `NumberFormatter` on iOS, `android.icu.text` on
Android. The words are in the app's language; the region's formats and the user's choices (the
12/24-hour clock, on iOS also the number separators and the first weekday) come from the system.

Use it where the user expects their own settings, typically times of day. For output that is the same
on every device, use the [`datetime`](../datetime) module (ICU4X). This module uses only datetime's jiff
part: an app that formats with the platform alone carries no ICU4X. Without the adapter (unit tests)
the functions write plain ISO 8601 text ("2026-03-29 14:05").

## Setup

1. `app-logic/Cargo.toml`, then `realnative generate`:
   ```toml
   system-format = { package = "realnative-system-format", version = "0.1.0-alpha.12" }
   ```
2. Pass the adapter when the app starts:
   - iOS (`App.swift`): `RealNative.install(Platform(systemFormat: FoundationSystemFormat()))`
   - Android (`MainActivity`): `RealNative.install(Platform(systemFormat = IcuSystemFormat(this)))`

## Use

```rust
use system_format::Style;

let t = datetime::now();
system_format::time(&t);                                   // "4:30 PM", or "16:30" with 24-hour time on
system_format::date(&t, Style::Medium);                    // "Mar 29, 2026"
system_format::date_time(&t, Style::Short, Style::Short);  // "3/29/26, 4:30 PM"
system_format::relative(&t);                               // "now"
system_format::decimal(1234.5, 2);                         // "1,234.50"
system_format::uses_24_hour_clock();                       // Some(false)
system_format::time_zone();                                // the device's time zone (jiff)
```

| Contract | iOS | Android (API 24+) |
|---|---|---|
| `date_time` | `DateFormatter` date / time styles | `android.icu.text.DateFormat` styles; the time part follows `DateFormat.is24HourFormat` |
| `relative` | `RelativeDateTimeFormatter` (`.named`, `.full`) | `android.icu.text.RelativeDateTimeFormatter` |
| `decimal` | `NumberFormatter` (`.decimal`, half up) | `android.icu.text.NumberFormat` (half up) |
| `uses_24_hour_clock` | the `j` skeleton of the current locale | `DateFormat.is24HourFormat` |
| `time_zone`, `locale` | `TimeZone.current`, `Locale.autoupdatingCurrent` | `TimeZone.getDefault()`, `Locale.getDefault(FORMAT)` |

Styles are the platforms' own, so the text differs between platforms and OS versions ("…, 9:30
vorm." on Android 7 in German, "… um 9:30 AM" on newer versions). With another app language, iOS takes
number separators from the region (German words on a US phone: "8,918.4") and Android from the
language ("8.918,4").
