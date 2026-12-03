# apple_sign_in

Sign in with Apple for RealNative apps, on both platforms: AuthenticationServices on iOS; on Android
Apple's web sign-in in an Auth Tab (`androidx.browser` 1.10.0), a Custom Tab that closes when it
reaches the return URL and hands it to the app, so no verified App Link is needed. UI-scoped: the
generated root view installs the adapter. Returns Apple's ID token; the app's server verifies it
(signature, `aud`, `nonce`) and starts its own session.

```rust
use apple_sign_in::*;
let a = apple_sign_in::apple_sign_in().expect("installed by the root view");
let request = AppleSignInRequest {
    nonce: Some(nonce),
    request_name_and_email: true,
    // Android only: Apple's web sign-in.
    web: Some(AppleWebSignIn {
        services_id: "com.example.app.web".into(),
        redirect_uri: "https://example.com/auth/apple".into(),
        return_url: Some("https://example.com/auth/apple/done".into()),
    }),
};
match a.sign_in(request).await {
    Ok(c) => send_to_server(c.id_token, c.authorization_code).await,
    Err(AppleSignInError::Cancelled) => {}
    Err(e) => show(e.to_string()),
}
```

Apple sends the name and e-mail only on the first sign-in of an account: keep them then.

Setup:

- iOS: the Sign in with Apple capability on the App ID and the app target, i.e. the
  `com.apple.developer.applesignin` entitlement (`Default`) in the target's `.entitlements` file.
  `realnative check` reports it missing. The token's audience is the bundle ID.
- Android: a **Services ID** in Apple Developer (Identifiers), with Sign in with Apple enabled, the
  site's domain and `redirect_uri` as a Return URL. The token's audience is the Services ID, so the
  server accepts both it and the bundle ID. Two ways to get the result back:
  - `return_url: None`: Apple redirects to `redirect_uri` with the result after `#`. No server code,
    but no name or e-mail (`request_name_and_email` must be false; read `sub` from the token).
  - `return_url: Some(..)`: Apple posts the result (with `user`: name and e-mail) to `redirect_uri`
    on the server; the server redirects to `return_url` with `id_token`, `code`, `state` and `user` as
    query parameters. The tab closes there and the app reads them.
- Android needs a browser with Auth Tab support (current Chrome); elsewhere `sign_in` reports
  `Unavailable`, so the app can hide the button.
