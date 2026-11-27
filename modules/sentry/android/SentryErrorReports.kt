// Adapter: ErrorReports contract → sentry-android. Creating it starts the SDK (crash reports, also
// native ones) and the reports of Rust panics. No logic.
package dev.realnative.nm.sentry

import android.content.Context
import io.sentry.Breadcrumb
import io.sentry.Sentry
import io.sentry.SentryEvent
import io.sentry.SentryLevel
import io.sentry.android.core.SentryAndroid
import io.sentry.android.core.SentryAndroidOptions
import io.sentry.protocol.Message
import io.sentry.protocol.SentryException
import io.sentry.protocol.User
import uniffi.sentry.ErrorReports
import uniffi.sentry.Level
import uniffi.sentry.reportPanics

/** Create once in `Application.onCreate`, before `RealNative.install`. */
class SentryErrorReports(
    context: Context,
    dsn: String,
    environment: String = "production",
    configure: (SentryAndroidOptions) -> Unit = {},
) : ErrorReports {
    init {
        SentryAndroid.init(context.applicationContext) { options ->
            options.dsn = dsn
            options.environment = environment
            configure(options)
        }
        reportPanics()
    }

    override fun captureError(kind: String, message: String) {
        val event = SentryEvent().apply {
            level = SentryLevel.ERROR
            exceptions = listOf(SentryException().apply { type = kind; value = message })
        }
        Sentry.captureEvent(event)
    }

    override fun captureMessage(message: String, level: Level) {
        Sentry.captureMessage(message, level(level))
    }

    override fun addBreadcrumb(category: String, message: String) {
        Sentry.addBreadcrumb(Breadcrumb(message).apply { this.category = category })
    }

    override fun setUser(id: String?) {
        Sentry.setUser(id?.let { User().apply { this.id = it } })
    }

    override fun setTag(key: String, value: String) {
        Sentry.setTag(key, value)
    }

    override fun capturePanic(message: String, backtrace: String) {
        val event = SentryEvent().apply {
            level = SentryLevel.FATAL
            this.message = Message().apply { formatted = message }
            exceptions = listOf(SentryException().apply { type = "panic"; value = message })
            setExtra("backtrace", backtrace)
        }
        Sentry.captureEvent(event)
        // The panic may end the process next: send what is queued now.
        Sentry.flush(2000)
    }

    private fun level(l: Level) = when (l) {
        Level.DEBUG -> SentryLevel.DEBUG
        Level.INFO -> SentryLevel.INFO
        Level.WARNING -> SentryLevel.WARNING
        Level.ERROR -> SentryLevel.ERROR
        Level.FATAL -> SentryLevel.FATAL
    }
}
