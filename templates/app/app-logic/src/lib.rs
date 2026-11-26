//! App logic: all state, decisions and formatting live here. The UI only displays view models.
use std::sync::Mutex;

uniffi::setup_scaffolding!();
// Localization (Locon): locales/*.json embedded; the UI reads its strings from here.
realnative_l10n::setup!(source = "en");
// `realnative_logic::notify_ui()` and the query cache: data that arrives without an event reaches the UI.
realnative_logic::setup!();

/// Everything the counter screen displays, already formatted.
#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct CounterVm {
    pub greeting: String,
    pub label: String,
    pub details: String,
    pub can_reset: bool,
}

#[derive(uniffi::Enum, Clone, Copy, Debug)]
pub enum CounterEvent {
    Increment,
    Reset,
}

#[uniffi::export]
pub fn greeting() -> String {
    "Hello from Rust".to_string()
}

#[derive(uniffi::Object, Default)]
pub struct Counter {
    count: Mutex<i64>,
}

#[uniffi::export]
impl Counter {
    #[uniffi::constructor]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn view(&self) -> CounterVm {
        let c = *self.count.lock().unwrap();
        CounterVm {
            greeting: greeting(),
            label: format!("Count: {c}"),
            details: format!("{c} is {}", if c % 2 == 0 { "even" } else { "odd" }),
            can_reset: c != 0,
        }
    }

    pub fn handle(&self, event: CounterEvent) -> CounterVm {
        {
            let mut c = self.count.lock().unwrap();
            match event {
                CounterEvent::Increment => *c = c.saturating_add(1),
                CounterEvent::Reset => *c = 0,
            }
        }
        self.view()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn increments_and_resets() {
        let c = Counter::new();
        assert!(!c.view().can_reset);
        assert_eq!(c.handle(CounterEvent::Increment).label, "Count: 1");
        assert_eq!(c.handle(CounterEvent::Increment).details, "2 is even");
        assert!(!c.handle(CounterEvent::Reset).can_reset);
    }
}
