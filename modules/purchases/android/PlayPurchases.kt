// Adapter: Purchases contract → Google Play Billing (`BillingClient`). No logic: what Play sells,
// buys and owns; the app's backend checks purchases.
package dev.realnative.nm.purchases

import android.app.Activity
import android.content.Context
import android.content.ContextWrapper
import android.content.Intent
import android.net.Uri
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.platform.LocalContext
import com.android.billingclient.api.AcknowledgePurchaseParams
import com.android.billingclient.api.BillingClient
import com.android.billingclient.api.BillingClientStateListener
import com.android.billingclient.api.BillingFlowParams
import com.android.billingclient.api.BillingResult
import com.android.billingclient.api.ConsumeParams
import com.android.billingclient.api.GetBillingConfigParams
import com.android.billingclient.api.PendingPurchasesParams
import com.android.billingclient.api.ProductDetails
import com.android.billingclient.api.Purchase
import com.android.billingclient.api.PurchasesUpdatedListener
import com.android.billingclient.api.QueryProductDetailsParams
import com.android.billingclient.api.QueryPurchasesParams
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull
import uniffi.purchases.PaymentMode
import uniffi.purchases.PricingPhase
import uniffi.purchases.ProductKind
import uniffi.purchases.ProductQuery
import uniffi.purchases.PurchaseErrorCode
import uniffi.purchases.PurchaseEvent
import uniffi.purchases.PurchaseRequest
import uniffi.purchases.PurchaseResult
import uniffi.purchases.Purchases
import uniffi.purchases.PurchasesException
import uniffi.purchases.ReplacementMode
import uniffi.purchases.StoreProduct
import uniffi.purchases.StorePurchase
import uniffi.purchases.SubscriptionOffer
import uniffi.purchases.SubscriptionStatus
import kotlin.coroutines.resume

/** Factory used by the generated root composable (UI-scoped contract, ADR-0004). */
@Composable
fun rememberPurchases(): Purchases {
    val context = LocalContext.current
    val purchases = remember { PlayPurchases(context.applicationContext) }
    DisposableEffect(context) {
        purchases.activity = context.activity()
        onDispose {
            purchases.activity = null
            purchases.close()
        }
    }
    return purchases
}

private fun Context.activity(): Activity? {
    var c: Context? = this
    while (c is ContextWrapper) {
        if (c is Activity) return c
        c = c.baseContext
    }
    return null
}

private const val CONNECT_TIMEOUT_MS = 10_000L

class PlayPurchases internal constructor(private val context: Context) : Purchases, PurchasesUpdatedListener {
    // Main thread only.
    internal var activity: Activity? = null
    // Replaced when Google Play never answers a connection attempt (see `connected`).
    @Volatile
    private var client = newClient()
    private val connecting = Mutex()
    private val details = mutableMapOf<String, ProductDetails>()
    private var pending: CompletableDeferred<PurchaseResult>? = null
    private val events = Channel<PurchaseEvent>(Channel.UNLIMITED)

    internal fun close() {
        pending?.complete(PurchaseResult.Cancelled)
        client.endConnection()
    }

    // ---- Connection

    private fun newClient() = BillingClient.newBuilder(context)
        .setListener(this)
        .enablePendingPurchases(PendingPurchasesParams.newBuilder().enableOneTimeProducts().enablePrepaidPlans().build())
        // Calls made after Google Play drops the service reconnect first instead of failing.
        .enableAutoServiceReconnection()
        .build()

    private suspend fun connected() = connecting.withLock {
        if (client.isReady) return@withLock
        val attempt = client
        // A Play Store that is stuck (frozen, updating) may never answer the bind: without a limit
        // every later call would wait behind this one forever.
        val result = withTimeoutOrNull(CONNECT_TIMEOUT_MS) {
            suspendCancellableCoroutine { cont ->
                attempt.startConnection(object : BillingClientStateListener {
                    override fun onBillingSetupFinished(result: BillingResult) {
                        if (cont.isActive) cont.resume(result)
                    }

                    override fun onBillingServiceDisconnected() {
                        if (cont.isActive) {
                            cont.resume(
                                BillingResult.newBuilder()
                                    .setResponseCode(BillingClient.BillingResponseCode.SERVICE_DISCONNECTED)
                                    .setDebugMessage("the billing service disconnected while connecting")
                                    .build(),
                            )
                        }
                    }
                })
            }
        }
        if (result == null) {
            // The next call binds afresh rather than waiting on the stuck attempt.
            attempt.endConnection()
            client = newClient()
            throw PurchasesException.Unavailable("Google Play billing: no answer in ${CONNECT_TIMEOUT_MS / 1000} s")
        }
        if (result.responseCode != BillingClient.BillingResponseCode.OK) throw error(result)
    }

    override suspend fun connect(): Boolean = try {
        connected()
        client.isFeatureSupported(BillingClient.FeatureType.SUBSCRIPTIONS).responseCode == BillingClient.BillingResponseCode.OK
    } catch (e: PurchasesException) {
        false
    }

    override suspend fun disconnect() {
        client.endConnection()
    }

    // ---- Products

    override suspend fun products(ids: List<String>, query: ProductQuery): List<StoreProduct> {
        connected()
        val found = mutableListOf<ProductDetails>()
        if (query != ProductQuery.SUBSCRIPTIONS) found += details(ids, BillingClient.ProductType.INAPP)
        if (query != ProductQuery.IN_APP) found += details(ids, BillingClient.ProductType.SUBS)
        synchronized(details) { found.forEach { details[it.productId] = it } }
        return ids.mapNotNull { id -> found.firstOrNull { it.productId == id }?.let(::product) }
    }

    private suspend fun details(ids: List<String>, type: String): List<ProductDetails> {
        val params = QueryProductDetailsParams.newBuilder()
            .setProductList(ids.map { QueryProductDetailsParams.Product.newBuilder().setProductId(it).setProductType(type).build() })
            .build()
        return suspendCancellableCoroutine { cont ->
            client.queryProductDetailsAsync(params) { result, list ->
                if (!cont.isActive) return@queryProductDetailsAsync
                if (result.responseCode == BillingClient.BillingResponseCode.OK) {
                    cont.resume(list.productDetailsList)
                } else {
                    cont.resumeWith(Result.failure(error(result)))
                }
            }
        }
    }

    private fun product(d: ProductDetails): StoreProduct? {
        if (d.productType == BillingClient.ProductType.INAPP) {
            val o = d.oneTimePurchaseOfferDetailsList?.firstOrNull() ?: d.oneTimePurchaseOfferDetails ?: return null
            return StoreProduct(
                id = d.productId,
                kind = ProductKind.ONE_TIME,
                title = d.name,
                description = d.description,
                displayPrice = o.formattedPrice,
                price = o.priceAmountMicros / 1_000_000.0,
                currency = o.priceCurrencyCode,
                period = "",
                trialDays = 0u,
                offerToken = o.offerToken.orEmpty(),
                offers = emptyList(),
                groupId = "",
                familyShareable = false,
            )
        }
        val all = d.subscriptionOfferDetails.orEmpty()
        val offer = defaultOffer(all) ?: return null
        val regular = offer.pricingPhases.pricingPhaseList.lastOrNull { it.priceAmountMicros > 0 } ?: return null
        val trial = offer.pricingPhases.pricingPhaseList.firstOrNull()?.takeIf { it.priceAmountMicros == 0L }
        return StoreProduct(
            id = d.productId,
            kind = ProductKind.SUBSCRIPTION,
            title = d.name,
            description = d.description,
            displayPrice = regular.formattedPrice,
            price = regular.priceAmountMicros / 1_000_000.0,
            currency = regular.priceCurrencyCode,
            period = regular.billingPeriod,
            trialDays = (trial?.let { days(it.billingPeriod) * it.billingCycleCount.coerceAtLeast(1) } ?: 0).toUInt(),
            offerToken = offer.offerToken,
            offers = all.map(::offer),
            groupId = "",
            familyShareable = false,
        )
    }

    /** A free trial on an auto-renewing plan when Play offers one to this user (it leaves trials out once
     *  used), else the auto-renewing base plan. Prepaid plans are not the default. */
    private fun defaultOffer(offers: List<ProductDetails.SubscriptionOfferDetails>): ProductDetails.SubscriptionOfferDetails? {
        fun renews(o: ProductDetails.SubscriptionOfferDetails) =
            o.pricingPhases.pricingPhaseList.lastOrNull()?.recurrenceMode == ProductDetails.RecurrenceMode.INFINITE_RECURRING
        val renewing = offers.filter(::renews)
        return renewing.firstOrNull { it.pricingPhases.pricingPhaseList.firstOrNull()?.priceAmountMicros == 0L }
            ?: renewing.firstOrNull { it.offerId == null }
            ?: renewing.firstOrNull()
    }

    private fun offer(o: ProductDetails.SubscriptionOfferDetails) = SubscriptionOffer(
        id = o.offerId.orEmpty(),
        basePlanId = o.basePlanId,
        offerToken = o.offerToken,
        tags = o.offerTags,
        phases = o.pricingPhases.pricingPhaseList.map { p ->
            PricingPhase(
                displayPrice = p.formattedPrice,
                price = p.priceAmountMicros / 1_000_000.0,
                currency = p.priceCurrencyCode,
                period = p.billingPeriod,
                cycles = p.billingCycleCount.toUInt(),
                mode = when {
                    p.priceAmountMicros == 0L -> PaymentMode.FREE_TRIAL
                    p.recurrenceMode == ProductDetails.RecurrenceMode.NON_RECURRING -> PaymentMode.PAY_UP_FRONT
                    else -> PaymentMode.PAY_AS_YOU_GO
                },
            )
        },
    )

    // ---- Buying

    override suspend fun purchase(request: PurchaseRequest): PurchaseResult {
        connected()
        var d = synchronized(details) { details[request.productId] }
        if (d == null) {
            products(listOf(request.productId), ProductQuery.ALL)
            d = synchronized(details) { details[request.productId] }
        }
        val product = d ?: throw PurchasesException.Store(PurchaseErrorCode.ITEM_UNAVAILABLE, "no product ${request.productId}")
        val subscription = product.productType == BillingClient.ProductType.SUBS
        val token = request.offerToken.ifEmpty {
            if (subscription) defaultOffer(product.subscriptionOfferDetails.orEmpty())?.offerToken.orEmpty()
            else product.oneTimePurchaseOfferDetailsList?.firstOrNull()?.offerToken.orEmpty()
        }
        if (subscription && token.isEmpty()) {
            throw PurchasesException.Store(PurchaseErrorCode.DEVELOPER_ERROR, "${request.productId}: no offer to buy")
        }
        // A subscription replaces the app's active one instead of running next to it.
        val replace = if (!subscription) "" else request.replaceToken.ifEmpty {
            queryPurchases(BillingClient.ProductType.SUBS).firstOrNull { request.productId !in it.products }?.purchaseToken.orEmpty()
        }
        val productParams = BillingFlowParams.ProductDetailsParams.newBuilder().setProductDetails(product)
        if (token.isNotEmpty()) productParams.setOfferToken(token)
        val params = BillingFlowParams.newBuilder()
            .setProductDetailsParamsList(listOf(productParams.build()))
            .setIsOfferPersonalized(request.personalizedPrice)
        if (request.accountToken.isNotEmpty()) params.setObfuscatedAccountId(request.accountToken)
        if (request.profileToken.isNotEmpty()) params.setObfuscatedProfileId(request.profileToken)
        if (replace.isNotEmpty()) {
            params.setSubscriptionUpdateParams(
                BillingFlowParams.SubscriptionUpdateParams.newBuilder()
                    .setOldPurchaseToken(replace)
                    .setSubscriptionReplacementMode(replacementMode(request.replacement))
                    .build(),
            )
        }
        return withContext(Dispatchers.Main) {
            val act = activity ?: throw PurchasesException.Platform("no visible activity to show Google Play")
            if (pending != null) throw PurchasesException.Store(PurchaseErrorCode.DEVELOPER_ERROR, "a purchase is already in progress")
            val result = CompletableDeferred<PurchaseResult>()
            pending = result
            try {
                val launched = client.launchBillingFlow(act, params.build())
                when (launched.responseCode) {
                    BillingClient.BillingResponseCode.OK -> result.await()
                    BillingClient.BillingResponseCode.USER_CANCELED -> PurchaseResult.Cancelled
                    else -> throw error(launched)
                }
            } finally {
                if (pending === result) pending = null
            }
        }
    }

    override fun onPurchasesUpdated(result: BillingResult, purchases: MutableList<Purchase>?) {
        val waiting = pending
        if (waiting != null) {
            pending = null
            when (result.responseCode) {
                BillingClient.BillingResponseCode.OK -> {
                    val bought = purchases.orEmpty().firstOrNull()
                    when {
                        bought == null -> waiting.complete(PurchaseResult.Cancelled)
                        bought.purchaseState == Purchase.PurchaseState.PENDING -> waiting.complete(PurchaseResult.Pending)
                        else -> waiting.complete(PurchaseResult.Purchased(storePurchase(bought)))
                    }
                    // Any other purchase of the same update arrives as an event.
                    purchases.orEmpty().drop(1).forEach { events.trySend(PurchaseEvent.Updated(storePurchase(it))) }
                }
                BillingClient.BillingResponseCode.USER_CANCELED -> waiting.complete(PurchaseResult.Cancelled)
                else -> waiting.completeExceptionally(error(result))
            }
            return
        }
        // Outside `purchase`: an approved pending purchase, a purchase made in the Play Store.
        when (result.responseCode) {
            BillingClient.BillingResponseCode.OK -> purchases.orEmpty().forEach { events.trySend(PurchaseEvent.Updated(storePurchase(it))) }
            BillingClient.BillingResponseCode.USER_CANCELED -> {}
            else -> {
                val e = error(result)
                events.trySend(PurchaseEvent.Failed((e as? PurchasesException.Store)?.code ?: PurchaseErrorCode.UNKNOWN, result.debugMessage))
            }
        }
    }

    override suspend fun finish(purchase: StorePurchase, consume: Boolean) {
        connected()
        if (consume) {
            val result = suspendCancellableCoroutine { cont ->
                client.consumeAsync(ConsumeParams.newBuilder().setPurchaseToken(purchase.token).build()) { r, _ ->
                    if (cont.isActive) cont.resume(r)
                }
            }
            if (result.responseCode != BillingClient.BillingResponseCode.OK) throw error(result)
            return
        }
        // The backend may have acknowledged it already.
        val owned = queryPurchases(BillingClient.ProductType.SUBS) + queryPurchases(BillingClient.ProductType.INAPP)
        if (owned.any { it.purchaseToken == purchase.token && it.isAcknowledged }) return
        val result = suspendCancellableCoroutine { cont ->
            client.acknowledgePurchase(AcknowledgePurchaseParams.newBuilder().setPurchaseToken(purchase.token).build()) {
                if (cont.isActive) cont.resume(it)
            }
        }
        if (result.responseCode != BillingClient.BillingResponseCode.OK) throw error(result)
    }

    // ---- What the account owns

    private suspend fun queryPurchases(type: String): List<Purchase> = suspendCancellableCoroutine { cont ->
        client.queryPurchasesAsync(QueryPurchasesParams.newBuilder().setProductType(type).build()) { result, purchases ->
            if (!cont.isActive) return@queryPurchasesAsync
            if (result.responseCode == BillingClient.BillingResponseCode.OK) cont.resume(purchases) else cont.resumeWith(Result.failure(error(result)))
        }
    }

    override suspend fun owned(onlyActive: Boolean): List<StorePurchase> {
        connected()
        return (queryPurchases(BillingClient.ProductType.SUBS) + queryPurchases(BillingClient.ProductType.INAPP)).map(::storePurchase)
    }

    override suspend fun restore(): List<StorePurchase> = owned(true).filter { !it.pending }

    override suspend fun activeSubscriptions(ids: List<String>): List<StorePurchase> {
        connected()
        return queryPurchases(BillingClient.ProductType.SUBS)
            .filter { it.purchaseState == Purchase.PurchaseState.PURCHASED && (ids.isEmpty() || it.products.any(ids::contains)) }
            .map(::storePurchase)
    }

    override suspend fun hasActiveSubscriptions(ids: List<String>): Boolean = activeSubscriptions(ids).isNotEmpty()

    override suspend fun currentEntitlement(productId: String): StorePurchase? =
        owned(true).firstOrNull { it.productId == productId && !it.pending }

    /** Play keeps only what is owned now (purchase history was removed from the billing library). */
    override suspend fun latestTransaction(productId: String): StorePurchase? =
        owned(true).filter { it.productId == productId }.maxByOrNull { it.purchaseTime }

    override suspend fun pending(): List<StorePurchase> = owned(true).filter { it.pending || !it.acknowledged }

    override suspend fun clearPending() {
        throw PurchasesException.Unsupported("Google Play: finish each purchase (acknowledge or consume)")
    }

    override suspend fun subscriptionStatus(productId: String): List<SubscriptionStatus> {
        throw PurchasesException.Unsupported("Google Play: subscription status comes from the Play Developer API on your server")
    }

    override suspend fun introOfferEligible(groupId: String): Boolean {
        throw PurchasesException.Unsupported("Google Play: a trial offer is offered only to eligible users (StoreProduct.trial_days)")
    }

    // ---- Google Play's own pages

    override suspend fun manageSubscriptions(productId: String) {
        val uri = if (productId.isEmpty()) {
            "https://play.google.com/store/account/subscriptions"
        } else {
            "https://play.google.com/store/account/subscriptions?sku=${Uri.encode(productId)}&package=${Uri.encode(context.packageName)}"
        }
        open(uri)
    }

    override suspend fun redeemCode() = open("https://play.google.com/redeem")

    private suspend fun open(uri: String) = withContext(Dispatchers.Main) {
        val intent = Intent(Intent.ACTION_VIEW, Uri.parse(uri))
        val act = activity
        if (act != null) act.startActivity(intent) else context.startActivity(intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
    }

    override suspend fun refund(productId: String): Boolean {
        throw PurchasesException.Unsupported("Google Play: refunds are requested in Google Play or refunded by your server")
    }

    // ---- Receipts, sync, storefront

    override suspend fun receipt(): String {
        throw PurchasesException.Unsupported("Google Play has no app receipt: send the purchase token")
    }

    override suspend fun appTransaction(): String {
        throw PurchasesException.Unsupported("Google Play has no app transaction")
    }

    /** Reconnects and reads the purchases again (updates arrive as events). */
    override suspend fun sync() {
        client.endConnection()
        connected()
        owned(true)
    }

    override suspend fun storefront(): String {
        connected()
        return suspendCancellableCoroutine { cont ->
            client.getBillingConfigAsync(GetBillingConfigParams.newBuilder().build()) { result, config ->
                if (!cont.isActive) return@getBillingConfigAsync
                if (result.responseCode == BillingClient.BillingResponseCode.OK) cont.resume(config?.countryCode.orEmpty())
                else cont.resumeWith(Result.failure(error(result)))
            }
        }
    }

    // ---- Promoted products: an App Store feature

    override suspend fun promotedProduct(): String? = null

    override suspend fun purchasePromoted(): PurchaseResult {
        throw PurchasesException.Unsupported("Google Play has no promoted in-app purchases")
    }

    // ---- Events

    override suspend fun nextEvent(): PurchaseEvent = events.receive()

    // ---- Helpers

    private fun storePurchase(p: Purchase): StorePurchase {
        val order = p.orderId.orEmpty()
        val productId = p.products.firstOrNull().orEmpty()
        val type = synchronized(details) { details[productId]?.productType }
        return StorePurchase(
            productId = productId,
            kind = if (type == BillingClient.ProductType.INAPP) ProductKind.ONE_TIME else ProductKind.SUBSCRIPTION,
            transactionId = order.ifEmpty { p.purchaseToken },
            // Renewals are `GPA.xxxx..N`; the first purchase is the part before `..`.
            originalTransactionId = order.substringBefore(".."),
            token = p.purchaseToken,
            quantity = p.quantity.coerceAtLeast(1).toUInt(),
            purchaseTime = p.purchaseTime,
            expirationTime = 0,
            autoRenewing = p.isAutoRenewing,
            acknowledged = p.isAcknowledged,
            pending = p.purchaseState == Purchase.PurchaseState.PENDING,
            accountToken = p.accountIdentifiers?.obfuscatedAccountId.orEmpty(),
            environment = "",
        )
    }

    private fun replacementMode(m: ReplacementMode): Int = when (m) {
        ReplacementMode.DEFAULT, ReplacementMode.WITH_TIME_PRORATION -> BillingFlowParams.SubscriptionUpdateParams.ReplacementMode.WITH_TIME_PRORATION
        ReplacementMode.CHARGE_PRORATED_PRICE -> BillingFlowParams.SubscriptionUpdateParams.ReplacementMode.CHARGE_PRORATED_PRICE
        ReplacementMode.CHARGE_FULL_PRICE -> BillingFlowParams.SubscriptionUpdateParams.ReplacementMode.CHARGE_FULL_PRICE
        ReplacementMode.WITHOUT_PRORATION -> BillingFlowParams.SubscriptionUpdateParams.ReplacementMode.WITHOUT_PRORATION
        ReplacementMode.DEFERRED -> BillingFlowParams.SubscriptionUpdateParams.ReplacementMode.DEFERRED
    }

    private fun error(r: BillingResult): PurchasesException {
        val code = when (r.responseCode) {
            BillingClient.BillingResponseCode.USER_CANCELED -> PurchaseErrorCode.USER_CANCELLED
            BillingClient.BillingResponseCode.BILLING_UNAVAILABLE, BillingClient.BillingResponseCode.FEATURE_NOT_SUPPORTED ->
                PurchaseErrorCode.BILLING_UNAVAILABLE
            BillingClient.BillingResponseCode.SERVICE_DISCONNECTED, BillingClient.BillingResponseCode.SERVICE_UNAVAILABLE ->
                PurchaseErrorCode.SERVICE_ERROR
            BillingClient.BillingResponseCode.NETWORK_ERROR -> PurchaseErrorCode.NETWORK_ERROR
            BillingClient.BillingResponseCode.ITEM_UNAVAILABLE -> PurchaseErrorCode.ITEM_UNAVAILABLE
            BillingClient.BillingResponseCode.ITEM_ALREADY_OWNED -> PurchaseErrorCode.ALREADY_OWNED
            BillingClient.BillingResponseCode.ITEM_NOT_OWNED -> PurchaseErrorCode.NOT_OWNED
            BillingClient.BillingResponseCode.DEVELOPER_ERROR -> PurchaseErrorCode.DEVELOPER_ERROR
            else -> PurchaseErrorCode.UNKNOWN
        }
        return if (code == PurchaseErrorCode.BILLING_UNAVAILABLE) {
            PurchasesException.Unavailable("Google Play billing: ${r.debugMessage} (${r.responseCode})")
        } else {
            PurchasesException.Store(code, "${r.debugMessage} (${r.responseCode})")
        }
    }

    /** ISO 8601 period ("P1W", "P7D", "P1M") in days. */
    private fun days(period: String): Int {
        val m = Regex("P(\\d+)([DWMY])").matchEntire(period) ?: return 0
        val n = m.groupValues[1].toInt()
        return when (m.groupValues[2]) {
            "D" -> n
            "W" -> n * 7
            "M" -> n * 30
            else -> n * 365
        }
    }
}
