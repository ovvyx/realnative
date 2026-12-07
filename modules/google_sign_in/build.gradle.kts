// Android side of a framework module (versioned with RealNative).
plugins {
    id("com.android.library")
    id("org.jetbrains.kotlin.plugin.compose")
}
android {
    namespace = "dev.realnative.nm.google_sign_in"
    compileSdk = 37
    defaultConfig { minSdk = 24 }
    buildFeatures { compose = true }
}
extensions.configure<com.android.build.api.dsl.LibraryExtension> {
    // Adapters and the UniFFI bindings shipped with the module (`realnative dev module-bindings`).
    sourceSets.getByName("main").kotlin.srcDirs("android", "bindings/kotlin")
}
dependencies {
    implementation(project(":realnative-logic"))
    implementation(platform("androidx.compose:compose-bom:2026.09.00"))
    implementation("androidx.compose.runtime:runtime")
    implementation("androidx.compose.ui:ui")
    // Credential Manager lists androidx.biometric as a dependency but none of its classes (nor those
    // of credentials-play-services-auth or googleid) use it; it would only bring USE_BIOMETRIC and
    // USE_FINGERPRINT into every app with Google sign-in. Apps that use biometrics add the
    // biometrics module, which has its own androidx.biometric.
    implementation("androidx.credentials:credentials:1.6.0") { exclude(group = "androidx.biometric") }
    implementation("androidx.credentials:credentials-play-services-auth:1.6.0") { exclude(group = "androidx.biometric") }
    implementation("com.google.android.libraries.identity.googleid:googleid:1.2.1") { exclude(group = "androidx.biometric") }
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-android:1.11.0")
}
