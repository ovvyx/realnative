// Adapter: ErrorReports contract → sentry-cocoa. Starting it starts the SDK (crash reports) and the
// reports of Rust panics. No logic.
import Foundation
import Sentry

public final class SentryErrorReports: ErrorReports, @unchecked Sendable {
    /// Call once at launch, in the `App`'s `init()` before `RealNative.install`. `configure` sets
    /// further SDK options (sample rates, release, ...).
    public init(dsn: String, environment: String = "production", configure: ((Options) -> Void)? = nil) {
        SentrySDK.start { options in
            options.dsn = dsn
            options.environment = environment
            configure?(options)
        }
        reportPanics()
    }

    public func captureError(kind: String, message: String) {
        SentrySDK.capture(error: NSError(domain: kind, code: 0, userInfo: [NSLocalizedDescriptionKey: message]))
    }

    public func captureMessage(message: String, level: Level) {
        SentrySDK.capture(message: message) { scope in scope.setLevel(Self.level(level)) }
    }

    public func addBreadcrumb(category: String, message: String) {
        let crumb = Breadcrumb(level: .info, category: category)
        crumb.message = message
        SentrySDK.addBreadcrumb(crumb)
    }

    public func setUser(id: String?) {
        SentrySDK.setUser(id.map { User(userId: $0) })
    }

    public func setTag(key: String, value: String) {
        SentrySDK.configureScope { $0.setTag(value: value, key: key) }
    }

    public func capturePanic(message: String, backtrace: String) {
        let event = Event(level: .fatal)
        event.message = SentryMessage(formatted: message)
        event.exceptions = [Exception(value: message, type: "panic")]
        event.extra = ["backtrace": backtrace]
        SentrySDK.capture(event: event)
        // The panic may end the process next: send what is queued now.
        SentrySDK.flush(timeout: 2)
    }

    private static func level(_ l: Level) -> SentryLevel {
        switch l {
        case .debug: .debug
        case .info: .info
        case .warning: .warning
        case .error: .error
        case .fatal: .fatal
        }
    }
}
