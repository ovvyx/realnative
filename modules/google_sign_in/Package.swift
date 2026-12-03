// swift-tools-version: 6.0
// The google_sign_in module for iOS, a package of its own: it brings the Google Sign-In SDK, which
// only the apps that use the module should resolve. Adapters in `ios/`, UniFFI bindings in `bindings/`.
import PackageDescription

let package = Package(
    name: "google_sign_in",
    platforms: [.iOS(.v18)],
    products: [.library(name: "GoogleSignInUI", targets: ["GoogleSignInUI"])],
    dependencies: [.package(url: "https://github.com/google/GoogleSignIn-iOS", exact: "10.1.0")],
    targets: [
        .target(name: "google_sign_inFFI", path: "bindings/google_sign_inFFI"),
        .target(
            name: "GoogleSignInUI",
            dependencies: [
                "google_sign_inFFI",
                .product(name: "GoogleSignIn", package: "GoogleSignIn-iOS"),
            ],
            path: ".",
            sources: ["ios", "bindings/swift"],
            // UniFFI 0.32 async glue is not Swift 6 clean (ADR-0005).
            swiftSettings: [.swiftLanguageMode(.v5)]
        ),
    ]
)
