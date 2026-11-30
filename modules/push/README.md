# push

Remote push notifications for RealNative apps: Apple Push Notification service directly on iOS (no
SDK, an APNs device token), Firebase Cloud Messaging on Android. UI-scoped: the generated root view
installs the adapter. For FCM on both platforms use [`firebase_push`](../firebase_push), which has
the same contract.

```rust
let Some(p) = push::push() else { return };
if let Ok(Some(m)) = p.opened_message().await { /* the tap that started the app */ }
if matches!(p.request_permission().await, Ok(PushPermission::Granted | PushPermission::Provisional)) {
    let token = p.token().await?; // send token.token (kind Apns on iOS, Fcm on Android) to your server
}
loop {
    match p.next_event().await {
        Ok(PushEvent::Opened { message }) => realnative_logic::open_link(link_for(&message)),
        Ok(PushEvent::TokenChanged { token }) => { /* send it again */ }
        Ok(PushEvent::Received { .. }) => {}
        Err(_) => break, // the UI went away
    }
}
```

Host setup:

- iOS: `@UIApplicationDelegateAdaptor(RNPushAppDelegate.self) private var push` in the `App`, and the
  Push Notifications capability. `UIBackgroundModes: remote-notification` is added for you. The capability is the `aps-environment` entitlement in the target's
  `.entitlements` file; without it iOS gives no push token and no push arrives, so `realnative check`
  reports it missing.
- Android: `google-services.json` in `native/android/app` and the `com.google.gms.google-services`
  Gradle plugin. `POST_NOTIFICATIONS` is added for you.

A data-only push with `title` / `body`, or `title_loc_key` / `body_loc_key` (also `titleLocKey` /
`bodyLocKey`) naming one of the app's strings, is shown by the module in the language chosen in the
app. On iOS such a push needs `content-available: 1`. Pictures: `fcm_options.image`, `image` or
`imageUrl`.
