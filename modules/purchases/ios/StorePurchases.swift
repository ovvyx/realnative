// Adapter: Purchases contract → StoreKit 2 (`Product`, `Transaction`, `AppStore`, `PurchaseIntent`).
// No logic: what the store sells, buys and owns; the app's backend checks purchases.
import StoreKit
import UIKit

/// Factory used by the generated root view (UI-scoped contract, ADR-0004).
@MainActor public func makePurchases() -> any Purchases { StorePurchases() }

public final class StorePurchases: Purchases, @unchecked Sendable {
    private let lock = NSLock()
    /// Products by id, from `products` calls.
    private var known: [String: Product] = [:]
    /// Verified transactions not finished yet, by id.
    private var unfinished: [UInt64: Transaction] = [:]
    /// Events not taken by `nextEvent` yet, and a waiting caller.
    private var events: [PurchaseEvent] = []
    private var waiting: CheckedContinuation<PurchaseEvent, Error>?
    /// The App Store promotion the user started buying (`PurchaseIntent`).
    private var promoted: Product?
    private var listeners: [Task<Void, Never>] = []

    public init() {
        // From the start (StoreKit's advice): renewals, approved Ask to Buy, purchases made elsewhere.
        listeners.append(Task.detached { [weak self] in
            for await update in Transaction.updates {
                guard let self else { return }
                switch update {
                case .verified:
                    if let p = try? await self.keep(update) { self.post(.updated(purchase: p)) }
                case .unverified(_, let error):
                    self.post(.failed(code: .serviceError, detail: "unverified transaction: \(error.localizedDescription)"))
                }
            }
        })
        // Products promoted in the App Store: the purchase started there.
        listeners.append(Task.detached { [weak self] in
            for await intent in PurchaseIntent.intents {
                guard let self else { return }
                self.lock.withLock {
                    self.promoted = intent.product
                    self.known[intent.product.id] = intent.product
                }
                self.post(.promoted(productId: intent.product.id))
            }
        })
    }

    deinit {
        listeners.forEach { $0.cancel() }
        lock.withLock { waiting }?.resume(throwing: CancellationError())
    }

    // MARK: Connection

    public func connect() async throws -> Bool { AppStore.canMakePayments }

    public func disconnect() async throws {}

    // MARK: Products

    public func products(ids: [String], query: ProductQuery) async throws -> [StoreProduct] {
        let found: [Product]
        do {
            found = try await Product.products(for: ids)
        } catch {
            throw Self.storeError(error)
        }
        lock.withLock { for p in found { known[p.id] = p } }
        var out: [StoreProduct] = []
        for id in ids {
            guard let p = found.first(where: { $0.id == id }) else { continue }
            let subscription = p.type == .autoRenewable
            if query == .inApp && subscription || query == .subscriptions && !subscription { continue }
            out.append(await Self.product(p))
        }
        return out
    }

    private static func product(_ p: Product) async -> StoreProduct {
        var trial: UInt32 = 0
        var offers: [SubscriptionOffer] = []
        if let sub = p.subscription {
            let regular = PricingPhase(
                displayPrice: p.displayPrice,
                price: NSDecimalNumber(decimal: p.price).doubleValue,
                currency: p.priceFormatStyle.currencyCode,
                period: iso(sub.subscriptionPeriod),
                cycles: 0,
                mode: .payAsYouGo
            )
            let eligible = await sub.isEligibleForIntroOffer
            if let intro = sub.introductoryOffer {
                if intro.paymentMode == .freeTrial, eligible {
                    trial = UInt32(days(intro.period) * intro.periodCount)
                }
                if eligible { offers.append(offer(intro, tag: "introductory", regular: regular, currency: p.priceFormatStyle.currencyCode)) }
            }
            for promo in sub.promotionalOffers {
                offers.append(offer(promo, tag: "promotional", regular: regular, currency: p.priceFormatStyle.currencyCode))
            }
            // Win-back offers for former subscribers: only those the App Store says this user can
            // redeem now, best first (as the renewal info lists them).
            let ids = await winBackEligible(sub)
            for id in ids {
                if let o = sub.winBackOffers.first(where: { $0.id == id }) {
                    offers.append(offer(o, tag: "winBack", regular: regular, currency: p.priceFormatStyle.currencyCode))
                }
            }
            offers.append(SubscriptionOffer(id: "", basePlanId: "", offerToken: "", tags: ["base"], phases: [regular]))
        }
        return StoreProduct(
            id: p.id,
            kind: kind(p.type),
            title: p.displayName,
            description: p.description,
            displayPrice: p.displayPrice,
            price: NSDecimalNumber(decimal: p.price).doubleValue,
            currency: p.priceFormatStyle.currencyCode,
            period: p.subscription.map { iso($0.subscriptionPeriod) } ?? "",
            trialDays: trial,
            offerToken: "",
            offers: offers,
            groupId: p.subscription?.subscriptionGroupID ?? "",
            familyShareable: p.isFamilyShareable
        )
    }

    /// The win-back offer ids this user can redeem in the subscription's group (none when the status
    /// cannot be read: offline, never subscribed).
    private static func winBackEligible(_ sub: Product.SubscriptionInfo) async -> [String] {
        guard !sub.winBackOffers.isEmpty, let statuses = try? await sub.status else { return [] }
        var ids: [String] = []
        for s in statuses {
            guard let info = try? s.renewalInfo.payloadValue else { continue }
            for id in info.eligibleWinBackOfferIDs where !ids.contains(id) { ids.append(id) }
        }
        return ids
    }

    private static func offer(_ o: Product.SubscriptionOffer, tag: String, regular: PricingPhase, currency: String) -> SubscriptionOffer {
        let mode: PaymentMode = switch o.paymentMode {
        case .freeTrial: .freeTrial
        case .payUpFront: .payUpFront
        default: .payAsYouGo
        }
        let phase = PricingPhase(
            displayPrice: o.displayPrice,
            price: NSDecimalNumber(decimal: o.price).doubleValue,
            currency: currency,
            period: iso(o.period),
            cycles: UInt32(o.periodCount),
            mode: mode
        )
        return SubscriptionOffer(id: o.id ?? "", basePlanId: "", offerToken: "", tags: [tag], phases: [phase, regular])
    }

    // MARK: Buying

    public func purchase(request: PurchaseRequest) async throws -> PurchaseResult {
        var product = lock.withLock { known[request.productId] }
        if product == nil { product = try? await Product.products(for: [request.productId]).first }
        guard let product else {
            throw PurchasesError.Store(code: .itemUnavailable, detail: "no product \(request.productId)")
        }
        return try await buy(product, request: request)
    }

    public func promotedProduct() async throws -> String? { lock.withLock { promoted?.id } }

    public func purchasePromoted() async throws -> PurchaseResult {
        guard let product = lock.withLock({ promoted }) else {
            throw PurchasesError.Store(code: .developerError, detail: "no promoted product")
        }
        lock.withLock { promoted = nil }
        return try await buy(product, request: nil)
    }

    private func buy(_ product: Product, request: PurchaseRequest?) async throws -> PurchaseResult {
        var options = Set<Product.PurchaseOption>()
        if let r = request {
            if r.quantity > 1 { options.insert(.quantity(Int(r.quantity))) }
            if let token = UUID(uuidString: r.accountToken) { options.insert(.appAccountToken(token)) }
            if let o = r.promotionalOffer {
                guard let nonce = UUID(uuidString: o.nonce), let signature = Data(base64Encoded: o.signature) else {
                    throw PurchasesError.Store(code: .developerError, detail: "promotional offer: nonce must be a UUID, signature base64")
                }
                options.insert(.promotionalOffer(offerID: o.offerId, keyID: o.keyId, nonce: nonce, signature: signature, timestamp: Int(o.timestamp)))
            }
            if !r.winBackOfferId.isEmpty {
                guard let o = product.subscription?.winBackOffers.first(where: { $0.id == r.winBackOfferId }) else {
                    throw PurchasesError.Store(code: .developerError, detail: "no win-back offer \(r.winBackOfferId) for \(product.id)")
                }
                options.insert(.winBackOffer(o))
            }
        }
        // An unfinished transaction of this product that no longer gives anything (an expired or
        // refunded subscription the app never finished) is what StoreKit returns instead of buying:
        // the payment sheet would never come up again. Finished first, so the user can buy anew.
        await finishStale(product.id)
        var result: Product.PurchaseResult
        let scene = await Self.scene()
        do {
            if let scene {
                result = try await product.purchase(confirmIn: scene, options: options)
            } else {
                result = try await product.purchase(options: options)
            }
            // Still such a transaction (one that arrived meanwhile): finished, and bought once more.
            if case .success(.verified(let t)) = result, Self.stale(t) {
                await t.finish()
                _ = lock.withLock { unfinished.removeValue(forKey: t.id) }
                if let scene {
                    result = try await product.purchase(confirmIn: scene, options: options)
                } else {
                    result = try await product.purchase(options: options)
                }
            }
        } catch StoreKitError.userCancelled {
            return .cancelled
        } catch {
            // Where it failed and in which window, for the reports: StoreKit's own description
            // rarely tells a sheet that never came up from a purchase the store refused.
            let state = await MainActor.run { scene.map { Self.describe($0.activationState) } ?? "none" }
            throw Self.storeError(error, context: "purchase of \(product.id), scene \(state)")
        }
        switch result {
        case .success(let verification):
            return .purchased(purchase: try await keep(verification))
        case .userCancelled:
            return .cancelled
        case .pending:
            return .pending
        @unknown default:
            return .cancelled
        }
    }

    public func finish(purchase: StorePurchase, consume: Bool) async throws {
        guard let id = UInt64(purchase.transactionId) else { return }
        if let t = lock.withLock({ unfinished.removeValue(forKey: id) }) {
            await t.finish()
            return
        }
        for await verification in Transaction.unfinished {
            if case .verified(let t) = verification, t.id == id {
                await t.finish()
                return
            }
        }
    }

    // MARK: What the account owns

    public func owned(onlyActive: Bool) async throws -> [StorePurchase] {
        var out: [StorePurchase] = []
        var seen = Set<UInt64>()
        if onlyActive {
            for await v in Transaction.currentEntitlements {
                guard case .verified(let t) = v, t.revocationDate == nil, !t.isUpgraded else { continue }
                if seen.insert(t.id).inserted { out.append(try await keep(v)) }
            }
        } else {
            // The latest transaction of each product, expired subscriptions included.
            var latest: [String: VerificationResult<Transaction>] = [:]
            for await v in Transaction.all {
                guard case .verified(let t) = v, t.revocationDate == nil, !t.isUpgraded else { continue }
                if case .verified(let old)? = latest[t.productID], old.purchaseDate > t.purchaseDate { continue }
                latest[t.productID] = v
            }
            for v in latest.values {
                if case .verified(let t) = v, seen.insert(t.id).inserted { out.append(try await keep(v)) }
            }
        }
        // Not finished yet (consumables are never entitlements).
        for await v in Transaction.unfinished {
            guard case .verified(let t) = v, t.revocationDate == nil else { continue }
            if seen.insert(t.id).inserted { out.append(try await keep(v)) }
        }
        return out
    }

    public func restore() async throws -> [StorePurchase] {
        try await sync()
        return try await owned(onlyActive: true)
    }

    public func activeSubscriptions(ids: [String]) async throws -> [StorePurchase] {
        var out: [StorePurchase] = []
        for await v in Transaction.currentEntitlements {
            guard case .verified(let t) = v, t.productType == .autoRenewable, t.revocationDate == nil, !t.isUpgraded,
                  ids.isEmpty || ids.contains(t.productID) else { continue }
            out.append(try await keep(v))
        }
        return out
    }

    public func hasActiveSubscriptions(ids: [String]) async throws -> Bool {
        try await !activeSubscriptions(ids: ids).isEmpty
    }

    public func currentEntitlement(productId: String) async throws -> StorePurchase? {
        for await v in Transaction.currentEntitlements {
            if case .verified(let t) = v, t.productID == productId, t.revocationDate == nil { return try await keep(v) }
        }
        return nil
    }

    public func latestTransaction(productId: String) async throws -> StorePurchase? {
        guard let v = await Transaction.latest(for: productId), case .verified = v else { return nil }
        return try await keep(v)
    }

    public func pending() async throws -> [StorePurchase] {
        var out: [StorePurchase] = []
        for await v in Transaction.unfinished {
            if case .verified = v { out.append(try await keep(v)) }
        }
        return out
    }

    public func clearPending() async throws {
        for await v in Transaction.unfinished {
            if case .verified(let t) = v {
                await t.finish()
                _ = lock.withLock { unfinished.removeValue(forKey: t.id) }
            }
        }
    }

    public func subscriptionStatus(productId: String) async throws -> [SubscriptionStatus] {
        var product = lock.withLock { known[productId] }
        if product == nil { product = try? await Product.products(for: [productId]).first }
        guard let sub = product?.subscription else {
            throw PurchasesError.Store(code: .itemUnavailable, detail: "\(productId) is not a subscription")
        }
        let statuses: [Product.SubscriptionInfo.Status]
        do {
            statuses = try await sub.status
        } catch {
            throw Self.storeError(error)
        }
        return statuses.map { s in
            let state: String = switch s.state {
            case .subscribed: "subscribed"
            case .expired: "expired"
            case .inBillingRetryPeriod: "inBillingRetryPeriod"
            case .inGracePeriod: "inGracePeriod"
            case .revoked: "revoked"
            default: "unknown"
            }
            let renewal = try? s.renewalInfo.payloadValue
            let transaction = try? s.transaction.payloadValue
            return SubscriptionStatus(
                productId: transaction?.productID ?? productId,
                state: state,
                willAutoRenew: renewal?.willAutoRenew ?? false,
                renewalProductId: renewal?.autoRenewPreference ?? "",
                expirationTime: transaction?.expirationDate.map { Int64($0.timeIntervalSince1970 * 1000) } ?? 0
            )
        }
    }

    public func introOfferEligible(groupId: String) async throws -> Bool {
        await Product.SubscriptionInfo.isEligibleForIntroOffer(for: groupId)
    }

    // MARK: The App Store's own screens

    public func manageSubscriptions(productId: String) async throws {
        guard let scene = await Self.scene() else {
            throw PurchasesError.Platform(detail: "no visible window to show the subscriptions")
        }
        do {
            try await AppStore.showManageSubscriptions(in: scene)
        } catch {
            throw Self.storeError(error)
        }
    }

    public func redeemCode() async throws {
        guard let scene = await Self.scene() else {
            throw PurchasesError.Platform(detail: "no visible window to redeem a code")
        }
        do {
            try await AppStore.presentOfferCodeRedeemSheet(in: scene)
        } catch {
            throw Self.storeError(error)
        }
    }

    public func refund(productId: String) async throws -> Bool {
        guard let v = await Transaction.latest(for: productId), case .verified(let t) = v else {
            throw PurchasesError.Store(code: .notOwned, detail: "no purchase of \(productId)")
        }
        guard let scene = await Self.scene() else {
            throw PurchasesError.Platform(detail: "no visible window to request a refund")
        }
        do {
            return try await t.beginRefundRequest(in: scene) == .success
        } catch {
            throw Self.storeError(error)
        }
    }

    // MARK: Receipts, sync, storefront

    /// The legacy app receipt (deprecated by Apple in iOS 18; kept for backends that still verify
    /// receipts). New backends take `token` (the signed transaction) or `app_transaction`.
    public func receipt() async throws -> String {
        guard let url = Bundle.main.appStoreReceiptURL, let data = try? Data(contentsOf: url) else { return "" }
        return data.base64EncodedString()
    }

    public func appTransaction() async throws -> String {
        do {
            return try await AppTransaction.shared.jwsRepresentation
        } catch {
            throw Self.storeError(error)
        }
    }

    public func sync() async throws {
        do {
            try await AppStore.sync()
        } catch StoreKitError.userCancelled {
            throw PurchasesError.Store(code: .userCancelled, detail: "sign-in cancelled")
        } catch {
            throw Self.storeError(error)
        }
    }

    public func storefront() async throws -> String {
        await Storefront.current?.countryCode ?? ""
    }

    // MARK: Events

    public func nextEvent() async throws -> PurchaseEvent {
        try await withCheckedThrowingContinuation { cont in
            enum Taken { case event(PurchaseEvent), busy, wait }
            let taken: Taken = lock.withLock {
                if !events.isEmpty { return .event(events.removeFirst()) }
                if waiting != nil { return .busy }
                waiting = cont
                return .wait
            }
            switch taken {
            case .event(let e): cont.resume(returning: e)
            case .busy: cont.resume(throwing: PurchasesError.Store(code: .developerError, detail: "next_event is already waiting"))
            case .wait: break
            }
        }
    }

    private func post(_ event: PurchaseEvent) {
        let cont: CheckedContinuation<PurchaseEvent, Error>? = lock.withLock {
            if let w = waiting {
                waiting = nil
                return w
            }
            events.append(event)
            return nil
        }
        cont?.resume(returning: event)
    }

    // MARK: Helpers

    /// A transaction that grants nothing any more: a subscription past its expiration, or a refunded
    /// or revoked purchase.
    private static func stale(_ t: Transaction) -> Bool {
        if t.revocationDate != nil { return true }
        if let end = t.expirationDate, end < Date() { return true }
        return false
    }

    /// Finishes the unfinished transactions of a product that grant nothing any more.
    private func finishStale(_ productId: String) async {
        for await v in Transaction.unfinished {
            guard case .verified(let t) = v, t.productID == productId, Self.stale(t) else { continue }
            await t.finish()
            _ = lock.withLock { unfinished.removeValue(forKey: t.id) }
        }
    }

    /// A verified transaction as a purchase, kept until it is finished.
    private func keep(_ verification: VerificationResult<Transaction>) async throws -> StorePurchase {
        guard case .verified(let t) = verification else {
            var why = ""
            if case .unverified(let t, let e) = verification { why = " \(t.productID) \(t.id): \(e) [\(Self.codes(e))]" }
            throw PurchasesError.Store(code: .serviceError, detail: "the App Store could not verify the transaction\(why)")
        }
        lock.withLock { unfinished[t.id] = t }
        var renews = false
        if t.productType == .autoRenewable, let status = await t.subscriptionStatus, let info = try? status.renewalInfo.payloadValue {
            renews = info.willAutoRenew
        }
        return StorePurchase(
            productId: t.productID,
            kind: Self.kind(t.productType),
            transactionId: String(t.id),
            originalTransactionId: String(t.originalID),
            token: verification.jwsRepresentation,
            quantity: UInt32(max(t.purchasedQuantity, 1)),
            purchaseTime: Int64(t.purchaseDate.timeIntervalSince1970 * 1000),
            expirationTime: t.expirationDate.map { Int64($0.timeIntervalSince1970 * 1000) } ?? 0,
            autoRenewing: renews,
            acknowledged: false,
            pending: false,
            accountToken: t.appAccountToken?.uuidString ?? "",
            environment: t.environment.rawValue
        )
    }

    /// The window the purchase sheet is anchored to: the one with the key window (where the user
    /// tapped), else an active one, else one in the foreground (an iPhone app in an iPad window may
    /// be inactive while a system sheet is over it), else any.
    @MainActor private static func scene() -> UIWindowScene? {
        let scenes = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
        return scenes.first { $0.activationState == .foregroundActive && $0.windows.contains(where: \.isKeyWindow) }
            ?? scenes.first { $0.activationState == .foregroundActive }
            ?? scenes.first { $0.activationState == .foregroundInactive }
            ?? scenes.first
    }

    private static func describe(_ s: UIScene.ActivationState) -> String {
        switch s {
        case .foregroundActive: "active"
        case .foregroundInactive: "inactive"
        case .background: "background"
        case .unattached: "unattached"
        @unknown default: "unknown"
        }
    }

    /// The error's domain and code, and those of the errors under it.
    private static func codes(_ error: Error) -> String {
        var e: NSError? = error as NSError
        var parts: [String] = []
        while let n = e, parts.count < 4 {
            parts.append("\(n.domain) \(n.code)")
            e = n.userInfo[NSUnderlyingErrorKey] as? NSError
        }
        return parts.joined(separator: " < ")
    }

    private static func storeError(_ error: Error, context: String) -> PurchasesError {
        switch storeError(error) {
        case let .Store(code, detail): .Store(code: code, detail: "\(context): \(detail) [\(codes(error))]")
        case let other: other
        }
    }

    private static func storeError(_ error: Error) -> PurchasesError {
        if let e = error as? StoreKitError {
            switch e {
            case .userCancelled: return .Store(code: .userCancelled, detail: e.localizedDescription)
            case .networkError: return .Store(code: .networkError, detail: e.localizedDescription)
            case .notAvailableInStorefront, .notEntitled: return .Store(code: .itemUnavailable, detail: e.localizedDescription)
            case .systemError: return .Store(code: .serviceError, detail: e.localizedDescription)
            default: return .Store(code: .unknown, detail: e.localizedDescription)
            }
        }
        if let e = error as? Product.PurchaseError {
            switch e {
            case .productUnavailable: return .Store(code: .itemUnavailable, detail: e.localizedDescription)
            case .purchaseNotAllowed: return .Store(code: .billingUnavailable, detail: e.localizedDescription)
            case .ineligibleForOffer, .invalidOfferIdentifier, .invalidOfferPrice, .invalidOfferSignature, .missingOfferParameters:
                return .Store(code: .developerError, detail: e.localizedDescription)
            default: return .Store(code: .unknown, detail: e.localizedDescription)
            }
        }
        return .Store(code: .unknown, detail: error.localizedDescription)
    }

    private static func kind(_ type: Product.ProductType) -> ProductKind {
        switch type {
        case .autoRenewable: .subscription
        case .consumable: .consumable
        case .nonConsumable: .nonConsumable
        case .nonRenewable: .nonRenewingSubscription
        default: .nonConsumable
        }
    }

    private static func days(_ p: Product.SubscriptionPeriod) -> Int {
        switch p.unit {
        case .day: p.value
        case .week: p.value * 7
        case .month: p.value * 30
        case .year: p.value * 365
        @unknown default: p.value
        }
    }

    /// "P1M", "P1Y", "P7D".
    private static func iso(_ p: Product.SubscriptionPeriod) -> String {
        switch p.unit {
        case .day: "P\(p.value)D"
        case .week: "P\(p.value)W"
        case .month: "P\(p.value)M"
        case .year: "P\(p.value)Y"
        @unknown default: "P\(p.value)D"
        }
    }
}
