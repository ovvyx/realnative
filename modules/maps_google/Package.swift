// swift-tools-version: 6.0
// The maps_google module for iOS, a package of its own: it brings the Google Maps SDK for iOS, which
// only the apps that use the module should resolve. It draws the `maps` module's `map_view` with
// Google Maps (the `maps` module's MapsUI comes from the RealNative package next to it).
import PackageDescription

let package = Package(
    name: "maps_google",
    platforms: [.iOS(.v18)],
    products: [.library(name: "GoogleMapsUI", targets: ["GoogleMapsUI"])],
    dependencies: [
        .package(url: "https://github.com/googlemaps/ios-maps-sdk", exact: "11.4.0"),
        .package(path: "../../RealNative"),
    ],
    targets: [
        .target(name: "maps_googleFFI", path: "bindings/maps_googleFFI"),
        .target(
            name: "GoogleMapsUI",
            dependencies: [
                "maps_googleFFI",
                .product(name: "GoogleMaps", package: "ios-maps-sdk"),
                .product(name: "MapsUI", package: "realnative"),
            ],
            path: ".",
            sources: ["ios", "bindings/swift"],
            // UniFFI 0.32 async glue is not Swift 6 clean (ADR-0005).
            swiftSettings: [.swiftLanguageMode(.v5)]
        ),
    ]
)
