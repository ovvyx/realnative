//! UI-scoped platform contract: in-app purchases from the platform's own store (StoreKit 2 / Google
//! Play Billing), with no service in between: subscriptions and one-time products (consumables,
//! non-consumables). The app checks a purchase with its own backend (the store's server API) and
//! decides what it unlocks.

use realnative::rn;

uniffi::setup_scaffolding!();

/// Why a store call failed.
#[derive(uniffi::Enum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum PurchaseErrorCode {
    UserCancelled,
    /// No store here (a simulator without a StoreKit configuration, a device without Google Play),
    /// or the user may not pay (parental controls).
    BillingUnavailable,
    ServiceError,
    NetworkError,
    ItemUnavailable,
    AlreadyOwned,
    NotOwned,
    /// Wrong use: an unknown product, a missing offer token, a call this platform does not have.
    DeveloperError,
    Deferred,
    Unknown,
}

#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum PurchasesError {
    /// No store here or no connection.
    #[error("store unavailable: {detail}")]
    Unavailable { detail: String },
    /// The store refused or failed: the code says why.
    #[error("{code:?}: {detail}")]
    Store { code: PurchaseErrorCode, detail: String },
    /// This platform has no such call (an iOS-only or Google-Play-only one).
    #[error("not on this platform: {detail}")]
    Unsupported { detail: String },
    #[error("platform failure: {detail}")]
    Platform { detail: String },
}

// Unexpected errors thrown by an adapter arrive as this variant.
impl From<uniffi::UnexpectedUniFFICallbackError> for PurchasesError {
    fn from(e: uniffi::UnexpectedUniFFICallbackError) -> Self {
        Self::Platform { detail: e.reason }
    }
}

/// What a product is. Google Play does not tell consumable from non-consumable one-time products:
/// there they are `OneTime`, and the app says which are consumed (`finish(.., consume)`).
#[derive(uniffi::Enum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProductKind {
    /// Auto-renewable subscription.
    Subscription,
    /// iOS: bought again and again (coins, credits).
    Consumable,
    /// iOS: bought once, kept (a feature unlock).
    NonConsumable,
    /// iOS: a subscription that does not renew (a season pass).
    NonRenewingSubscription,
    /// Google Play: a one-time product.
    OneTime,
}

/// Which products `products` asks for.
#[derive(uniffi::Enum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProductQuery {
    InApp,
    Subscriptions,
    All,
}

/// How a pricing phase is paid.
#[derive(uniffi::Enum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaymentMode {
    FreeTrial,
    /// The phase's price each period.
    PayAsYouGo,
    /// The phase's price once for all its periods.
    PayUpFront,
}

#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct PricingPhase {
    pub display_price: String,
    pub price: f64,
    pub currency: String,
    /// ISO 8601 ("P1W", "P1M").
    pub period: String,
    /// How many periods the phase lasts (0: until cancelled).
    pub cycles: u32,
    pub mode: PaymentMode,
}

/// A subscription offer: Google Play's base plans and offers, the App Store's introductory,
/// promotional and win-back offers.
#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct SubscriptionOffer {
    /// Google Play: the offer id (empty for a base plan); App Store: the promotional or win-back offer
    /// id (empty for the introductory offer).
    pub id: String,
    /// Google Play: the base plan id.
    pub base_plan_id: String,
    /// Google Play: what `purchase` takes. Empty on iOS.
    pub offer_token: String,
    /// App Store: "introductory" (only while this user can get it), "promotional", "winBack" (only
    /// the ones this user can get now, best first) or "base"; Google Play: the offer's tags.
    pub tags: Vec<String>,
    /// In order; the last one is the regular price.
    pub phases: Vec<PricingPhase>,
}

/// A product as the store sells it to this user.
#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct StoreProduct {
    pub id: String,
    pub kind: ProductKind,
    pub title: String,
    pub description: String,
    /// The regular price, formatted by the store in the user's currency ("4,99 €").
    pub display_price: String,
    pub price: f64,
    /// ISO 4217 ("EUR").
    pub currency: String,
    /// Subscriptions: the billing period, ISO 8601 ("P1M", "P1Y"); empty for other products.
    pub period: String,
    /// Subscriptions: a free trial this user can still get, in days (0: none or already used).
    pub trial_days: u32,
    /// Google Play: the offer `purchase` takes by default (for a subscription the free trial when this
    /// user can get it, else the auto-renewing base plan). Empty on iOS.
    pub offer_token: String,
    /// Subscriptions: every offer (base plans, trials, introductory, promotional and win-back offers).
    pub offers: Vec<SubscriptionOffer>,
    /// App Store: the subscription group; Google Play: empty.
    pub group_id: String,
    pub family_shareable: bool,
}

/// What to buy and how (both platforms in one).
#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct PurchaseRequest {
    pub product_id: String,
    /// Google Play: the offer to buy (`StoreProduct.offer_token` or one of `offers`); empty: the
    /// product's default.
    pub offer_token: String,
    /// Consumables: units to buy (1 or more).
    pub quantity: u32,
    /// Your user id, kept with the purchase: App Store `appAccountToken` (a UUID), Google Play
    /// `obfuscatedAccountId`. Empty: none.
    pub account_token: String,
    /// Google Play `obfuscatedProfileId`. Empty: none.
    pub profile_token: String,
    /// Google Play: the price is personalized (EU disclosure).
    pub personalized_price: bool,
    /// Google Play: replace this subscription (its purchase token) instead of adding a second one.
    /// Empty: the app's active subscription, if any, is replaced. iOS replaces within a subscription
    /// group by itself.
    pub replace_token: String,
    pub replacement: ReplacementMode,
    /// App Store promotional offer, signed by your server; `None`: no offer.
    pub promotional_offer: Option<PromotionalOffer>,
    /// App Store win-back offer: the `id` of an offer tagged "winBack"; empty: none. Google Play's
    /// offers for former subscribers go through `offer_token`.
    pub win_back_offer_id: String,
}

/// Google Play's subscription replacement mode.
#[derive(uniffi::Enum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReplacementMode {
    /// Google Play's default (`WITH_TIME_PRORATION`).
    Default,
    WithTimeProration,
    ChargeProratedPrice,
    ChargeFullPrice,
    WithoutProration,
    Deferred,
}

/// An App Store promotional offer, signed by your server.
#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct PromotionalOffer {
    pub offer_id: String,
    pub key_id: String,
    /// A UUID.
    pub nonce: String,
    /// Base64.
    pub signature: String,
    pub timestamp: i64,
}

/// A purchase to check with the app's backend, then finish.
#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct StorePurchase {
    pub product_id: String,
    pub kind: ProductKind,
    /// iOS: the transaction id; Google Play: the order id.
    pub transaction_id: String,
    /// iOS: the original transaction id (a subscription's first purchase); Google Play: the order id
    /// of the first purchase (without the `..N` renewal suffix).
    pub original_transaction_id: String,
    /// Google Play: the purchase token; iOS: the signed transaction (JWS).
    pub token: String,
    /// Units bought (consumables can be bought several at once).
    pub quantity: u32,
    /// Milliseconds since 1970.
    pub purchase_time: i64,
    /// Subscriptions: when the current period ends (milliseconds since 1970; 0: unknown, Google
    /// Play does not say).
    pub expiration_time: i64,
    /// Subscriptions: renews at the end of the period (Google Play `isAutoRenewing`; iOS: from the
    /// renewal info).
    pub auto_renewing: bool,
    /// Google Play: acknowledged already; iOS: finished already.
    pub acknowledged: bool,
    /// The purchase waits for approval or payment: not to be granted yet.
    pub pending: bool,
    /// The account token given to `purchase` (App Store `appAccountToken`, Google Play
    /// `obfuscatedAccountId`).
    pub account_token: String,
    /// App Store: "Production", "Sandbox" or "Xcode"; Google Play: empty.
    pub environment: String,
}

#[derive(uniffi::Enum, Clone, Debug, PartialEq)]
pub enum PurchaseResult {
    Purchased { purchase: StorePurchase },
    Cancelled,
    /// Waits for approval (Ask to Buy, a pending payment): it arrives later through `next_event`.
    Pending,
}

/// What `next_event` delivers.
#[derive(uniffi::Enum, Clone, Debug, PartialEq)]
pub enum PurchaseEvent {
    /// A purchase that arrived outside `purchase` (a renewal, an approved
    /// Ask to Buy or pending payment, a purchase made on another device or in the store).
    Updated { purchase: StorePurchase },
    /// A purchase that failed outside `purchase`.
    Failed { code: PurchaseErrorCode, detail: String },
    /// iOS: the user started buying a product promoted in the App Store;
    /// buy it with `purchase_promoted` (or show your own screen first).
    Promoted { product_id: String },
}

/// iOS: one status of a subscription group.
#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct SubscriptionStatus {
    pub product_id: String,
    /// "subscribed", "expired", "inBillingRetryPeriod", "inGracePeriod", "revoked".
    pub state: String,
    pub will_auto_renew: bool,
    /// The product it renews into (an upgrade or downgrade waiting for the period's end).
    pub renewal_product_id: String,
    pub expiration_time: i64,
}

/// UI-scoped: buying shows the store's sheet over the app.
#[rn::platform(scope = "ui")]
pub trait Purchases: Send + Sync {
    /// Connects to the store: false where there is none or the
    /// user may not pay. Other calls connect by themselves.
    async fn connect(&self) -> Result<bool, PurchasesError>;
    /// Ends the store connection; a later call connects again.
    async fn disconnect(&self) -> Result<(), PurchasesError>;
    /// The products with these ids, in that order (unknown ids are left out).
    async fn products(&self, ids: Vec<String>, query: ProductQuery) -> Result<Vec<StoreProduct>, PurchasesError>;
    /// Shows the store's purchase sheet for a product returned by `products`.
    async fn purchase(&self, request: PurchaseRequest) -> Result<PurchaseResult, PurchasesError>;
    /// After the backend has accepted it. iOS: finishes the transaction. Google Play: consumes it when
    /// `consume` (a consumable: it can be bought again), else acknowledges it (unacknowledged purchases
    /// are refunded after three days).
    async fn finish(&self, purchase: StorePurchase, consume: bool) -> Result<(), PurchasesError>;
    /// What the store account owns: subscriptions, non-consumables and
    /// one-time products, and purchases not finished yet (consumables included). `only_active`:
    /// without expired subscriptions (Google Play lists only active ones anyway).
    async fn owned(&self, only_active: bool) -> Result<Vec<StorePurchase>, PurchasesError>;
    /// Restore purchases: iOS syncs with the App Store first (may ask to sign
    /// in); then `owned(true)`.
    async fn restore(&self) -> Result<Vec<StorePurchase>, PurchasesError>;
    /// Active subscriptions among `ids` (all the app's when empty).
    async fn active_subscriptions(&self, ids: Vec<String>) -> Result<Vec<StorePurchase>, PurchasesError>;
    async fn has_active_subscriptions(&self, ids: Vec<String>) -> Result<bool, PurchasesError>;
    /// The store's page for managing subscriptions: iOS's sheet, Google Play's subscription page (of
    /// `product_id`, or all when empty).
    async fn manage_subscriptions(&self, product_id: String) -> Result<(), PurchasesError>;
    /// Redeem an offer code: iOS's code sheet, Google Play's redeem page.
    async fn redeem_code(&self) -> Result<(), PurchasesError>;
    /// iOS: the refund request sheet for the latest purchase of `product_id`; returns whether the
    /// request was sent. Google Play has none (`Unsupported`): refunds go through Google Play.
    async fn refund(&self, product_id: String) -> Result<bool, PurchasesError>;
    /// iOS: whether this user can still get the introductory offer of a subscription group. Google
    /// Play shows a trial offer only to eligible users (`StoreProduct.trial_days`).
    async fn intro_offer_eligible(&self, group_id: String) -> Result<bool, PurchasesError>;
    /// iOS: the statuses of the subscription group of `product_id`.
    async fn subscription_status(&self, product_id: String) -> Result<Vec<SubscriptionStatus>, PurchasesError>;
    /// The transaction that entitles the user to `product_id` now, if any.
    async fn current_entitlement(&self, product_id: String) -> Result<Option<StorePurchase>, PurchasesError>;
    /// The latest transaction of `product_id`, if any.
    async fn latest_transaction(&self, product_id: String) -> Result<Option<StorePurchase>, PurchasesError>;
    /// Purchases not finished yet (Google Play: not acknowledged yet).
    async fn pending(&self) -> Result<Vec<StorePurchase>, PurchasesError>;
    /// iOS: finishes every unfinished transaction (for tests). Google Play:
    /// `Unsupported`.
    async fn clear_pending(&self) -> Result<(), PurchasesError>;
    /// iOS: the app receipt, base64; empty when there is none.
    async fn receipt(&self) -> Result<String, PurchasesError>;
    /// iOS: the signed app transaction, JWS.
    async fn app_transaction(&self) -> Result<String, PurchasesError>;
    /// Syncs the purchases with the store.
    async fn sync(&self) -> Result<(), PurchasesError>;
    /// The store's country, ISO 3166-1 alpha-2 or alpha-3 as the store reports it.
    async fn storefront(&self) -> Result<String, PurchasesError>;
    /// iOS: the product the user started buying from the App Store's promotion, if any.
    async fn promoted_product(&self) -> Result<Option<String>, PurchasesError>;
    /// iOS: buys the promoted product (after `PurchaseEvent::Promoted`).
    async fn purchase_promoted(&self) -> Result<PurchaseResult, PurchasesError>;
    /// Waits for the next event. The stores expect an app to listen
    /// from launch: call it in a loop, check `Updated` purchases with the backend, then `finish`.
    async fn next_event(&self) -> Result<PurchaseEvent, PurchasesError>;
}
