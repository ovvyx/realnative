// Adapter: GoogleSignIn contract → Google Sign-In SDK (`GIDSignIn`). No logic.
import GoogleSignIn
import UIKit

/// Factory used by the generated root view (UI-scoped contract, ADR-0004).
@MainActor public func makeGoogleSignIn() -> any GoogleSignIn { GoogleSignInAdapter() }

public final class GoogleSignInAdapter: GoogleSignIn, @unchecked Sendable {
    public init() {}

    public func signIn(request: GoogleSignInRequest) async throws -> GoogleCredential {
        try await MainActor.run { try Self.checkUrlScheme(clientId: request.iosClientId) }
        guard let presenter = await Self.presenter() else {
            throw GoogleSignInError.Unavailable(detail: "no window to show sign-in in")
        }
        let result: GIDSignInResult
        do {
            result = try await presenter.signIn(
                configuration: GIDConfiguration(clientID: request.iosClientId, serverClientID: request.serverClientId),
                nonce: request.nonce)
        } catch let error as GIDSignInError {
            switch error.code {
            case .canceled: throw GoogleSignInError.Cancelled
            case .EMM, .keychain: throw GoogleSignInError.Unavailable(detail: error.localizedDescription)
            default: throw GoogleSignInError.Platform(detail: error.localizedDescription)
            }
        }
        guard let token = result.user.idToken?.tokenString else {
            throw GoogleSignInError.Platform(detail: "no ID token")
        }
        let profile = result.user.profile
        return GoogleCredential(
            idToken: token,
            email: profile?.email,
            displayName: profile?.name,
            givenName: profile?.givenName,
            familyName: profile?.familyName,
            pictureUrl: profile?.hasImage == true ? profile?.imageURL(withDimension: 256)?.absoluteString : nil)
    }

    public func signOut() async throws {
        await MainActor.run { GIDSignIn.sharedInstance.signOut() }
    }

    /// The SDK stops the app (an exception) when the reversed client ID is not a URL scheme of the
    /// app; report it as an error instead.
    @MainActor private static func checkUrlScheme(clientId: String) throws {
        let scheme = clientId.split(separator: ".").reversed().joined(separator: ".")
        let types = Bundle.main.object(forInfoDictionaryKey: "CFBundleURLTypes") as? [[String: Any]] ?? []
        let schemes = types.flatMap { $0["CFBundleURLSchemes"] as? [String] ?? [] }
        guard schemes.contains(scheme) else {
            throw GoogleSignInError.Unavailable(
                detail: "URL scheme \(scheme) is missing: add it to [links] schemes in realnative.toml")
        }
    }

    @MainActor private static func presenter() -> UIViewController? {
        let scenes = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
        let scene = scenes.first { $0.activationState == .foregroundActive } ?? scenes.first
        var top = scene?.keyWindow?.rootViewController
        while let presented = top?.presentedViewController { top = presented }
        return top
    }
}

private extension UIViewController {
    @MainActor func signIn(configuration: GIDConfiguration, nonce: String?) async throws -> GIDSignInResult {
        GIDSignIn.sharedInstance.configuration = configuration
        return try await withCheckedThrowingContinuation { cont in
            GIDSignIn.sharedInstance.signIn(
                withPresenting: self, hint: nil, additionalScopes: nil, nonce: nonce
            ) { result, error in
                if let result { cont.resume(returning: result) } else {
                    cont.resume(throwing: error ?? GoogleSignInError.Platform(detail: "no result"))
                }
            }
        }
    }
}
