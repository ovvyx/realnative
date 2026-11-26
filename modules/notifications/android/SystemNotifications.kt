// Adapter: Notifications contract → NotificationManager (+ WorkManager for delays). No logic.
// A tap opens the notification's deep link with a VIEW intent to this app (its singleTask activity
// handles it like any link).
package dev.realnative.nm.notifications

import android.Manifest
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import androidx.activity.compose.ManagedActivityResultLauncher
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.platform.LocalContext
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import androidx.core.content.ContextCompat
import androidx.work.Data
import androidx.work.ExistingWorkPolicy
import androidx.work.OneTimeWorkRequestBuilder
import androidx.work.WorkInfo
import androidx.work.WorkManager
import androidx.work.Worker
import androidx.work.WorkerParameters
import java.util.concurrent.TimeUnit
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import uniffi.notifications.Notification
import uniffi.notifications.NotificationException
import uniffi.notifications.Notifications

/** Factory used by the generated root composable (UI-scoped contract, ADR-0004). */
@Composable
fun rememberNotifications(): Notifications {
    val context = LocalContext.current.applicationContext
    val n = remember { SystemNotifications(context) }
    val launcher = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { n.onPermission(it) }
    DisposableEffect(n, launcher) {
        n.launcher = launcher
        onDispose { n.launcher = null; n.onPermission(false) }
    }
    return n
}

class SystemNotifications internal constructor(private val context: Context) : Notifications {
    internal var launcher: ManagedActivityResultLauncher<String, Boolean>? = null
    private var pending: CompletableDeferred<Boolean>? = null

    override suspend fun requestPermission(): Boolean = withContext(Dispatchers.Main) {
        if (Build.VERSION.SDK_INT < 33 ||
            ContextCompat.checkSelfPermission(context, Manifest.permission.POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED
        ) {
            return@withContext NotificationManagerCompat.from(context).areNotificationsEnabled()
        }
        val l = launcher ?: throw NotificationException.Platform("no visible UI to ask for permission")
        val result = CompletableDeferred<Boolean>()
        pending = result
        l.launch(Manifest.permission.POST_NOTIFICATIONS)
        result.await()
    }

    internal fun onPermission(granted: Boolean) {
        val p = pending
        pending = null
        p?.complete(granted)
    }

    override suspend fun schedule(notification: Notification) {
        val data = Data.Builder()
            .putString("id", notification.id)
            .putString("title", notification.title)
            .putString("body", notification.body)
            .putString("link", notification.link)
            .build()
        val request = OneTimeWorkRequestBuilder<ShowNotificationWorker>()
            .setInitialDelay((notification.delaySeconds * 1000).toLong().coerceAtLeast(0), TimeUnit.MILLISECONDS)
            .setInputData(data)
            .addTag(TAG)
            .addTag("$TAG:${notification.id}")
            .build()
        WorkManager.getInstance(context).enqueueUniqueWork(work(notification.id), ExistingWorkPolicy.REPLACE, request)
    }

    override suspend fun cancel(id: String) {
        WorkManager.getInstance(context).cancelUniqueWork(work(id))
        NotificationManagerCompat.from(context).cancel(id, 0)
    }

    override suspend fun pending(): List<String> = withContext(Dispatchers.IO) {
        WorkManager.getInstance(context).getWorkInfosByTag(TAG).get()
            .filter { it.state == WorkInfo.State.ENQUEUED || it.state == WorkInfo.State.RUNNING }
            .mapNotNull { info -> info.tags.firstOrNull { it.startsWith("$TAG:") }?.removePrefix("$TAG:") }
            .sorted()
    }

    companion object {
        internal const val TAG = "realnative-notification"
        internal const val CHANNEL = "default"
        private fun work(id: String) = "$TAG:$id"
    }
}

/** Shows one notification (at its time, also after the app was closed). */
class ShowNotificationWorker(context: Context, params: WorkerParameters) : Worker(context, params) {
    override fun doWork(): Result {
        show(applicationContext, inputData.getString("id") ?: return Result.failure(),
            inputData.getString("title") ?: "", inputData.getString("body") ?: "", inputData.getString("link"))
        return Result.success()
    }
}

internal fun show(context: Context, id: String, title: String, body: String, link: String?) {
    val manager = context.getSystemService(NotificationManager::class.java)
    if (Build.VERSION.SDK_INT >= 26 && manager.getNotificationChannel(SystemNotifications.CHANNEL) == null) {
        manager.createNotificationChannel(NotificationChannel(SystemNotifications.CHANNEL, "Notifications", NotificationManager.IMPORTANCE_DEFAULT))
    }
    val open = link?.let { Intent(Intent.ACTION_VIEW, Uri.parse(it)).setPackage(context.packageName) }
        ?: context.packageManager.getLaunchIntentForPackage(context.packageName)
    val tap = open?.let {
        PendingIntent.getActivity(context, id.hashCode(), it.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK), PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
    }
    val n = NotificationCompat.Builder(context, SystemNotifications.CHANNEL)
        .setSmallIcon(context.applicationInfo.icon.takeIf { it != 0 } ?: android.R.drawable.ic_dialog_info)
        .setContentTitle(title)
        .setContentText(body)
        .setAutoCancel(true)
        .apply { if (tap != null) setContentIntent(tap) }
        .build()
    if (Build.VERSION.SDK_INT < 33 ||
        ContextCompat.checkSelfPermission(context, Manifest.permission.POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED
    ) {
        NotificationManagerCompat.from(context).notify(id, 0, n)
    }
}
