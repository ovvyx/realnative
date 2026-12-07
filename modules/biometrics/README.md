# biometrics

Biometric authentication for RealNative apps: Face ID / Touch ID / Optic ID through LocalAuthentication
on iOS, fingerprint / face / iris through androidx.biometric 1.4.0 (`BiometricPrompt`) on Android,
with the device passcode as an optional fallback. Also secrets and signing keys that open only after
the user authenticates: Keychain items and Secure Enclave keys on iOS, Android Keystore keys on
Android.

This is a **UI-scoped** contract (`#[rn::platform(scope = "ui")]`): the generated root view installs
the adapter (`makeBiometrics()` / `rememberBiometrics()`). Nothing to pass to `Platform`.

```rust
use biometrics::{Access, Prompt};

let b = biometrics::biometrics().expect("installed by the root view");
let status = b.status().await?;                     // hardware, enrolled, kinds, level
b.authenticate(Prompt::new("Open your vault")).await?;  // Ok(AuthMethod) once recognized
biometrics::unlock(b.as_ref(), Prompt::new("Open your vault")).await?; // passes on devices without a lock

b.set_secret("token".into(), token, Access::default()).await?;          // no prompt
let token = b.get_secret("token".into(), Prompt::new("Sign in")).await?; // prompt, then Some(value)

let public_key = b.create_key("device".into(), Access::default()).await?; // DER SubjectPublicKeyInfo
let signature = b.sign("device".into(), challenge, Prompt::new("Sign in")).await?; // ECDSA P-256, DER
```

## Setup

- iOS: `NSFaceIDUsageDescription` comes from `module.toml` (a default text); set your own in the
  app's Info.plist. Without it Face ID refuses.
- Android: nothing (`USE_BIOMETRIC` comes with androidx.biometric; no runtime permission).

## Behaviour worth knowing

- iOS asks once whether the app may use Face ID. On iOS 18 the question already comes with the first
  `status()`; when the user says no, `status()` reports biometrics as not enrolled.
- Android 7–10 cannot require the passcode for each use of a key: with
  `Access::allow_device_credential` the key opens for 5 seconds after a prompt instead. Android 11+
  binds each use.
- The simulator has no Secure Enclave: keys are Keychain keys there (same access control).
- `Access::default()`: strong biometrics only, destroyed by a new enrollment (`KeyInvalidated`).

## Tests

UI tests of the Vault example (`examples/vault`): `VaultUITests` (iOS; the simulator's enrollment
and matches are driven from the test) and `VaultUiTest` (Android; prompts answered with the PIN 1111).
