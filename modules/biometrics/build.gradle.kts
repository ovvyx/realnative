// Android side of a framework module (versioned with RealNative).
plugins {
    id("com.android.library")
    id("org.jetbrains.kotlin.plugin.compose")
}
android {
    namespace = "dev.realnative.nm.biometrics"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
    }
    buildFeatures { compose = true }
}
extensions.configure<com.android.build.api.dsl.LibraryExtension> {
    // Adapters and the UniFFI bindings shipped with the module (`realnative dev module-bindings`).
    sourceSets.getByName("main").kotlin.srcDirs("android", "bindings/kotlin")
    sourceSets.getByName("androidTest").kotlin.srcDir("android-tests")
}
dependencies {
    implementation(project(":realnative-logic"))
    implementation(platform("androidx.compose:compose-bom:2026.09.00"))
    implementation("androidx.compose.runtime:runtime")
    implementation("androidx.compose.ui:ui")
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-android:1.11.0")
    // BiometricPrompt from a ComponentActivity (1.4.0+), with the Compose launcher.
    implementation("androidx.biometric:biometric:1.4.0")
    implementation("androidx.biometric:biometric-compose:1.4.0")
    androidTestImplementation("androidx.test.ext:junit:1.3.0")
    androidTestImplementation("androidx.test:runner:1.7.0")
}
