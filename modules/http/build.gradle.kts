// Android side of a framework module (versioned with RealNative).
plugins { id("com.android.library") }
android {
    namespace = "dev.realnative.nm.http"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
    }
}
extensions.configure<com.android.build.api.dsl.LibraryExtension> {
    // Adapters and the UniFFI bindings shipped with the module (`realnative dev module-bindings`).
    sourceSets.getByName("main").kotlin.srcDirs("android", "bindings/kotlin")
    sourceSets.getByName("androidTest").kotlin.srcDir("android-tests")
    sourceSets.getByName("androidTest").manifest.srcFile("android-tests/AndroidManifest.xml")
}
dependencies {
    implementation(project(":realnative-logic"))
    implementation("com.squareup.okhttp3:okhttp:5.5.1")
    androidTestImplementation("com.squareup.okhttp3:mockwebserver3:5.5.1")
    androidTestImplementation("androidx.test.ext:junit:1.3.0")
    androidTestImplementation("androidx.test:runner:1.7.0")
}
