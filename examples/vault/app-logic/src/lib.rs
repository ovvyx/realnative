//! App logic of Vault: the app opens with Face ID / Touch ID / the fingerprint (or the device
//! passcode), keeps one note that only opens after the user authenticates again, and has a signing
//! key whose signatures it verifies the way a server would.
use biometrics::{Access, BiometricError, BiometricStatus, BiometryKind, Prompt, SecurityLevel};
use locon::t;
use p256::ecdsa::signature::Verifier;
use p256::ecdsa::{Signature, VerifyingKey};
use p256::pkcs8::DecodePublicKey;
use std::sync::Mutex;

uniffi::setup_scaffolding!();
// Localization (Locon): locales/*.json embedded; the UI reads its strings from here.
realnative_l10n::setup!(source = "en");
realnative_logic::setup!();

const NOTE: &str = "note";
const KEY: &str = "device";

#[derive(Default)]
struct State {
    status: Option<BiometricStatus>,
    unlocked: bool,
    draft: String,
    has_note: bool,
    /// The note as last opened (cleared when the vault locks).
    opened: Option<String>,
    /// SHA-256 fingerprint of the public key, while there is one.
    key: Option<String>,
    /// What the last action did.
    message: String,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    let mut g = STATE.lock().unwrap();
    f(g.get_or_insert_with(State::default))
}

/// "Face ID", "Touch ID", "fingerprint"… as the device has it.
fn method_name(s: &BiometricStatus) -> String {
    let face = s.kinds.contains(&BiometryKind::Face);
    let finger = s.kinds.contains(&BiometryKind::Fingerprint);
    let iris = s.kinds.contains(&BiometryKind::Iris);
    match (cfg!(target_os = "ios"), face, finger, iris) {
        (true, true, _, _) => t!("Face ID"),
        (true, _, true, _) => t!("Touch ID"),
        (true, _, _, true) => t!("Optic ID"),
        (false, true, true, _) => t!("Fingerprint or face"),
        (false, _, true, _) => t!("Fingerprint"),
        (false, true, _, _) => t!("Face unlock"),
        (false, _, _, true) => t!("Iris"),
        _ => t!("Biometrics"),
    }
}

fn device_line(s: &BiometricStatus) -> String {
    match s.level {
        SecurityLevel::BiometricStrong | SecurityLevel::BiometricWeak => t!("{method} is set up", method = method_name(s)),
        SecurityLevel::DeviceCredential if s.has_hardware => t!("{method} is not set up: the passcode opens the vault", method = method_name(s)),
        SecurityLevel::DeviceCredential => t!("No biometrics: the passcode opens the vault"),
        SecurityLevel::None => t!("No passcode on this device: the vault is open"),
    }
}

/// An error as the user should read it; `None` when the user just closed the prompt.
fn error_line(e: &BiometricError) -> Option<String> {
    Some(match e {
        BiometricError::UserCancel | BiometricError::AppCancel | BiometricError::SystemCancel => return None,
        BiometricError::UserFallback => t!("Use your passcode instead"),
        BiometricError::NotAvailable => t!("Biometrics are not available right now"),
        BiometricError::NotEnrolled => t!("Set up biometrics in the system settings first"),
        BiometricError::PasscodeNotSet => t!("Set a device passcode first"),
        BiometricError::Lockout { .. } => t!("Too many attempts: unlock the device with its passcode first"),
        BiometricError::KeyInvalidated => t!("Biometrics changed on this device: the note was deleted for safety"),
        BiometricError::AuthenticationFailed => t!("Not recognized"),
        BiometricError::KeyNotFound => t!("There is no key"),
        other => t!("Something went wrong: {error}", error = other.to_string()),
    })
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02X}")).collect()
}

/// A short fingerprint of a public key, to tell keys apart.
fn fingerprint(public_key: &[u8]) -> String {
    use sha2::Digest;
    let d = sha2::Sha256::digest(public_key);
    hex(&d[..8]).as_bytes().chunks(4).map(|c| String::from_utf8_lossy(c).into_owned()).collect::<Vec<_>>().join(" ")
}

/// What a server does with a signature: checks it against the public key it was given.
pub fn verify(public_key_der: &[u8], payload: &[u8], signature_der: &[u8]) -> bool {
    let (Ok(key), Ok(sig)) = (VerifyingKey::from_public_key_der(public_key_der), Signature::from_der(signature_der)) else {
        return false;
    };
    key.verify(payload, &sig).is_ok()
}

#[derive(uniffi::Record, Clone, Debug, PartialEq, Default)]
pub struct VaultVm {
    pub device: String,
    pub locked: bool,
    pub unlock_label: String,
    pub message: String,
    pub has_message: bool,
    pub draft: String,
    pub can_save: bool,
    pub has_note: bool,
    pub note: String,
    pub note_opened: bool,
    pub has_key: bool,
    pub key: String,
}

#[derive(uniffi::Enum, Clone, Debug)]
pub enum VaultEvent {
    Appeared,
    Unlock,
    Lock,
    DraftChanged(String),
    SaveNote,
    OpenNote,
    DeleteNote,
    CreateKey,
    Sign,
    DeleteKey,
}

#[derive(uniffi::Object, Default)]
pub struct Vault;

#[uniffi::export]
impl Vault {
    #[uniffi::constructor]
    pub fn new() -> Self {
        Self
    }

    pub fn view(&self) -> VaultVm {
        with(|st| VaultVm {
            device: st.status.as_ref().map(device_line).unwrap_or_default(),
            locked: !st.unlocked,
            unlock_label: match &st.status {
                Some(s) if s.enrolled => t!("Unlock with {method}", method = method_name(s)),
                _ => t!("Unlock"),
            },
            has_message: !st.message.is_empty(),
            message: st.message.clone(),
            draft: st.draft.clone(),
            can_save: !st.draft.trim().is_empty(),
            has_note: st.has_note,
            note_opened: st.opened.is_some(),
            note: st.opened.clone().unwrap_or_default(),
            has_key: st.key.is_some(),
            key: st.key.as_ref().map(|k| t!("Key {fingerprint}", fingerprint = k)).unwrap_or_default(),
        })
    }

    pub async fn handle(&self, event: VaultEvent) -> VaultVm {
        let Some(b) = biometrics::biometrics() else { return self.view() };
        let reason = |text: String| Prompt::new(text).cancel_label(t!("Cancel"));
        // The passcode opens the note and the key too: devices without biometrics can still use them.
        let access = Access { allow_device_credential: true, ..Access::default() };
        match event {
            VaultEvent::Appeared => {
                let status = b.status().await.ok();
                let has_note = b.has_secret(NOTE.into()).await.unwrap_or(false);
                let key = b.public_key(KEY.into()).await.ok().flatten().map(|k| fingerprint(&k));
                with(|st| {
                    st.status = status;
                    st.has_note = has_note;
                    st.key = key;
                });
            }
            VaultEvent::Unlock => {
                let r = biometrics::unlock(b.as_ref(), reason(t!("Open your vault"))).await;
                with(|st| match r {
                    Ok(()) => {
                        st.unlocked = true;
                        st.message.clear();
                    }
                    Err(e) => st.message = error_line(&e).unwrap_or_default(),
                });
            }
            VaultEvent::Lock => with(|st| {
                st.unlocked = false;
                st.opened = None;
                st.message.clear();
            }),
            VaultEvent::DraftChanged(s) => with(|st| st.draft = s),
            VaultEvent::SaveNote => {
                let text = with(|st| st.draft.trim().to_string());
                let r = b.set_secret(NOTE.into(), text.clone(), access).await;
                with(|st| match r {
                    Ok(()) => {
                        st.has_note = true;
                        st.draft.clear();
                        st.opened = None;
                        st.message = t!("Note saved");
                    }
                    Err(e) => st.message = error_line(&e).unwrap_or_default(),
                });
            }
            VaultEvent::OpenNote => {
                let r = b.get_secret(NOTE.into(), reason(t!("Open the note"))).await;
                with(|st| match r {
                    Ok(Some(note)) => {
                        st.opened = Some(note);
                        st.message.clear();
                    }
                    Ok(None) => st.has_note = false,
                    Err(e) => {
                        if e == BiometricError::KeyInvalidated {
                            st.has_note = false;
                        }
                        st.message = error_line(&e).unwrap_or_default();
                    }
                });
            }
            VaultEvent::DeleteNote => {
                let _ = b.delete_secret(NOTE.into()).await;
                with(|st| {
                    st.has_note = false;
                    st.opened = None;
                    st.message = t!("Note deleted");
                });
            }
            VaultEvent::CreateKey => {
                let r = b.create_key(KEY.into(), access).await;
                with(|st| match r {
                    Ok(k) => {
                        st.key = Some(fingerprint(&k));
                        st.message = t!("Key created: its public half would go to the server");
                    }
                    Err(e) => st.message = error_line(&e).unwrap_or_default(),
                });
            }
            VaultEvent::Sign => {
                // A server sends a fresh challenge; signing it proves this device and this user.
                let challenge = format!("vault-{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0));
                let public = b.public_key(KEY.into()).await.ok().flatten();
                let r = b.sign(KEY.into(), challenge.clone().into_bytes(), reason(t!("Sign in"))).await;
                with(|st| match (r, public) {
                    (Ok(sig), Some(public)) => {
                        st.message = if verify(&public, challenge.as_bytes(), &sig) { t!("Signature verified") } else { t!("Signature invalid") };
                    }
                    (Ok(_), None) | (Err(BiometricError::KeyNotFound), _) => st.key = None,
                    (Err(e), _) => {
                        if e == BiometricError::KeyInvalidated {
                            st.key = None;
                        }
                        st.message = error_line(&e).unwrap_or_default();
                    }
                });
            }
            VaultEvent::DeleteKey => {
                let _ = b.delete_key(KEY.into()).await;
                with(|st| {
                    st.key = None;
                    st.message = t!("Key deleted");
                });
            }
        }
        self.view()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use p256::ecdsa::SigningKey;
    use p256::ecdsa::signature::Signer;
    use p256::pkcs8::EncodePublicKey;

    #[test]
    fn verifies_der_signatures_like_a_server() {
        let key = SigningKey::from_slice(&[7u8; 32]).unwrap();
        let public = key.verifying_key().to_public_key_der().unwrap();
        let sig: Signature = key.sign(b"challenge");
        let der = sig.to_der();
        assert!(verify(public.as_bytes(), b"challenge", der.as_bytes()));
        assert!(!verify(public.as_bytes(), b"other", der.as_bytes()));
        assert!(!verify(&[1, 2, 3], b"challenge", der.as_bytes()));
    }

    #[test]
    fn device_lines() {
        let s = BiometricStatus {
            has_hardware: true,
            enrolled: false,
            kinds: vec![BiometryKind::Fingerprint],
            level: SecurityLevel::DeviceCredential,
            device_credential_set: true,
        };
        assert!(device_line(&s).contains("passcode"));
        assert_eq!(fingerprint(&[1, 2, 3]).len(), 19);
    }
}
