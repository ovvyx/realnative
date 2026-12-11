// Android side of a framework module (versioned with RealNative).
plugins {
    id("com.android.library")
    id("org.jetbrains.kotlin.plugin.compose")
}
android {
    namespace = "dev.realnative.nm.pdf"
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
    sourceSets.getByName("main").manifest.srcFile("android/AndroidManifest.xml")
}
dependencies {
    implementation(project(":realnative-logic"))
    implementation(platform("androidx.compose:compose-bom:2026.09.00"))
    implementation("androidx.compose.runtime:runtime")
    implementation("androidx.compose.ui:ui")
    implementation("androidx.compose.foundation:foundation")
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-android:1.11.0")
    // PDFium for Android 7+ (passwords, links, the outline and text search on every version).
    // Pinned: 1.0.32 is the last release whose pdfium loads on Android 7 (1.0.33 and every 2.x/3.x
    // need `strtof_l`, Android 8+). PdfiumViewer.kt's PdfLinks relies on this exact version.
    implementation("io.legere:pdfiumandroid:1.0.32")
}
