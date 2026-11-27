// swift-tools-version: 6.0
// The firebase_push module for iOS, a package of its own: it brings the Firebase SDK, which only the
// apps that use the module should resolve. Adapters in `ios/`, UniFFI bindings in `bindings/`.
import PackageDescription

let package = Package(
    name: "firebase_push",
    platforms: [.iOS(.v18)],
    products: [.library(name: "FirebasePushUI", targets: ["FirebasePushUI"])],
    dependencies: [.package(url: "https://github.com/firebase/firebase-ios-sdk", exact: "13.2.0")],
    targets: [
        .target(name: "firebase_pushFFI", path: "bindings/firebase_pushFFI"),
        .target(
            name: "FirebasePushUI",
            dependencies: [
                "firebase_pushFFI",
                .product(name: "FirebaseMessaging", package: "firebase-ios-sdk"),
            ],
            path: ".",
            sources: ["ios", "bindings/swift"],
            // UniFFI 0.32 async glue is not Swift 6 clean (ADR-0005).
            swiftSettings: [.swiftLanguageMode(.v5)]
        ),
    ]
)
