// Adapters: AppPaths → FileManager directories; SecureStorage → Keychain. No logic.
import Foundation
import Security

public final class FileManagerAppPaths: AppPaths {
    public init() {}

    public func dataDir() -> String { dir(.applicationSupportDirectory) }
    public func cacheDir() -> String { dir(.cachesDirectory) }

    private func dir(_ d: FileManager.SearchPathDirectory) -> String {
        let url = FileManager.default.urls(for: d, in: .userDomainMask)[0]
        try? FileManager.default.createDirectory(at: url, withIntermediateDirectories: true)
        return url.path
    }
}

/// Generic-password items of this app (`service`), readable after the first unlock, not synced.
public final class KeychainSecureStorage: SecureStorage {
    private let service: String

    public init(service: String = Bundle.main.bundleIdentifier ?? "app") { self.service = service }

    private func query(_ key: String) -> [String: Any] {
        [kSecClass as String: kSecClassGenericPassword, kSecAttrService as String: service, kSecAttrAccount as String: key]
    }

    public func get(key: String) throws -> String? {
        var q = query(key)
        q[kSecReturnData as String] = true
        q[kSecMatchLimit as String] = kSecMatchLimitOne
        var out: CFTypeRef?
        let s = SecItemCopyMatching(q as CFDictionary, &out)
        if s == errSecItemNotFound { return nil }
        guard s == errSecSuccess, let data = out as? Data else { throw StorageError.Platform(detail: "Keychain read: \(s)") }
        return String(decoding: data, as: UTF8.self)
    }

    public func set(key: String, value: String) throws {
        let data = Data(value.utf8)
        let s = SecItemUpdate(query(key) as CFDictionary, [kSecValueData as String: data] as CFDictionary)
        if s == errSecItemNotFound {
            var q = query(key)
            q[kSecValueData as String] = data
            q[kSecAttrAccessible as String] = kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly
            let a = SecItemAdd(q as CFDictionary, nil)
            guard a == errSecSuccess else { throw StorageError.Platform(detail: "Keychain add: \(a)") }
        } else if s != errSecSuccess {
            throw StorageError.Platform(detail: "Keychain update: \(s)")
        }
    }

    public func delete(key: String) throws {
        let s = SecItemDelete(query(key) as CFDictionary)
        guard s == errSecSuccess || s == errSecItemNotFound else { throw StorageError.Platform(detail: "Keychain delete: \(s)") }
    }
}
