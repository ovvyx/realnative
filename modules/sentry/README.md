# sentry

Crash and error reports to Sentry for RealNative apps, with Sentry's own SDKs: sentry-cocoa on iOS,
sentry-android (with the NDK part) on Android. Crashes are reported by the SDKs, also crashes in
Rust code; Rust panics are reported with their message and backtrace (each frame as library + offset, to resolve with the release's unstripped library); app logic reports the errors
it handled.

```rust
if let Err(e) = sync().await {
    sentry::capture_error(&e);
}
sentry::add_breadcrumb("sync", "started");
sentry::set_user(Some(id));
```

App-scoped: the host creates the adapter at launch, which starts the SDK.

```swift
errorReports: SentryErrorReports(dsn: "https://…", environment: "production") { options in
    options.tracesSampleRate = 1.0
}
```

```kotlin
errorReports = SentryErrorReports(this, dsn = "https://…", environment = "production") { options ->
    options.tracesSampleRate = 1.0
}
```

The iOS side is a Swift package of its own, so apps without the module never resolve the Sentry SDK.
