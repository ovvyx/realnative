# purchases

In-app purchases from the platform's own store, for RealNative apps: StoreKit 2 on iOS, Google Play
Billing on Android, nothing in between. Subscriptions and one-time products (consumables,
non-consumables, non-renewing subscriptions). UI-scoped: buying shows the store's sheet over the app;
the generated root view installs the adapter.

- `products(ids, query)`: price formatted by the store, period, offers (base plans, trials,
  introductory, promotional and win-back offers), the free trial this user can still get.
- `purchase(request)`: quantity, account token, Google Play offer and replacement of the active
  subscription, App Store promotional and win-back offers. `Purchased`, `Pending` or `Cancelled`.
- `finish(purchase, consume)`: after your backend accepted it (iOS finishes the transaction; Google
  Play consumes or acknowledges).
- `owned`, `restore`, `active_subscriptions`, `current_entitlement`, `latest_transaction`, `pending`.
- `manage_subscriptions`, `redeem_code` (both platforms), `refund`, `subscription_status`,
  `intro_offer_eligible`, `receipt`, `app_transaction`, `promoted_product`, `purchase_promoted` (iOS),
  `sync`, `storefront`.
- `next_event()`: purchases that arrive outside `purchase` (renewals, approved pending purchases,
  purchases made elsewhere), failures, App Store promotions. Call it in a loop from launch.

A call a platform does not have returns `PurchasesError::Unsupported`.

Add it to `app-logic/Cargo.toml` (`purchases = { path = "<framework>/modules/purchases" }`).
Testing: a StoreKit configuration file in the scheme's Run action (iOS simulator); a device or image
with Google Play (Android).
