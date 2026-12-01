plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.plugin.compose")
}
android {
    namespace = "dev.realnative.examples.shop"
    compileSdk = 37
    defaultConfig {
        applicationId = "dev.realnative.examples.shop"
        minSdk = 24
        targetSdk = 36
        versionCode = 1
        versionName = "0.1"
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
    }
    buildFeatures {
        compose = true
        buildConfig = true
    }
    // A demo app: release builds are signed with the debug key so they install on any device or
    // emulator (a store app configures its own signing here).
    buildTypes {
        release {
            signingConfig = signingConfigs.getByName("debug")
            // R8: smaller and faster to start (Compose especially); the rules for the Rust bindings
            // come with the generated logic module.
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"))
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
