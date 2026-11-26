// AGP is pinned to the newest version supported by the current stable Android Studio (ADR-0002).
plugins {
    id("com.android.application") version "9.4.1" apply false
    id("com.android.library") version "9.4.1" apply false
    id("org.jetbrains.kotlin.android") version "2.4.21" apply false   // pins KGP for AGP built-in Kotlin
    id("org.jetbrains.kotlin.plugin.compose") version "2.4.21" apply false
}
