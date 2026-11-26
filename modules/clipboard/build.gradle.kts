// Android side of the clipboard module (framework module, versioned with RealNative).
plugins { id("com.android.library") }
android {
    namespace = "dev.realnative.nm.clipboard"
    compileSdk = 37
    defaultConfig { minSdk = 24 }
}
extensions.configure<com.android.build.api.dsl.LibraryExtension> {
    // Adapters and the UniFFI bindings shipped with the module (`realnative dev module-bindings`).
    sourceSets.getByName("main").kotlin.srcDirs("android", "bindings/kotlin")
}
dependencies {
    implementation(project(":realnative-logic"))
}
