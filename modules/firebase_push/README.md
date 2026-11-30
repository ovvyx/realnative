# firebase_push

Remote push notifications through Firebase Cloud Messaging on both platforms, for RealNative apps
whose server sends through FCM: the Firebase SDK on iOS maps the APNs token to an FCM token. The same
contract as [`push`](../push) (which talks to APNs directly on iOS), plus FCM topics on iOS.

Its iOS side is a Swift package of its own (firebase-ios-sdk 13.2.0), added to an app's generated
package only when the app uses this module.

Host setup:

- iOS: `@UIApplicationDelegateAdaptor(RNFirebasePushAppDelegate.self) private var push` in the
  `App` (it configures Firebase at launch), `GoogleService-Info.plist` in `native/ios/App`, and the
  Push Notifications capability. The capability is the `aps-environment` entitlement in the target's
  `.entitlements` file; without it iOS gives no push token and no push arrives, so `realnative check`
  reports it missing.
- Android: `google-services.json` in `native/android/app` and the `com.google.gms.google-services`
  Gradle plugin.

Usage, background modes, permissions and how data pushes are shown are as in [`push`](../push).
