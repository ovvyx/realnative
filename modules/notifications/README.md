# notifications

Local notifications: show now or later, replace or cancel by id, list the scheduled ones. Tapping a
notification opens its deep link (`.link(..)` in `#[rn::app]`), also when the app was closed.
iOS: `UNUserNotificationCenter` (shown as a banner while the app is open too). Android:
`NotificationManager`; delays through WorkManager, so they fire after the app was closed.

UI-scoped contract (asking for permission needs the visible UI); nothing to pass to `Platform`.

## Setup (once)

1. `app-logic/Cargo.toml`: `notifications = { path = "<framework>/modules/notifications" }`
2. In an `async fn handle`:
   ```rust
   let n = notifications::notifications().expect("installed by the root view");
   if n.request_permission().await? {
       n.schedule(notifications::Notification {
           id: "review".into(),
           title: t!("Time to review"),
           body: t!("3 tasks are waiting"),
           delay_seconds: 3600.0,
           link: Some("tasks://projects/home".into()),
       }).await?;
   }
   ```

Not yet: remote push (APNs / FCM), repeating schedules, actions and images in notifications.
