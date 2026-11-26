// RealNative runtime for Android: FlexLayout, text model, built-in controls, bundled fonts.
// Included into apps by the generated realnative-settings.gradle.kts as :realnative-runtime.
plugins {
    id("com.android.library")
    id("org.jetbrains.kotlin.plugin.compose")
}
android {
    namespace = "dev.realnative.runtime"
    compileSdk = 37
    defaultConfig { minSdk = 24 }
    buildFeatures { compose = true }
    testOptions {
        unitTests.all {
            it.systemProperty("rn.flexCases", file("../conformance/flex-cases.json").absolutePath)
            it.systemProperty("rn.hitCases", file("../conformance/hit-cases.json").absolutePath)
            it.systemProperty("rn.snapCases", file("../conformance/snap-cases.json").absolutePath)
        }
    }
}
extensions.configure<com.android.build.api.dsl.LibraryExtension> {
    sourceSets.getByName("main").kotlin.srcDir("src")
    sourceSets.getByName("main").manifest.srcFile("AndroidManifest.xml")
    // One copy of the fonts for both platforms: the Swift package's Resources/font directory.
    sourceSets.getByName("main").res.srcDir("../RealNativeRuntime/Sources/RealNativeRuntime/Resources")
    sourceSets.getByName("test").kotlin.srcDir("test")
}
dependencies {
    api(platform("androidx.compose:compose-bom:2026.09.00"))
    api("androidx.compose.ui:ui")
    api("androidx.compose.foundation:foundation")
    // Pull to refresh: Material's indicator (the Android system look).
    implementation("androidx.compose.material3:material3")
    implementation("androidx.core:core:1.19.1")
    implementation("androidx.activity:activity:1.13.0") // enableEdgeToEdge (same version as the app template)
    // Navigation (ADR-0013): Navigation 3 back stacks; one ViewModelStore per screen on the stack.
    api("androidx.navigation3:navigation3-ui:1.2.1")
    api("androidx.lifecycle:lifecycle-viewmodel-navigation3:2.11.0")
    // Remote images: Coil 2 (Android-only, androidx Compose; memory + disk cache, OkHttp). Coil 3 pulls
    // Compose Multiplatform artifacts that break consistent resolution of the androidTest classpath.
    implementation("io.coil-kt:coil-compose:2.7.0")
    // Coil's profileinstaller asks for 1.1.0; androidx.test asks for 1.2.0 (app and test APKs must agree).
    implementation("androidx.concurrent:concurrent-futures:1.2.0")
    testImplementation("junit:junit:4.13.2")
    testImplementation("org.json:json:20250517")
}
