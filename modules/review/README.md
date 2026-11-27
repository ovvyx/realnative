# review

The system's in-app rating prompt, for RealNative apps: StoreKit's `AppStore.requestReview(in:)` on
iOS, Google Play In-App Review on Android. UI-scoped: the generated root view installs the adapter.

```rust
if let Some(r) = review::review() {
    if r.is_available().await.unwrap_or(false) {
        let _ = r.request_review().await;
    }
}
```

The system decides whether the prompt shows (a few times a year at most) and never says whether the
user rated: ask after a good moment, rarely. On Android it shows only for apps installed from Google
Play (internal testing tracks included).
