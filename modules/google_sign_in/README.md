# google_sign_in

Sign in with Google for RealNative apps: the Google Sign-In SDK (10.1.0) on iOS, Credential Manager
(1.6.0, `googleid` 1.2.1) on Android. UI-scoped: the generated root view installs the adapter. Returns
Google's ID token; the app's server verifies it (signature, `aud` = the server client ID, `nonce`)
and starts its own session.

```rust
use google_sign_in::*;
let g = google_sign_in::google_sign_in().expect("installed by the root view");
let request = GoogleSignInRequest {
    server_client_id: "1234-web.apps.googleusercontent.com".into(),
    ios_client_id: "1234-ios.apps.googleusercontent.com".into(),
    nonce: Some(nonce),
};
match g.sign_in(request).await {
    Ok(c) => send_to_server(c.id_token).await,
    Err(GoogleSignInError::Cancelled) => {}
    Err(e) => show(e.to_string()),
}
```

`sign_out()` forgets the account on the device, so the next sign-in shows the account picker.

Its iOS side is a Swift package of its own, added to an app's generated package only when the app
uses this module.

Setup (Google Cloud console, the app's project):

- An OAuth client of type **Web application**: its ID is `server_client_id`, the token's audience on
  both platforms.
- iOS: an OAuth client of type **iOS** with the app's bundle ID: its ID is `ios_client_id`. Its
  reversed form (`com.googleusercontent.apps.1234-ios`) must be a URL scheme of the app:
  `[links] schemes` in `realnative.toml`. Without it sign-in reports `Unavailable` instead of
  starting.
- Android: an OAuth client of type **Android** with the package name and the SHA-1 of each signing
  key (debug, upload, Play app signing). Android finds it by package and signature; the app passes
  only `server_client_id`. The device needs Google Play services and a Google account.
