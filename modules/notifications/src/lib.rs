//! Local notifications: shown now, after a delay, at a date or repeating (daily, weekly, monthly,
//! yearly); Android channels; data and taps for app logic; a tap can open a deep link of the app
//! (`.link(..)` in `#[rn::app]`). iOS `UNUserNotificationCenter`, Android `NotificationManager` with
//! `AlarmManager` (exact when the app may, kept across restarts of the device).
use realnative::rn;
use std::collections::HashMap;

uniffi::setup_scaffolding!();

#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum NotificationError {
    /// The notification cannot be scheduled as given (a repeating interval under 60 s on iOS, a
    /// date in the past, an hour over 23).
    #[error("invalid notification: {detail}")]
    Invalid { detail: String },
    #[error("platform failure: {detail}")]
    Platform { detail: String },
}

impl From<uniffi::UnexpectedUniFFICallbackError> for NotificationError {
    fn from(e: uniffi::UnexpectedUniFFICallbackError) -> Self {
        Self::Platform { detail: e.reason }
    }
}

/// When a notification is shown. Times are the device's local time.
#[derive(Debug, Clone, PartialEq, uniffi::Enum)]
pub enum Trigger {
    /// At once.
    Now,
    /// After `seconds`; with `repeats`, again every `seconds` (at least 60 on iOS).
    After { seconds: f64, repeats: bool },
    /// At a moment (milliseconds since 1970).
    Date { epoch_ms: i64 },
    /// Every day at `hour:minute`.
    Daily { hour: u8, minute: u8 },
    /// Every week on `weekday` (1 Monday … 7 Sunday) at `hour:minute`.
    Weekly { weekday: u8, hour: u8, minute: u8 },
    /// Every month on `day` (1 … 31; months without it are skipped) at `hour:minute`.
    Monthly { day: u8, hour: u8, minute: u8 },
    /// Every year on `month` (1 … 12) `day` at `hour:minute`.
    Yearly { month: u8, day: u8, hour: u8, minute: u8 },
}

/// One notification.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct Notification {
    /// Scheduling the same id again replaces it; `cancel` takes it.
    pub id: String,
    pub title: String,
    /// iOS: a line under the title; Android: the sub text.
    pub subtitle: String,
    pub body: String,
    pub trigger: Trigger,
    /// Keys app logic gets back when the notification is shown or tapped.
    pub data: HashMap<String, String>,
    /// A deep link of the app opened when the user taps it (`myapp://projects/7`).
    pub link: Option<String>,
    /// The system's notification sound.
    pub sound: bool,
    /// iOS: the number on the app icon when it is shown (`None`: unchanged).
    pub badge: Option<u32>,
    /// Android: the channel (`set_channel`); `None`: the module's default channel.
    pub channel: Option<String>,
}

impl Notification {
    /// A notification with the common defaults: no subtitle, data, link, badge or channel; sound on.
    pub fn new(id: impl Into<String>, title: impl Into<String>, body: impl Into<String>, trigger: Trigger) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            subtitle: String::new(),
            body: body.into(),
            trigger,
            data: HashMap::new(),
            link: None,
            sound: true,
            badge: None,
            channel: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum Importance {
    /// No sound, not in the status bar.
    Min,
    /// No sound.
    Low,
    /// Sound.
    Default,
    /// Sound and a heads-up banner.
    High,
    Max,
}

/// An Android notification channel (users can change it in the system settings; the system keeps
/// its importance once created). Ignored on iOS.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct Channel {
    pub id: String,
    /// Shown in the system settings; setting the channel again renames it (a language change).
    pub name: String,
    pub description: String,
    pub importance: Importance,
    pub sound: bool,
    /// Off and on durations in milliseconds (`[0, 500, 200, 500]`); empty: the default.
    pub vibration: Vec<i64>,
    /// The notification light's color (`#769D72`), if any.
    pub light_color: Option<String>,
    /// The content is shown on the lock screen.
    pub show_on_lock_screen: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum PermissionStatus {
    Granted,
    /// iOS: delivered quietly to the notification center until the user decides.
    Provisional,
    Denied,
    /// Not asked yet.
    Undetermined,
}

/// What to ask for (iOS; Android has one permission).
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct PermissionRequest {
    pub alert: bool,
    pub sound: bool,
    pub badge: bool,
    /// iOS: no prompt; notifications go quietly to the notification center.
    pub provisional: bool,
}

impl Default for PermissionRequest {
    fn default() -> Self {
        Self { alert: true, sound: true, badge: true, provisional: false }
    }
}

/// A notification scheduled and not shown yet (repeating ones stay).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct Scheduled {
    pub notification: Notification,
    /// The next time it is shown (ms since 1970), if the system says.
    pub next_ms: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, uniffi::Enum)]
pub enum NotificationEvent {
    /// Shown while the app is open.
    Shown { id: String, data: HashMap<String, String> },
    /// The user tapped it (its link, if any, is opened as well).
    Opened { id: String, data: HashMap<String, String> },
}

/// UI-scoped: asking for permission needs the visible UI (Android activity, iOS alert). The tap that
/// started the app is kept from launch (`opened_notification`).
#[rn::platform(scope = "ui")]
pub trait Notifications: Send + Sync {
    /// Asks the user (the system prompt the first time); the answer.
    async fn request_permission(&self, request: PermissionRequest) -> Result<PermissionStatus, NotificationError>;
    /// The current permission, without asking.
    async fn permission(&self) -> Result<PermissionStatus, NotificationError>;
    /// Android: creates or updates a channel. iOS: nothing.
    async fn set_channel(&self, channel: Channel) -> Result<(), NotificationError>;
    async fn delete_channel(&self, id: String) -> Result<(), NotificationError>;
    async fn schedule(&self, notification: Notification) -> Result<(), NotificationError>;
    /// Removes a scheduled notification and the shown one with that id.
    async fn cancel(&self, id: String) -> Result<(), NotificationError>;
    /// Removes every scheduled notification of the app.
    async fn cancel_all(&self) -> Result<(), NotificationError>;
    /// The notifications scheduled and not shown yet, by id.
    async fn pending(&self) -> Result<Vec<Scheduled>, NotificationError>;
    /// Ids of the notifications shown in the notification center.
    async fn delivered(&self) -> Result<Vec<String>, NotificationError>;
    /// Removes shown notifications: one, or all with `None`.
    async fn dismiss(&self, id: Option<String>) -> Result<(), NotificationError>;
    /// The number on the app icon (0 clears it). Android: launchers show their own dot.
    async fn set_badge(&self, count: u32) -> Result<(), NotificationError>;
    /// The notification whose tap started the app, once.
    async fn opened_notification(&self) -> Result<Option<NotificationEvent>, NotificationError>;
    /// Waits for the next event. Call it in a loop while the UI exists.
    async fn next_event(&self) -> Result<NotificationEvent, NotificationError>;
}

/// Checks the fields both platforms need, before they get them (`Invalid` with the reason). The
/// adapters call it before scheduling.
#[uniffi::export]
pub fn validate_notification(n: Notification) -> Result<(), NotificationError> {
    validate(&n)
}

/// [`validate_notification`] for app logic.
pub fn validate(n: &Notification) -> Result<(), NotificationError> {
    let bad = |detail: &str| Err(NotificationError::Invalid { detail: format!("{}: {detail}", n.id) });
    let time = |hour: u8, minute: u8| hour < 24 && minute < 60;
    match n.trigger {
        Trigger::After { seconds, repeats } if seconds < 0.0 || (repeats && seconds < 60.0) => {
            bad("an interval must not be negative, and a repeating one at least 60 s")
        }
        Trigger::Daily { hour, minute } if !time(hour, minute) => bad("hour 0…23, minute 0…59"),
        Trigger::Weekly { weekday, hour, minute } if !(1..=7).contains(&weekday) || !time(hour, minute) => {
            bad("weekday 1 (Monday) … 7 (Sunday), hour 0…23, minute 0…59")
        }
        Trigger::Monthly { day, hour, minute } if !(1..=31).contains(&day) || !time(hour, minute) => {
            bad("day 1…31, hour 0…23, minute 0…59")
        }
        Trigger::Yearly { month, day, hour, minute }
            if !(1..=12).contains(&month) || !(1..=31).contains(&day) || !time(hour, minute) =>
        {
            bad("month 1…12, day 1…31, hour 0…23, minute 0…59")
        }
        _ if n.id.is_empty() => bad("an id is needed"),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn triggers_out_of_range_are_rejected() {
        let n = |t| Notification::new("x", "t", "b", t);
        assert!(validate(&n(Trigger::Weekly { weekday: 1, hour: 8, minute: 55 })).is_ok());
        assert!(validate(&n(Trigger::Weekly { weekday: 0, hour: 8, minute: 55 })).is_err());
        assert!(validate(&n(Trigger::Daily { hour: 24, minute: 0 })).is_err());
        assert!(validate(&n(Trigger::After { seconds: 30.0, repeats: true })).is_err());
        assert!(validate(&n(Trigger::After { seconds: 30.0, repeats: false })).is_ok());
        assert!(validate(&n(Trigger::Yearly { month: 13, day: 1, hour: 0, minute: 0 })).is_err());
        assert!(validate(&Notification::new("", "t", "b", Trigger::Now)).is_err());
    }
}
