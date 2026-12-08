import java.util.Properties

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.plugin.compose")
}
android {
    namespace = "dev.realnative.examples.documents"
    compileSdk = 37
    defaultConfig {
        applicationId = "dev.realnative.examples.documents"
        minSdk = 24
        targetSdk = 36
        versionCode = 1
        versionName = "0.1"
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
        // The Google Maps key of the `maps` module: `MAPS_API_KEY=..` in native/android/maps.properties
        // (git-ignored, never committed). Without it the app builds and maps show no tiles.
        val maps = Properties()
        rootDir.resolve("maps.properties").takeIf { it.isFile }?.reader()?.use { maps.load(it) }
        manifestPlaceholders["MAPS_API_KEY"] = maps.getProperty("MAPS_API_KEY", "")
    }
    buildFeatures {
        compose = true
        buildConfig = true
    }
    buildTypes {
        release {
            // R8 makes the app several times smaller and starts it faster. The rules for the Rust
            // bindings come with the generated logic module.
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"))
            // Signed with the debug key so `realnative run android --release` installs right away.
            // Before publishing, sign with your own key (see "Release builds" in the docs).
            signingConfig = signingConfigs.getByName("debug")
        }
    }
}
dependencies {
    implementation(project(":realnative-ui"))
    implementation("androidx.activity:activity-compose:1.13.0")
    androidTestImplementation(platform("androidx.compose:compose-bom:2026.09.00"))
    androidTestImplementation("androidx.compose.ui:ui-test-junit4")
    debugImplementation("androidx.compose.ui:ui-test-manifest")
    androidTestImplementation("androidx.test.ext:junit:1.3.0")
    androidTestImplementation("androidx.test:runner:1.7.0")
    androidTestImplementation("androidx.compose.ui:ui-test-junit4-accessibility")
}
