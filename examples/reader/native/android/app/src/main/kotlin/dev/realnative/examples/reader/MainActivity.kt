// User-owned host app (created once by `realnative new`). Add SDK setup here as in any Android app.
package dev.realnative.examples.reader

import android.app.Application
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import dev.realnative.examples.reader.ui.Platform
import dev.realnative.nm.storage.AndroidAppPaths
import dev.realnative.nm.storage.KeystoreSecureStorage
import dev.realnative.examples.reader.ui.RealNative
import dev.realnative.examples.reader.ui.RealNativeRoot

class App : Application() {
    override fun onCreate() {
        super.onCreate()
        // Adapters for platform contracts are passed here once per process (ADR-0004).
        RealNative.install(Platform(appPaths = AndroidAppPaths(this), secureStorage = KeystoreSecureStorage(this)))
    }
}

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        // Debug builds can open a screen directly: `realnative run android --screen <name>`.
        val screen = if (BuildConfig.DEBUG) intent.getStringExtra("rn-screen") else null
        setContent { RealNativeRoot(screen) }
    }
}
