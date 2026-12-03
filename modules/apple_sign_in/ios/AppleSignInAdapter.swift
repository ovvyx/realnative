// Adapter: AppleSignIn contract → Sign in with Apple (`ASAuthorizationController`). Needs the
// "Sign in with Apple" capability (`com.apple.developer.applesignin`) on the app target. No logic.
import AuthenticationServices
import UIKit

/// Factory used by the generated root view (UI-scoped contract, ADR-0004).
@MainActor public func makeAppleSignIn() -> any AppleSignIn { AppleSignInAdapter() }

@MainActor
public final class AppleSignInAdapter: NSObject, AppleSignIn, ASAuthorizationControllerDelegate,
    ASAuthorizationControllerPresentationContextProviding
{
    private var pending: CheckedContinuation<AppleCredential, Error>?

    override public init() { super.init() }

    public func signIn(request: AppleSignInRequest) async throws -> AppleCredential {
        guard pending == nil else { throw AppleSignInError.Platform(detail: "sign-in is already open") }
        return try await withCheckedThrowingContinuation { cont in
            pending = cont
            let r = ASAuthorizationAppleIDProvider().createRequest()
            if request.requestNameAndEmail { r.requestedScopes = [.fullName, .email] }
            r.nonce = request.nonce
            let controller = ASAuthorizationController(authorizationRequests: [r])
            controller.delegate = self
            controller.presentationContextProvider = self
            controller.performRequests()
        }
    }

    public func presentationAnchor(for controller: ASAuthorizationController) -> ASPresentationAnchor {
        let scenes = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
        let scene = scenes.first { $0.activationState == .foregroundActive } ?? scenes.first
        return scene?.keyWindow ?? ASPresentationAnchor()
    }

    public func authorizationController(
        controller: ASAuthorizationController, didCompleteWithAuthorization authorization: ASAuthorization
    ) {
        guard let cont = pending else { return }
        pending = nil
        guard let c = authorization.credential as? ASAuthorizationAppleIDCredential,
            let data = c.identityToken, let token = String(data: data, encoding: .utf8)
        else {
            cont.resume(throwing: AppleSignInError.Platform(detail: "no identity token"))
            return
        }
        cont.resume(returning: AppleCredential(
            idToken: token,
            authorizationCode: c.authorizationCode.flatMap { String(data: $0, encoding: .utf8) },
            userId: c.user,
            email: c.email,
            givenName: c.fullName?.givenName,
            familyName: c.fullName?.familyName))
    }

    public func authorizationController(controller: ASAuthorizationController, didCompleteWithError error: Error) {
        guard let cont = pending else { return }
        pending = nil
        switch (error as? ASAuthorizationError)?.code {
        case .canceled: cont.resume(throwing: AppleSignInError.Cancelled)
        case .notHandled, .unknown, .notInteractive:
            cont.resume(throwing: AppleSignInError.Unavailable(detail: error.localizedDescription))
        default: cont.resume(throwing: AppleSignInError.Platform(detail: error.localizedDescription))
        }
    }
}
