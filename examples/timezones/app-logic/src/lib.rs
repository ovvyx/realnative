//! App logic of Time Zones: one meeting, set in Berlin, shown in five cities. Dates, times, the
//! countdown and the distance are formatted in the app's language (the `datetime` module, ICU4X), and
//! once more the way the system settings format them (the `system_format` module).
use datetime::{Length, ToSpan, ZonedDateTime};
use locon::t;
use std::sync::Mutex;
use system_format::Style;

uniffi::setup_scaffolding!();
// Localization (Locon): locales/*.json embedded; the UI reads its strings from here.
realnative_l10n::setup!(source = "en");
realnative_logic::setup!();

/// The cities the meeting is shown in (IANA names); the meeting is set in the first.
const CITIES: [&str; 5] = ["Europe/Berlin", "America/New_York", "Asia/Tokyo", "Asia/Kolkata", "Australia/Sydney"];
/// Great-circle distance Berlin–Tokyo in km.
const DISTANCE_KM: f64 = 8918.4;

/// One city: its name, the meeting there, the UTC offset and the day compared to Berlin.
#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct CityRow {
    pub id: String,
    pub name: String,
    pub time: String,
    pub detail: String,
}

/// Everything the screen shows, formatted.
#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct MeetingVm {
    pub now: String,
    pub meeting: String,
    pub countdown: String,
    pub cities: Vec<CityRow>,
    pub distance: String,
    pub system_meeting: String,
    pub system_countdown: String,
    pub system_distance: String,
    pub system_settings: String,
}

#[derive(uniffi::Enum, Clone, Copy, Debug)]
pub enum MeetingEvent {
    Refresh,
    Earlier,
    Later,
    English,
    German,
    Russian,
}

fn city_name(zone: &str) -> String {
    match zone {
        "Europe/Berlin" => t!("Berlin"),
        "America/New_York" => t!("New York"),
        "Asia/Tokyo" => t!("Tokyo"),
        "Asia/Kolkata" => t!("Kolkata"),
        "Australia/Sydney" => t!("Sydney"),
        other => other.to_string(),
    }
}

/// "UTC+5:30".
fn offset(t: &ZonedDateTime) -> String {
    let secs = t.offset().seconds();
    let (sign, secs) = if secs < 0 { ('−', -secs) } else { ('+', secs) };
    let (h, m) = (secs / 3600, secs % 3600 / 60);
    if m == 0 { format!("UTC{sign}{h}") } else { format!("UTC{sign}{h}:{m:02}") }
}

fn row(meeting: &ZonedDateTime, zone: &str) -> CityRow {
    let there = meeting.in_tz(zone).expect("a zone of the tz database");
    let day = match (there.date() - meeting.date()).get_days() {
        0 => t!("same day"),
        1 => t!("next day"),
        -1 => t!("previous day"),
        _ => String::new(),
    };
    CityRow {
        id: zone.to_string(),
        name: city_name(zone),
        time: datetime::date_time(&there, Length::Medium),
        detail: format!("{} · {day}", offset(&there)),
    }
}

pub struct Meeting {
    at: Mutex<ZonedDateTime>,
}

impl Default for Meeting {
    fn default() -> Self {
        // The day Berlin moves its clocks forward: before 03:00 the offset is +1, after it +2.
        let at = "2026-03-29T09:30:00[Europe/Berlin]".parse().expect("a valid date");
        Self { at: Mutex::new(at) }
    }
}

#[derive(uniffi::Object, Default)]
pub struct MeetingLogic(Meeting);

#[uniffi::export]
impl MeetingLogic {
    #[uniffi::constructor]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn view(&self) -> MeetingVm {
        let at = self.0.at.lock().unwrap().clone();
        let now = datetime::now();
        let clock = match system_format::uses_24_hour_clock() {
            Some(true) => t!("24-hour clock"),
            Some(false) => t!("12-hour clock"),
            None => String::new(),
        };
        let zone = system_format::time_zone();
        MeetingVm {
            now: t!("Now: {time}", time = datetime::date_time(&now, Length::Long)),
            meeting: t!(
                "{date} at {time} in Berlin",
                date = datetime::weekday_date(&at, Length::Long),
                time = datetime::time(&at)
            ),
            countdown: datetime::relative(&at),
            cities: CITIES.iter().map(|z| row(&at, z)).collect(),
            distance: t!("Berlin to Tokyo: {km} km", km = datetime::decimal(DISTANCE_KM, 1)),
            system_meeting: system_format::date_time(&at, Style::Full, Style::Short),
            system_countdown: system_format::relative(&at),
            system_distance: t!("Berlin to Tokyo: {km} km", km = system_format::decimal(DISTANCE_KM, 1)),
            system_settings: [clock, zone.iana_name().unwrap_or_default().to_string()]
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(" · "),
        }
    }

    pub async fn handle(&self, event: MeetingEvent) -> MeetingVm {
        {
            let mut at = self.0.at.lock().unwrap();
            match event {
                MeetingEvent::Refresh => {}
                MeetingEvent::Earlier => *at = at.checked_sub(1.hour()).unwrap_or(at.clone()),
                MeetingEvent::Later => *at = at.checked_add(1.hour()).unwrap_or(at.clone()),
                MeetingEvent::English => realnative_l10n::set_language(Some("en")),
                MeetingEvent::German => realnative_l10n::set_language(Some("de")),
                MeetingEvent::Russian => realnative_l10n::set_language(Some("ru")),
            }
        }
        self.view()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_meeting_in_every_city() {
        let m = MeetingLogic::new();
        let v = m.view();
        let times: Vec<&str> = v.cities.iter().map(|c| c.time.as_str()).collect();
        assert_eq!(
            times,
            [
                "Mar 29, 2026, 9:30\u{202f}AM",
                "Mar 29, 2026, 3:30\u{202f}AM",
                "Mar 29, 2026, 4:30\u{202f}PM",
                "Mar 29, 2026, 1:00\u{202f}PM",
                "Mar 29, 2026, 6:30\u{202f}PM",
            ]
        );
        assert_eq!(v.cities[3].detail, "UTC+5:30 · same day");
        assert_eq!(v.cities[1].detail, "UTC−4 · same day");
        assert_eq!(v.distance, "Berlin to Tokyo: 8,918.4 km");
    }

    #[test]
    fn earlier_crosses_the_clock_change() {
        let m = MeetingLogic::new();
        for _ in 0..7 {
            pollster::block_on(m.handle(MeetingEvent::Earlier));
        }
        // 09:30 CEST − 7 h = 01:30 CET: only six hours earlier on the clock.
        let v = m.view();
        assert_eq!(v.cities[0].time, "Mar 29, 2026, 1:30\u{202f}AM");
        assert_eq!(v.cities[0].detail, "UTC+1 · same day");
        assert_eq!(v.cities[4].detail, "UTC+11 · same day");
        assert_eq!(v.cities[1].time, "Mar 28, 2026, 8:30\u{202f}PM");
        assert_eq!(v.cities[1].detail, "UTC−4 · previous day");
    }
}
