// swift-tools-version: 6.0
// The sentry module for iOS, a package of its own: it brings the Sentry SDK, which only the apps that
// use the module should resolve. Adapters in `ios/`, UniFFI bindings in `bindings/`.
import PackageDescription

let package = Package(
    name: "sentry",
    platforms: [.iOS(.v18)],
    products: [.library(name: "SentryReports", targets: ["SentryReports"])],
    dependencies: [.package(url: "https://github.com/getsentry/sentry-cocoa", exact: "9.34.0")],
    targets: [
        .target(name: "sentryFFI", path: "bindings/sentryFFI"),
        .target(
            name: "SentryReports",
            dependencies: [
                "sentryFFI",
                .product(name: "Sentry", package: "sentry-cocoa"),
            ],
            path: ".",
            sources: ["ios", "bindings/swift"],
            // UniFFI 0.32 async glue is not Swift 6 clean (ADR-0005).
            swiftSettings: [.swiftLanguageMode(.v5)]
        ),
    ]
)
