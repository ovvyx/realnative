//! App logic of the QR and barcode scanner: codes from the camera or a photo, what each one holds
//! (a link, Wi-Fi, a contact, ...) and what can be done with it, and the history of scans kept on
//! the device. Nothing leaves the phone: no network, no analytics.
use barcode_scanner::{Barcode, Content, WifiSecurity};
use locon::t;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

uniffi::setup_scaffolding!();
// Localization (Locon): locales/*.json embedded; the UI reads its strings from here.
realnative_l10n::setup!(source = "en");
// `realnative_logic::notify_ui()`: codes that arrive from the camera reach the visible screens.
realnative_logic::setup!();

/// Scans kept, newest first.
const HISTORY_LIMIT: usize = 500;
const HISTORY_KEY: &str = "history";

// ---------------------------------------------------------------------------------------------
// History

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
struct Scan {
    id: u64,
    /// `BarcodeFormat::name()` of the code.
    format: String,
    text: String,
    /// Unix seconds.
    at: u64,
}

static HISTORY: Mutex<Option<Vec<Scan>>> = Mutex::new(None);

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// The history, loaded from the device on first use.
fn with_history<R>(f: impl FnOnce(&mut Vec<Scan>) -> R) -> R {
    let mut h = HISTORY.lock().unwrap();
    let list = h.get_or_insert_with(|| storage::kv().ok().and_then(|kv| kv.get(HISTORY_KEY)).unwrap_or_default());
    f(list)
}

fn save(list: &[Scan]) {
    if let Ok(kv) = storage::kv() {
        let _ = kv.set(HISTORY_KEY, list);
    }
}

/// Adds a scan (the same code again moves to the top); its id.
fn record(b: &Barcode) -> u64 {
    with_history(|list| {
        list.retain(|s| s.text != b.text);
        let id = list.iter().map(|s| s.id).max().unwrap_or(0) + 1;
        list.insert(0, Scan { id, format: b.format.name().to_string(), text: b.text.clone(), at: now() });
        list.truncate(HISTORY_LIMIT);
        save(list);
        id
    })
}

fn find(id: u64) -> Option<Scan> {
    with_history(|list| list.iter().find(|s| s.id == id).cloned())
}

fn delete(id: u64) {
    with_history(|list| {
        list.retain(|s| s.id != id);
        save(list);
    });
}

fn clear_history() {
    with_history(|list| {
        list.clear();
        save(list);
    });
}

// ---------------------------------------------------------------------------------------------
// What a code holds, ready to show

/// One code, formatted for the screen.
#[derive(uniffi::Record, Clone, Debug, PartialEq, Default)]
pub struct CodeVm {
    pub id: String,
    /// "Link", "Wi-Fi", "Product", ...
    pub kind: String,
    /// "QR code", "EAN-13", ...
    pub format: String,
    /// The main line: the link, the network name, the number.
    pub title: String,
    /// More lines (the password, an email's subject, a contact's phones).
    pub detail: String,
    pub has_detail: bool,
    /// "2 min ago".
    pub when: String,
    /// What the code is for, done by the system: open a link, call, write, show on a map.
    pub action: String,
    pub action_url: String,
    pub has_action: bool,
    /// "Copy" or "Copy password".
    pub copy_label: String,
}

/// What a scan shows and offers, and the text "Copy" puts on the clipboard.
fn describe(s: &Scan) -> (CodeVm, String) {
    let product = matches!(s.format.as_str(), "EAN-8" | "EAN-13" | "UPC-A" | "UPC-E")
        && s.text.chars().all(|c| c.is_ascii_digit());
    let mut vm = CodeVm {
        id: s.id.to_string(),
        format: s.format.clone(),
        when: ago(now().saturating_sub(s.at)),
        copy_label: t!("Copy"),
        ..Default::default()
    };
    let mut copy = s.text.clone();
    let action = |vm: &mut CodeVm, label: String, url: String| {
        vm.action = label;
        vm.action_url = url;
        vm.has_action = true;
    };
    match barcode_scanner::content(&s.text) {
        _ if product => {
            vm.kind = t!("Product");
            vm.title = s.text.clone();
            action(&mut vm, t!("Search the web"), format!("https://duckduckgo.com/?q={}", s.text));
        }
        Content::Url(url) => {
            vm.kind = t!("Link");
            vm.title = url.clone();
            action(&mut vm, t!("Open link"), url);
        }
        Content::Wifi { ssid, password, security, hidden } => {
            vm.kind = t!("Wi-Fi");
            vm.title = ssid;
            let security = match security {
                WifiSecurity::Open => t!("Open network"),
                WifiSecurity::Wep => "WEP".to_string(),
                WifiSecurity::Wpa => "WPA".to_string(),
            };
            let mut lines = vec![];
            if !password.is_empty() {
                lines.push(t!("Password: {password}", password = password.clone()));
            }
            lines.push(security);
            if hidden {
                lines.push(t!("Hidden network"));
            }
            vm.detail = lines.join("\n");
            if !password.is_empty() {
                vm.copy_label = t!("Copy password");
                copy = password;
            }
        }
        Content::Email { to, subject, body } => {
            vm.kind = t!("Email");
            vm.title = to.clone();
            vm.detail = [subject.clone(), body.clone()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n");
            let mut url = format!("mailto:{to}");
            let params: Vec<String> = [("subject", &subject), ("body", &body)]
                .into_iter()
                .filter(|(_, v)| !v.is_empty())
                .map(|(k, v)| format!("{k}={}", encode(v)))
                .collect();
            if !params.is_empty() {
                url = format!("{url}?{}", params.join("&"));
            }
            action(&mut vm, t!("Write email"), url);
        }
        Content::Phone(number) => {
            vm.kind = t!("Phone number");
            vm.title = number.clone();
            copy = number.clone();
            action(&mut vm, t!("Call"), format!("tel:{}", number.replace(' ', "")));
        }
        Content::Sms { number, body } => {
            vm.kind = t!("SMS");
            vm.title = number.clone();
            vm.detail = body.clone();
            let url = if body.is_empty() { format!("sms:{number}") } else { format!("sms:{number}?body={}", encode(&body)) };
            action(&mut vm, t!("Write SMS"), url);
        }
        Content::Geo { lat, lon } => {
            vm.kind = t!("Location");
            vm.title = format!("{lat:.5}, {lon:.5}");
            action(&mut vm, t!("Show on map"), format!("https://www.openstreetmap.org/?mlat={lat}&mlon={lon}#map=16/{lat}/{lon}"));
        }
        Content::Contact { name, phones, emails, organization } => {
            vm.kind = t!("Contact");
            vm.title = if name.is_empty() { t!("Contact") } else { name };
            vm.detail = [organization].into_iter().chain(phones).chain(emails).filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n");
        }
        Content::Text(text) => {
            vm.kind = t!("Text");
            vm.title = text;
        }
    }
    vm.has_detail = !vm.detail.is_empty();
    (vm, copy)
}

/// Percent-encoding for a mail or SMS body.
fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// "Just now", "5 min ago", "3 h ago", "2 days ago".
fn ago(seconds: u64) -> String {
    match seconds {
        0..60 => t!("Just now"),
        60..3600 => t!("{n} min ago", n = seconds / 60),
        3600..86400 => t!("{n} h ago", n = seconds / 3600),
        _ => t!("{count} days ago", count = seconds / 86400),
    }
}

fn copy_text(text: String) {
    if let Some(c) = clipboard::clipboard() {
        c.set_text(text);
    }
}

// ---------------------------------------------------------------------------------------------
// Scanner screen

#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct ScannerVm {
    /// The camera may be used: the picture shows and reads codes.
    pub camera: bool,
    /// The user refused the camera: the screen says where to allow it.
    pub camera_denied: bool,
    pub torch: bool,
    /// "Light on" / "Light off".
    pub torch_label: String,
    /// The last code read (camera or photo).
    pub has_code: bool,
    pub code: CodeVm,
    /// "No code in this photo", "3 codes found: the first is shown".
    pub status: String,
    pub has_status: bool,
}

#[derive(uniffi::Enum, Clone, Copy, Debug)]
pub enum ScannerEvent {
    Appeared,
    ToggleTorch,
    PickPhoto,
    Copy,
    /// The code panel closed: scanning on.
    Dismiss,
}

#[derive(Default)]
struct ScannerState {
    camera: bool,
    denied: bool,
    torch: bool,
    current: Option<u64>,
    status: String,
}

#[derive(uniffi::Object, Default)]
pub struct Scanner {
    state: Arc<Mutex<ScannerState>>,
}

/// One loop reads the camera's codes for the whole app.
static LISTENING: AtomicBool = AtomicBool::new(false);

#[uniffi::export]
impl Scanner {
    #[uniffi::constructor]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn view(&self) -> ScannerVm {
        let st = self.state.lock().unwrap();
        let code = st.current.and_then(find).map(|s| describe(&s).0);
        ScannerVm {
            camera: st.camera,
            camera_denied: st.denied,
            torch: st.torch && st.camera,
            torch_label: if st.torch { t!("Light off") } else { t!("Light on") },
            has_code: code.is_some(),
            code: code.unwrap_or_default(),
            has_status: !st.status.is_empty(),
            status: st.status.clone(),
        }
    }

    pub async fn handle(&self, event: ScannerEvent) -> ScannerVm {
        match event {
            ScannerEvent::Appeared => {
                if let Some(scanner) = barcode_scanner::barcode_scanner() {
                    let granted = scanner.request_camera().await.unwrap_or(false);
                    {
                        let mut st = self.state.lock().unwrap();
                        st.camera = granted;
                        st.denied = !granted;
                    }
                    if granted && !LISTENING.swap(true, Ordering::SeqCst) {
                        let state = Arc::clone(&self.state);
                        realnative_logic::spawn(async move {
                            while let Ok(b) = scanner.next_scan().await {
                                let id = record(&b);
                                {
                                    let mut st = state.lock().unwrap();
                                    st.current = Some(id);
                                    st.status.clear();
                                }
                                realnative_logic::notify_ui();
                            }
                            LISTENING.store(false, Ordering::SeqCst);
                        });
                    }
                }
            }
            ScannerEvent::ToggleTorch => {
                let mut st = self.state.lock().unwrap();
                st.torch = !st.torch;
            }
            ScannerEvent::PickPhoto => {
                let status = scan_photo().await;
                let mut st = self.state.lock().unwrap();
                match status {
                    Ok((first, n)) => {
                        st.current = Some(first);
                        st.status = if n > 1 { t!("{count} codes found, the first is shown", count = n) } else { String::new() };
                    }
                    Err(message) => {
                        st.current = None;
                        st.status = message;
                    }
                }
            }
            ScannerEvent::Copy => {
                let current = self.state.lock().unwrap().current;
                if let Some(s) = current.and_then(find) {
                    copy_text(describe(&s).1);
                }
            }
            ScannerEvent::Dismiss => {
                let mut st = self.state.lock().unwrap();
                st.current = None;
                st.status.clear();
            }
        }
        self.view()
    }
}

/// Codes in a picked photo, recorded: the first one's id and how many. Err: what to say instead.
async fn scan_photo() -> Result<(u64, usize), String> {
    let (Some(picker), Some(scanner)) = (photo_picker::photo_picker(), barcode_scanner::barcode_scanner()) else {
        return Err(t!("The photo picker is not available"));
    };
    let path = match picker.pick_image().await {
        Ok(Some(path)) => path,
        Ok(None) => return Err(String::new()),
        Err(e) => return Err(e.to_string()),
    };
    let found = scanner.scan_image(path.clone()).await;
    // The picked file is a temporary copy owned by the app.
    let _ = std::fs::remove_file(&path);
    let codes = found.map_err(|e| e.to_string())?;
    // Recorded bottom-up, so the first (top) code is the newest in the history.
    let ids: Vec<u64> = codes.iter().rev().map(record).collect();
    match ids.last() {
        Some(first) => Ok((*first, codes.len())),
        None => Err(t!("No code found in this photo")),
    }
}

// ---------------------------------------------------------------------------------------------
// History screen

#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct HistoryRow {
    pub id: String,
    pub title: String,
    /// "Link · QR code · 5 min ago".
    pub subtitle: String,
}

#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct HistoryVm {
    pub rows: Vec<HistoryRow>,
    pub empty: bool,
    pub summary: String,
}

#[derive(uniffi::Enum, Clone, Copy, Debug)]
pub enum HistoryEvent {
    Clear,
}

#[derive(uniffi::Object, Default)]
pub struct History;

#[uniffi::export]
impl History {
    #[uniffi::constructor]
    pub fn new() -> Self {
        Self
    }

    pub fn view(&self) -> HistoryVm {
        let rows: Vec<HistoryRow> = with_history(|list| list.clone())
            .iter()
            .map(|s| {
                let vm = describe(s).0;
                HistoryRow { id: vm.id, title: vm.title, subtitle: format!("{} · {} · {}", vm.kind, vm.format, vm.when) }
            })
            .collect();
        HistoryVm { empty: rows.is_empty(), summary: t!("{count} scans", count = rows.len()), rows }
    }

    pub fn handle(&self, event: HistoryEvent) -> HistoryVm {
        match event {
            HistoryEvent::Clear => clear_history(),
        }
        self.view()
    }
}

// ---------------------------------------------------------------------------------------------
// One code from the history

#[derive(uniffi::Enum, Clone, Copy, Debug)]
pub enum CodeEvent {
    Copy,
    Delete,
}

#[derive(uniffi::Object)]
pub struct Code {
    id: u64,
}

#[uniffi::export]
impl Code {
    #[uniffi::constructor]
    pub fn new(id: String) -> Self {
        Self { id: id.parse().unwrap_or(0) }
    }

    pub fn view(&self) -> CodeVm {
        find(self.id).map(|s| describe(&s).0).unwrap_or_default()
    }

    pub fn handle(&self, event: CodeEvent) -> CodeVm {
        match event {
            CodeEvent::Copy => {
                if let Some(s) = find(self.id) {
                    copy_text(describe(&s).1);
                }
            }
            CodeEvent::Delete => delete(self.id),
        }
        self.view()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use barcode_scanner::BarcodeFormat;

    fn scan(format: BarcodeFormat, text: &str) -> Scan {
        Scan { id: 1, format: format.name().into(), text: text.into(), at: now() }
    }

    #[test]
    fn each_kind_gets_its_action() {
        let (vm, copy) = describe(&scan(BarcodeFormat::Qr, "https://example.com"));
        assert_eq!((vm.kind.as_str(), vm.action.as_str(), vm.action_url.as_str()), ("Link", "Open link", "https://example.com"));
        assert_eq!(copy, "https://example.com");

        let (vm, copy) = describe(&scan(BarcodeFormat::Qr, "WIFI:T:WPA;S:Home;P:secret;;"));
        assert_eq!((vm.title.as_str(), vm.detail.as_str(), vm.has_action), ("Home", "Password: secret\nWPA", false));
        assert_eq!((vm.copy_label.as_str(), copy.as_str()), ("Copy password", "secret"));

        let (vm, _) = describe(&scan(BarcodeFormat::Ean13, "4006381333931"));
        assert_eq!((vm.kind.as_str(), vm.action_url.as_str()), ("Product", "https://duckduckgo.com/?q=4006381333931"));

        let (vm, _) = describe(&scan(BarcodeFormat::Qr, "mailto:a@b.de?subject=Hi there"));
        assert_eq!(vm.action_url, "mailto:a@b.de?subject=Hi%20there");

        let (vm, _) = describe(&scan(BarcodeFormat::Code128, "ABC-123"));
        assert_eq!((vm.kind.as_str(), vm.title.as_str(), vm.has_action), ("Text", "ABC-123", false));
    }

    #[test]
    fn times_read_naturally() {
        assert_eq!(ago(5), "Just now");
        assert_eq!(ago(300), "5 min ago");
        assert_eq!(ago(7200), "2 h ago");
        assert_eq!(ago(86400 * 3), "3 days ago");
    }

    #[test]
    fn history_keeps_one_entry_per_code_newest_first() {
        *HISTORY.lock().unwrap() = Some(vec![]);
        let a = record(&Barcode { format: BarcodeFormat::Qr, text: "a".into() });
        record(&Barcode { format: BarcodeFormat::Qr, text: "b".into() });
        let again = record(&Barcode { format: BarcodeFormat::Qr, text: "a".into() });
        assert_ne!(a, again);
        let v = History::new().view();
        assert_eq!(v.rows.iter().map(|r| r.title.as_str()).collect::<Vec<_>>(), ["a", "b"]);
        delete(again);
        assert_eq!(History::new().view().rows.len(), 1);
    }
}
