# http

HTTP through the native stacks: **URLSession** (with `URLCache`) on iOS, **OkHttp** (with a 50 MB disk
cache) on Android. System proxies, VPN, HTTP/3 and the platform HTTP cache work as in any native app.
Adapters only send requests; JSON, the auth token and errors are handled in Rust (`http::Api`).

## Setup (once)

1. Add the contract crate to `app-logic/Cargo.toml`:
   `http = { path = "<framework>/modules/http" }`
2. Pass the adapters when installing the platform:
   - iOS (`native/ios/App/App.swift`): `RealNative.install(Platform(httpClient: URLSessionHttpClient()))`
   - Android (`App.onCreate`): `RealNative.install(Platform(httpClient = OkHttpHttpClient(this)))`
3. Use it from app logic (an `async fn handle`):
   ```rust
   static API: LazyLock<http::Api> = LazyLock::new(|| http::Api::new("https://api.example.com/v1"));
   API.set_token(Some(token));
   let sets: Vec<SetDto> = API.get("sets").await?;          // 2xx + JSON, else HttpError
   let created: SetDto = API.post("sets", &new_set).await?;
   ```
   `http::http_client()` gives the raw contract (`send(HttpRequest)`) for anything else.

## Tests
- Rust: `cargo test -p http` (fake client).
- iOS: the adapter tests (`Tests/`) run against an app's logic library; not wired to the RealNative
  package yet (see ADR-0016).
- Android: `./gradlew :realnative-http:connectedDebugAndroidTest` in an app's `native/android`, after
  `realnative build android` (MockWebServer on the device).
