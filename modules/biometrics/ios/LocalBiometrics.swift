// Adapter: Biometrics contract → LocalAuthentication (`LAContext`), Keychain items with an access
// control, and Secure Enclave keys (a Keychain key where the device has no Secure Enclave). No logic.
import CryptoKit
import Foundation
import LocalAuthentication
import Security

/// Factory used by the generated root view (UI-scoped contract, ADR-0004).
@MainActor public func makeBiometrics() -> any Biometrics { LocalBiometrics() }

public final class LocalBiometrics: Biometrics, @unchecked Sendable {
    private let lock = NSLock()
    /// The context of the open prompt (`cancel` invalidates it).
    private var open: LAContext?
    private var cancelled = false
    private let service = (Bundle.main.bundleIdentifier ?? "app") + ".realnative.biometrics"

    public init() {}

    // MARK: Authentication

    public func status() async throws -> BiometricStatus {
        let ctx = LAContext()
        var error: NSError?
        let enrolled = ctx.canEvaluatePolicy(.deviceOwnerAuthenticationWithBiometrics, error: &error)
        let kinds: [BiometryKind] = switch ctx.biometryType {
        case .faceID: [.face]
        case .touchID: [.fingerprint]
        case .opticID: [.iris]
        default: []
        }
        // A passcode is required for biometrics, so this policy fails only without one.
        let passcode = LAContext().canEvaluatePolicy(.deviceOwnerAuthentication, error: nil)
        return BiometricStatus(
            hasHardware: ctx.biometryType != .none,
            enrolled: enrolled,
            kinds: kinds,
            level: enrolled ? .biometricStrong : passcode ? .deviceCredential : SecurityLevel.none,
            deviceCredentialSet: passcode
        )
    }

    public func authenticate(prompt: Prompt) async throws -> AuthMethod {
        let ctx = begin(prompt)
        defer { end(ctx) }
        let policy: LAPolicy = prompt.allowDeviceCredential ? .deviceOwnerAuthentication : .deviceOwnerAuthenticationWithBiometrics
        do {
            try await ctx.evaluatePolicy(policy, localizedReason: prompt.title)
        } catch {
            throw mapped(error)
        }
        return prompt.allowDeviceCredential ? .unknown : .biometric
    }

    public func cancel() async throws {
        lock.withLock {
            guard let open else { return }
            cancelled = true
            open.invalidate()
        }
    }

    /// A context for one prompt, registered for `cancel`.
    private func begin(_ prompt: Prompt) -> LAContext {
        let ctx = LAContext()
        ctx.localizedReason = prompt.title
        if let cancel = prompt.cancelLabel { ctx.localizedCancelTitle = cancel }
        // Empty hides the fallback button: without the passcode it would only end the prompt.
        ctx.localizedFallbackTitle = prompt.fallbackLabel ?? (prompt.allowDeviceCredential ? nil : "")
        lock.withLock {
            open = ctx
            cancelled = false
        }
        return ctx
    }

    private func end(_ ctx: LAContext) {
        lock.withLock { if open === ctx { open = nil } }
    }

    private func mapped(_ error: Error) -> BiometricError {
        let e = error as NSError
        if e.domain == LAErrorDomain {
            return switch LAError.Code(rawValue: e.code) {
            case .userCancel: .UserCancel
            case .appCancel, .invalidContext: lock.withLock { cancelled } ? .AppCancel : .SystemCancel
            case .systemCancel: .SystemCancel
            case .userFallback: .UserFallback
            case .biometryNotAvailable, .notInteractive: .NotAvailable
            case .biometryNotEnrolled: .NotEnrolled
            case .passcodeNotSet: .PasscodeNotSet
            case .biometryLockout: .Lockout(permanent: false)
            case .authenticationFailed: .AuthenticationFailed
            default: .Platform(detail: "LAError \(e.code): \(e.localizedDescription)")
            }
        }
        return status(OSStatus(e.code), e.localizedDescription)
    }

    private func status(_ s: OSStatus, _ detail: String? = nil) -> BiometricError {
        switch s {
        case errSecUserCanceled: lock.withLock { cancelled } ? .AppCancel : .UserCancel
        case errSecAuthFailed: .AuthenticationFailed
        // The item needs a passcode (WhenPasscodeSet) and the device has none.
        case errSecNotAvailable: .PasscodeNotSet
        default: .Platform(detail: detail ?? (SecCopyErrorMessageString(s, nil) as String? ?? "OSStatus \(s)"))
        }
    }

    private static func accessControl(_ access: Access, key: Bool) throws -> SecAccessControl {
        var flags: SecAccessControlCreateFlags = access.invalidateOnNewBiometrics ? .biometryCurrentSet : .biometryAny
        if access.allowDeviceCredential { flags.formUnion([.or, .devicePasscode]) }
        if key { flags.insert(.privateKeyUsage) }
        var error: Unmanaged<CFError>?
        guard let ac = SecAccessControlCreateWithFlags(nil, kSecAttrAccessibleWhenPasscodeSetThisDeviceOnly, flags, &error) else {
            throw BiometricError.Platform(detail: error.map { "\($0.takeRetainedValue())" } ?? "access control")
        }
        return ac
    }

    /// Security calls that may show the prompt block their thread: never the main one.
    private func off<T: Sendable>(_ body: @escaping @Sendable () throws -> T) async throws -> T {
        try await Task.detached(priority: .userInitiated) { try body() }.value
    }

    // MARK: Secrets (generic password items)

    private func secretQuery(_ key: String) -> [CFString: Any] {
        [kSecClass: kSecClassGenericPassword, kSecAttrService: service, kSecAttrAccount: key, kSecUseDataProtectionKeychain: true]
    }

    /// An unprotected item next to each protected one: whether it exists, or a key's public half.
    /// Looking at the protected item itself would make Face ID ask for its permission.
    private func plainQuery(_ kind: String, _ name: String) -> [CFString: Any] {
        [kSecClass: kSecClassGenericPassword, kSecAttrService: service + "." + kind, kSecAttrAccount: name, kSecUseDataProtectionKeychain: true]
    }

    private func setPlain(_ kind: String, _ name: String, _ data: Data) throws {
        var q = plainQuery(kind, name)
        SecItemDelete(q as CFDictionary)
        q[kSecValueData] = data
        q[kSecAttrAccessible] = kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly
        let s = SecItemAdd(q as CFDictionary, nil)
        guard s == errSecSuccess else { throw status(s) }
    }

    private func plain(_ kind: String, _ name: String) -> Data? {
        var q = plainQuery(kind, name)
        q[kSecReturnData] = true
        var out: CFTypeRef?
        guard SecItemCopyMatching(q as CFDictionary, &out) == errSecSuccess else { return nil }
        return out as? Data
    }

    public func setSecret(key: String, value: String, access: Access) async throws {
        let ac = try Self.accessControl(access, key: false)
        var q = secretQuery(key)
        SecItemDelete(q as CFDictionary)
        q[kSecAttrAccessControl] = ac
        q[kSecValueData] = Data(value.utf8)
        let s = SecItemAdd(q as CFDictionary, nil)
        guard s == errSecSuccess else { throw status(s) }
        try setPlain("exists", key, Data())
    }

    public func getSecret(key: String, prompt: Prompt) async throws -> String? {
        guard try await hasSecret(key: key) else { return nil }
        let ctx = begin(prompt)
        defer { end(ctx) }
        var q = secretQuery(key)
        q[kSecReturnData] = true
        q[kSecUseAuthenticationContext] = ctx
        let query = q as CFDictionary
        let (s, data) = try await off { () -> (OSStatus, Data?) in
            var out: CFTypeRef?
            let s = SecItemCopyMatching(query, &out)
            return (s, out as? Data)
        }
        switch s {
        case errSecSuccess: return data.map { String(decoding: $0, as: UTF8.self) }
        // Listed but unreadable: its access control was invalidated by a new enrollment.
        case errSecItemNotFound:
            try await deleteSecret(key: key)
            throw BiometricError.KeyInvalidated
        default: throw status(s)
        }
    }

    public func hasSecret(key: String) async throws -> Bool { plain("exists", key) != nil }

    public func deleteSecret(key: String) async throws {
        SecItemDelete(plainQuery("exists", key) as CFDictionary)
        let s = SecItemDelete(secretQuery(key) as CFDictionary)
        guard s == errSecSuccess || s == errSecItemNotFound else { throw status(s) }
    }

    // MARK: Signing keys

    private func tag(_ alias: String) -> Data { Data((service + ".key." + alias).utf8) }

    private func keyQuery(_ alias: String) -> [CFString: Any] {
        [kSecClass: kSecClassKey, kSecAttrApplicationTag: tag(alias), kSecAttrKeyType: kSecAttrKeyTypeECSECPrimeRandom, kSecUseDataProtectionKeychain: true]
    }

    /// The private key's reference (no prompt: authentication comes when it signs).
    private func privateKey(_ alias: String, _ ctx: LAContext) -> SecKey? {
        var q = keyQuery(alias)
        q[kSecReturnRef] = true
        q[kSecUseAuthenticationContext] = ctx
        var out: CFTypeRef?
        guard SecItemCopyMatching(q as CFDictionary, &out) == errSecSuccess, let out else { return nil }
        return (out as! SecKey)
    }

    /// DER SubjectPublicKeyInfo of a P-256 key, like Android's `PublicKey.getEncoded()`.
    private static func spki(_ key: SecKey) throws -> Data {
        var error: Unmanaged<CFError>?
        guard let pub = SecKeyCopyPublicKey(key), let point = SecKeyCopyExternalRepresentation(pub, &error) as Data? else {
            throw BiometricError.Platform(detail: error.map { "\($0.takeRetainedValue())" } ?? "no public key")
        }
        let header: [UInt8] = [0x30, 0x59, 0x30, 0x13, 0x06, 0x07, 0x2A, 0x86, 0x48, 0xCE, 0x3D, 0x02, 0x01, 0x06, 0x08, 0x2A, 0x86, 0x48, 0xCE, 0x3D, 0x03, 0x01, 0x07, 0x03, 0x42, 0x00]
        return Data(header) + point
    }

    public func createKey(alias: String, access: Access) async throws -> Data {
        try await deleteKey(alias: alias)
        let ac = try Self.accessControl(access, key: true)
        var attrs: [CFString: Any] = [
            kSecAttrKeyType: kSecAttrKeyTypeECSECPrimeRandom,
            kSecAttrKeySizeInBits: 256,
            kSecUseDataProtectionKeychain: true,
            kSecPrivateKeyAttrs: [kSecAttrIsPermanent: true, kSecAttrApplicationTag: tag(alias), kSecAttrAccessControl: ac] as [CFString: Any],
        ]
        // Without a Secure Enclave: a Keychain key with the same access control. The simulator
        // reports one but cannot make keys in it.
        #if !targetEnvironment(simulator)
        if SecureEnclave.isAvailable { attrs[kSecAttrTokenID] = kSecAttrTokenIDSecureEnclave }
        #endif
        var error: Unmanaged<CFError>?
        guard let key = SecKeyCreateRandomKey(attrs as CFDictionary, &error) else {
            let e = error!.takeRetainedValue()
            let code = OSStatus(CFErrorGetCode(e))
            throw code == errSecNotAvailable ? BiometricError.PasscodeNotSet : BiometricError.Platform(detail: "\(e)")
        }
        let spki = try Self.spki(key)
        try setPlain("public", alias, spki)
        return spki
    }

    public func publicKey(alias: String) async throws -> Data? { plain("public", alias) }

    public func deleteKey(alias: String) async throws {
        SecItemDelete(plainQuery("public", alias) as CFDictionary)
        let s = SecItemDelete(keyQuery(alias) as CFDictionary)
        guard s == errSecSuccess || s == errSecItemNotFound else { throw status(s) }
    }

    public func sign(alias: String, payload: Data, prompt: Prompt) async throws -> Data {
        let ctx = begin(prompt)
        defer { end(ctx) }
        guard let key = privateKey(alias, ctx) else {
            SecItemDelete(plainQuery("public", alias) as CFDictionary)
            throw BiometricError.KeyNotFound
        }
        let result: Result<Data, BiometricError> = try await off {
            var error: Unmanaged<CFError>?
            if let sig = SecKeyCreateSignature(key, .ecdsaSignatureMessageX962SHA256, payload as CFData, &error) {
                return .success(sig as Data)
            }
            return .failure(self.mapped(error!.takeRetainedValue() as Error))
        }
        return try result.get()
    }
}
