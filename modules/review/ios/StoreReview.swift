// Adapter: Review contract → StoreKit's `AppStore.requestReview(in:)`. No logic.
import StoreKit
import UIKit

/// Factory used by the generated root view (UI-scoped contract, ADR-0004).
@MainActor public func makeReview() -> any Review { StoreReview() }

public final class StoreReview: Review, @unchecked Sendable {
    public init() {}

    public func isAvailable() async throws -> Bool { await Self.scene() != nil }

    public func requestReview() async throws -> Bool {
        guard let scene = await Self.scene() else { return false }
        await MainActor.run { AppStore.requestReview(in: scene) }
        return true
    }

    @MainActor private static func scene() -> UIWindowScene? {
        UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }.first { $0.activationState == .foregroundActive }
    }
}
