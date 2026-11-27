// Adapter: Review contract → Google Play In-App Review (`ReviewManager`). No logic.
package dev.realnative.nm.review

import android.app.Activity
import android.content.Context
import android.content.ContextWrapper
import android.content.pm.PackageManager
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.platform.LocalContext
import com.google.android.play.core.review.ReviewInfo
import com.google.android.play.core.review.ReviewManagerFactory
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.coroutines.withContext
import uniffi.review.Review
import uniffi.review.ReviewException
import kotlin.coroutines.resume

/** Factory used by the generated root composable (UI-scoped contract, ADR-0004). */
@Composable
fun rememberReview(): Review {
    val context = LocalContext.current
    val review = remember { PlayReview(context.applicationContext) }
    DisposableEffect(context) {
        review.activity = context.activity()
        onDispose { review.activity = null }
    }
    return review
}

private fun Context.activity(): Activity? {
    var c: Context? = this
    while (c is ContextWrapper) {
        if (c is Activity) return c
        c = c.baseContext
    }
    return null
}

class PlayReview internal constructor(private val context: Context) : Review {
    // Main thread only.
    internal var activity: Activity? = null
    private val manager = ReviewManagerFactory.create(context)

    override suspend fun isAvailable(): Boolean = try {
        context.packageManager.getPackageInfo("com.android.vending", 0)
        true
    } catch (e: PackageManager.NameNotFoundException) {
        false
    }

    override suspend fun requestReview(): Boolean {
        val info: ReviewInfo = suspendCancellableCoroutine { cont ->
            manager.requestReviewFlow().addOnCompleteListener { task ->
                if (!cont.isActive) return@addOnCompleteListener
                if (task.isSuccessful) cont.resume(task.result)
                else cont.resumeWith(Result.failure(ReviewException.Platform(task.exception?.message ?: "review flow unavailable")))
            }
        }
        return withContext(Dispatchers.Main) {
            val act = activity ?: return@withContext false
            suspendCancellableCoroutine { cont ->
                manager.launchReviewFlow(act, info).addOnCompleteListener { if (cont.isActive) cont.resume(true) }
            }
        }
    }
}
