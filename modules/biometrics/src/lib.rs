//! Biometric authentication: Face ID / Touch ID / Optic ID on iOS (LocalAuthentication), fingerprint,
//! face and iris on Android (androidx.biometric `BiometricPrompt`), with the device passcode as an
//! optional fallback. Also secrets and signing keys that only open after the user authenticates:
//! Keychain items and Secure Enclave keys on iOS, Android Keystore keys on Android.
use realnative::rn;

uniffi::setup_scaffolding!();

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error, uniffi::Error)]
pub enum BiometricError {
    /// The user closed the prompt (or tapped its cancel button).
    #[error("cancelled by the user")]
    UserCancel,
    /// The app cancelled the prompt (`cancel`).
    #[error("cancelled by the app")]
    AppCancel,
    /// The system closed the prompt (another app came to the front, the screen locked).
    #[error("cancelled by the system")]
    SystemCancel,
    /// The user chose the prompt's fallback button (`Prompt::fallback_label`).
    #[error("the user chose the fallback")]
    UserFallback,
    /// No biometric hardware, or it is unavailable right now.
    #[error("biometrics not available")]
    NotAvailable,
    /// The hardware is there but nothing is enrolled.
    #[error("no biometrics enrolled")]
    NotEnrolled,
    /// The device has no passcode / screen lock (needed for biometrics and for the fallback).
    #[error("no device passcode set")]
    PasscodeNotSet,
    /// Too many failed attempts: biometrics are locked until the passcode is entered (`permanent`)
    /// or for a while.
    #[error("biometrics locked out")]
    Lockout { permanent: bool },
    /// The prompt timed out.
    #[error("timed out")]
    Timeout,
    /// The user was not recognized.
    #[error("authentication failed")]
    AuthenticationFailed,
    /// The sensor could not read (Android: dirty sensor, moved too fast).
    #[error("unable to process")]
    UnableToProcess,
    /// Not enough storage on the device to finish (Android).
    #[error("not enough storage")]
    NoSpace,
    /// The secret or key is gone because the enrolled biometrics changed (a new finger or face) and it
    /// was created with `invalidate_on_new_biometrics`. Its data is deleted: create it again.
    #[error("invalidated by a biometric enrollment change")]
    KeyInvalidated,
    /// No signing key under this alias.
    #[error("no such key")]
    KeyNotFound,
    #[error("platform failure: {detail}")]
    Platform { detail: String },
}

// Unexpected errors thrown by an adapter arrive as this variant.
impl From<uniffi::UnexpectedUniFFICallbackError> for BiometricError {
    fn from(e: uniffi::UnexpectedUniFFICallbackError) -> Self {
        Self::Platform { detail: e.reason }
    }
}

#[derive(uniffi::Enum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum BiometryKind {
    /// Touch ID, a fingerprint sensor.
    Fingerprint,
    /// Face ID, face unlock.
    Face,
    /// Optic ID, iris scanners.
    Iris,
}

/// The strongest way the user can authenticate on this device, as enrolled now.
#[derive(uniffi::Enum, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SecurityLevel {
    /// Neither biometrics nor a passcode.
    None,
    /// A passcode / PIN / pattern, no biometrics enrolled.
    DeviceCredential,
    /// Android Class 2 biometrics (some face unlocks): enough to authenticate, not to open keys.
    BiometricWeak,
    /// Face ID, Touch ID, Optic ID; Android Class 3 biometrics.
    BiometricStrong,
}

/// What the device offers.
#[derive(uniffi::Record, Clone, Debug, PartialEq, Eq)]
pub struct BiometricStatus {
    /// Biometric hardware exists (enrolled or not).
    pub has_hardware: bool,
    /// Biometrics are enrolled and usable now (not locked out).
    pub enrolled: bool,
    /// The kinds of biometrics the device has. iOS reports one; Android lists the sensors it declares.
    pub kinds: Vec<BiometryKind>,
    pub level: SecurityLevel,
    /// A passcode / screen lock is set.
    pub device_credential_set: bool,
}

/// Which biometrics are accepted (Android; iOS biometrics are all strong).
#[derive(uniffi::Enum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Strength {
    /// Class 2 and Class 3.
    Weak,
    /// Class 3 only.
    Strong,
}

/// The system prompt's texts and behaviour.
#[derive(uniffi::Record, Clone, Debug, PartialEq, Eq)]
pub struct Prompt {
    /// Why the app asks. iOS: the reason under Touch ID and on the passcode screen (Face ID shows the
    /// app's `NSFaceIDUsageDescription` the first time); Android: the prompt's title.
    pub title: String,
    /// Android: below the title.
    pub subtitle: Option<String>,
    /// Android: the prompt's body text.
    pub description: Option<String>,
    /// The cancel button's text (iOS: `localizedCancelTitle`; Android: the negative button when the
    /// passcode is not allowed).
    pub cancel_label: Option<String>,
    /// A button that ends the prompt with `BiometricError::UserFallback` (for the app's own login).
    /// iOS: shown after a failed attempt; `None` shows the system's "Enter Passcode" when the passcode
    /// is allowed. Android: an extra option (Android 16 QPR2+; earlier only when the passcode is not
    /// allowed and no cancel label is set).
    pub fallback_label: Option<String>,
    /// The device passcode / PIN / pattern also unlocks.
    pub allow_device_credential: bool,
    /// Android: face unlock waits for a tap on "Confirm" (a hint; the system may ignore it).
    pub require_confirmation: bool,
    /// Android: which biometrics are accepted. Strong is used anyway for secrets and keys.
    pub strength: Strength,
}

impl Prompt {
    /// A prompt with `title`; the passcode allowed as a fallback, confirmation required, weak
    /// biometrics accepted.
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            subtitle: None,
            description: None,
            cancel_label: None,
            fallback_label: None,
            allow_device_credential: true,
            require_confirmation: true,
            strength: Strength::Weak,
        }
    }
    pub fn subtitle(mut self, s: impl Into<String>) -> Self {
        self.subtitle = Some(s.into());
        self
    }
    pub fn description(mut self, s: impl Into<String>) -> Self {
        self.description = Some(s.into());
        self
    }
    pub fn cancel_label(mut self, s: impl Into<String>) -> Self {
        self.cancel_label = Some(s.into());
        self
    }
    pub fn fallback_label(mut self, s: impl Into<String>) -> Self {
        self.fallback_label = Some(s.into());
        self
    }
    /// Biometrics only: no passcode fallback.
    pub fn biometrics_only(mut self) -> Self {
        self.allow_device_credential = false;
        self
    }
    pub fn require_confirmation(mut self, on: bool) -> Self {
        self.require_confirmation = on;
        self
    }
    pub fn strength(mut self, s: Strength) -> Self {
        self.strength = s;
        self
    }
}

/// How the user authenticated.
#[derive(uniffi::Enum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum AuthMethod {
    Biometric,
    DeviceCredential,
    /// The platform does not say (iOS when the passcode was allowed).
    Unknown,
}

/// Who may open a secret or use a key.
#[derive(uniffi::Record, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Access {
    /// The device passcode also opens it (Android 11+ for each use; Android 7–10 opens it for a few
    /// seconds after the prompt).
    pub allow_device_credential: bool,
    /// Enrolling a new finger or face (or removing all) destroys it (`BiometricError::KeyInvalidated`).
    pub invalidate_on_new_biometrics: bool,
}

impl Default for Access {
    /// Strong biometrics only, invalidated by a new enrollment.
    fn default() -> Self {
        Self { allow_device_credential: false, invalidate_on_new_biometrics: true }
    }
}

/// UI-scoped: the prompts need the visible UI.
#[rn::platform(scope = "ui")]
pub trait Biometrics: Send + Sync {
    /// Hardware, enrollment and the security level, without a prompt.
    async fn status(&self) -> Result<BiometricStatus, BiometricError>;
    /// Shows the system prompt; `Ok` once the user is recognized.
    async fn authenticate(&self, prompt: Prompt) -> Result<AuthMethod, BiometricError>;
    /// Closes an open prompt: its `authenticate` (or `get_secret` / `sign`) ends with `AppCancel`.
    async fn cancel(&self) -> Result<(), BiometricError>;

    /// Stores `value` under `key`, readable only after authentication. Replaces an existing one. No
    /// prompt.
    async fn set_secret(&self, key: String, value: String, access: Access) -> Result<(), BiometricError>;
    /// Shows the prompt and returns the secret, `None` if there is none (no prompt then).
    async fn get_secret(&self, key: String, prompt: Prompt) -> Result<Option<String>, BiometricError>;
    /// A secret is stored under `key` (no prompt; true also when it is invalidated but not read yet).
    async fn has_secret(&self, key: String) -> Result<bool, BiometricError>;
    /// No prompt. Nothing happens when there is none.
    async fn delete_secret(&self, key: String) -> Result<(), BiometricError>;

    /// Creates an ECDSA P-256 key pair (Secure Enclave / Android Keystore, hardware-backed where the
    /// device has it) whose private key signs only after authentication. Replaces one under the same
    /// alias. Returns the public key: DER SubjectPublicKeyInfo, for a server to verify signatures.
    async fn create_key(&self, alias: String, access: Access) -> Result<Vec<u8>, BiometricError>;
    /// The public key of an existing key pair (DER SubjectPublicKeyInfo), `None` if there is none.
    async fn public_key(&self, alias: String) -> Result<Option<Vec<u8>>, BiometricError>;
    async fn delete_key(&self, alias: String) -> Result<(), BiometricError>;
    /// Shows the prompt and signs `payload` (ECDSA with SHA-256, DER-encoded signature).
    async fn sign(&self, alias: String, payload: Vec<u8>, prompt: Prompt) -> Result<Vec<u8>, BiometricError>;
}

/// Authenticates when the device can, else passes: for an app lock that should not shut out users
/// without biometrics or a passcode. Errors other than "nothing to authenticate with" are returned.
pub async fn unlock(b: &dyn Biometrics, prompt: Prompt) -> Result<(), BiometricError> {
    let s = b.status().await?;
    let usable = if prompt.allow_device_credential {
        s.enrolled || s.device_credential_set
    } else {
        s.enrolled
    };
    if !usable {
        return Ok(());
    }
    b.authenticate(prompt).await.map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    struct Fake {
        status: BiometricStatus,
        asked: Mutex<u32>,
    }

    #[async_trait::async_trait]
    impl Biometrics for Fake {
        async fn status(&self) -> Result<BiometricStatus, BiometricError> {
            Ok(self.status.clone())
        }
        async fn authenticate(&self, _: Prompt) -> Result<AuthMethod, BiometricError> {
            *self.asked.lock().unwrap() += 1;
            Err(BiometricError::UserCancel)
        }
        async fn cancel(&self) -> Result<(), BiometricError> { Ok(()) }
        async fn set_secret(&self, _: String, _: String, _: Access) -> Result<(), BiometricError> { Ok(()) }
        async fn get_secret(&self, _: String, _: Prompt) -> Result<Option<String>, BiometricError> { Ok(None) }
        async fn has_secret(&self, _: String) -> Result<bool, BiometricError> { Ok(false) }
        async fn delete_secret(&self, _: String) -> Result<(), BiometricError> { Ok(()) }
        async fn create_key(&self, _: String, _: Access) -> Result<Vec<u8>, BiometricError> { Ok(vec![]) }
        async fn public_key(&self, _: String) -> Result<Option<Vec<u8>>, BiometricError> { Ok(None) }
        async fn delete_key(&self, _: String) -> Result<(), BiometricError> { Ok(()) }
        async fn sign(&self, _: String, _: Vec<u8>, _: Prompt) -> Result<Vec<u8>, BiometricError> { Ok(vec![]) }
    }

    fn status(enrolled: bool, passcode: bool) -> BiometricStatus {
        BiometricStatus {
            has_hardware: true,
            enrolled,
            kinds: vec![BiometryKind::Face],
            level: if enrolled { SecurityLevel::BiometricStrong } else if passcode { SecurityLevel::DeviceCredential } else { SecurityLevel::None },
            device_credential_set: passcode,
        }
    }

    #[test]
    fn unlock_asks_only_when_the_device_can_authenticate() {
        let run = |s: BiometricStatus, p: Prompt| {
            let f = Fake { status: s, asked: Mutex::new(0) };
            let r = pollster::block_on(unlock(&f, p));
            (r, *f.asked.lock().unwrap())
        };
        assert_eq!(run(status(false, false), Prompt::new("x")), (Ok(()), 0));
        assert_eq!(run(status(false, true), Prompt::new("x")), (Err(BiometricError::UserCancel), 1));
        assert_eq!(run(status(false, true), Prompt::new("x").biometrics_only()), (Ok(()), 0));
        assert_eq!(run(status(true, true), Prompt::new("x").biometrics_only()), (Err(BiometricError::UserCancel), 1));
    }

    #[test]
    fn prompt_defaults() {
        let p = Prompt::new("Unlock").cancel_label("Not now").strength(Strength::Strong);
        assert!(p.allow_device_credential && p.require_confirmation);
        assert_eq!(p.cancel_label.as_deref(), Some("Not now"));
        assert_eq!(Access::default(), Access { allow_device_credential: false, invalidate_on_new_biometrics: true });
    }
}
