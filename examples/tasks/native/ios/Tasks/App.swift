// User-owned host app (created once by `realnative new`). Add SDK setup here as in any iOS app.
import SwiftUI
import RealNativeApp

@main
struct HostApp: App {
    init() {
        // Adapters for platform contracts are passed here once per process (ADR-0004).
        RealNative.install(Platform(
            httpClient: URLSessionHttpClient(),
            appPaths: FileManagerAppPaths(),
            secureStorage: KeychainSecureStorage()
        ))
    }

    var body: some Scene {
        WindowGroup {
            RealNativeRoot()
        }
    }
}
