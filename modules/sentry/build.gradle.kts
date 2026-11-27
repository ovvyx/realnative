// Android side of the sentry module (framework module, versioned with RealNative).
plugins { id("com.android.library") }
android {
    namespace = "dev.realnative.nm.sentry"
    compileSdk = 37
    defaultConfig { minSdk = 24 }
}
extensions.configure<com.android.build.api.dsl.LibraryExtension> {
    // Adapters and the UniFFI bindings shipped with the module (`realnative dev module-bindings`).
    sourceSets.getByName("main").kotlin.srcDirs("android", "bindings/kotlin")
    sourceSets.getByName("main").manifest.srcFile("android/AndroidManifest.xml")
}
dependencies {
    implementation(project(":realnative-logic"))
    // With the NDK part: crashes in native code (Rust) are reported too.
    api("io.sentry:sentry-android:8.64.0")
}
