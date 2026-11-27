// Adapter: Push contract → Firebase Cloud Messaging. Pushes that come while
// the app runs are shown here too (the system shows them only when it is in the background); a tap
// opens the app with the push's keys, read back as `Opened`. No logic.
package dev.realnative.nm.firebase_push

import android.Manifest
import android.app.Activity
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.ContextWrapper
import android.content.Intent
import android.content.pm.PackageManager
import android.content.res.Configuration
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.os.Build
import android.os.Bundle
import androidx.activity.ComponentActivity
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
import androidx.core.util.Consumer
import com.google.firebase.messaging.FirebaseMessaging
import com.google.firebase.messaging.FirebaseMessagingService
import com.google.firebase.messaging.RemoteMessage
import java.net.URL
import java.util.Locale
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.tasks.await
import kotlinx.coroutines.withContext
import uniffi.firebase_push.Push
import uniffi.firebase_push.PushEvent
import uniffi.firebase_push.PushException
import uniffi.firebase_push.PushMessage
import uniffi.firebase_push.PushPermission
import uniffi.firebase_push.PushToken
import uniffi.firebase_push.TokenKind

/** Factory used by the generated root composable (UI-scoped contract, ADR-0004). */
@Composable
fun rememberPush(): Push {
    val context = LocalContext.current
    val push = remember { FcmPush(context.applicationContext) }
    val launcher = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { push.onPermission(it) }
    DisposableEffect(context, launcher) {
        push.launcher = launcher
        val activity = context.activity()
        // The tap that started the app, then the ones that bring it back.
        activity?.intent?.let(PushCenter::openedFrom)
        val onIntent = Consumer<Intent> { PushCenter.openedFrom(it) }
        (activity as? ComponentActivity)?.addOnNewIntentListener(onIntent)
        PushCenter.listening = true
        onDispose {
            PushCenter.listening = false
            (activity as? ComponentActivity)?.removeOnNewIntentListener(onIntent)
            push.launcher = null
            push.onPermission(false)
        }
    }
    return push
}

private fun Context.activity(): Activity? {
    var c: Context? = this
    while (c is ContextWrapper) {
        if (c is Activity) return c
        c = c.baseContext
    }
    return null
}

/** What arrives outside the UI (the service, taps), for the adapter. */
internal object PushCenter {
    val events = Channel<PushEvent>(Channel.UNLIMITED)
    @Volatile var launchMessage: PushMessage? = null
    @Volatile var listening = false
    /** Keys of the push a notification shown here carries in its tap intent. */
    const val ID = "dev.realnative.firebase_push.id"
    const val TITLE = "dev.realnative.firebase_push.title"
    const val BODY = "dev.realnative.firebase_push.body"
    const val IMAGE = "dev.realnative.firebase_push.image"

    /** A tap: a notification shown by the system (its keys and `google.message_id`) or by this module. */
    fun openedFrom(intent: Intent) {
        val extras = intent.extras ?: return
        val id = extras.getString(ID) ?: extras.getString("google.message_id") ?: return
        val message = PushMessage(
            id = id,
            title = extras.getString(TITLE).orEmpty(),
            body = extras.getString(BODY).orEmpty(),
            imageUrl = extras.getString(IMAGE).orEmpty(),
            data = data(extras),
        )
        // Read once: the activity keeps its intent across recreation.
        listOf(ID, "google.message_id").forEach { intent.removeExtra(it) }
        if (listening && launchMessage == null) events.trySend(PushEvent.Opened(message)) else launchMessage = message
    }

    private fun data(extras: Bundle): Map<String, String> = extras.keySet()
        .filter { !it.startsWith("google.") && !it.startsWith("gcm.") && !it.startsWith("dev.realnative.") && it != "from" && it != "collapse_key" }
        .associateWith { extras.get(it)?.toString().orEmpty() }

    fun message(context: Context, m: RemoteMessage) = PushMessage(
        id = m.messageId.orEmpty(),
        title = m.notification?.title ?: m.notification?.titleLocalizationKey?.let { string(context, it) }
            ?: text(context, m.data, "title"),
        body = m.notification?.body ?: m.notification?.bodyLocalizationKey?.let { string(context, it) }
            ?: text(context, m.data, "body"),
        imageUrl = m.notification?.imageUrl?.toString() ?: m.data["image"] ?: m.data["imageUrl"].orEmpty(),
        data = m.data,
    )

    /**
     * The `title` / `body` of a data push: the app's string for the key in `title_loc_key`
     * (`titleLocKey`) if it has one, else the text itself.
     */
    private fun text(context: Context, data: Map<String, String>, field: String): String =
        (data["${field}_loc_key"] ?: data["${field}LocKey"])?.let { string(context, it) } ?: data[field].orEmpty()

    /** An app string resource in the language chosen in the app, else the device's. */
    private fun string(context: Context, key: String): String? {
        val res = context.resources
        val id = res.getIdentifier(key, "string", context.packageName).takeIf { it != 0 } ?: return null
        // The runtime keeps the chosen language here (`realnative_l10n::set_language`).
        val language = context.getSharedPreferences("realnative", Context.MODE_PRIVATE).getString("rn.language", null)
            ?: return res.getString(id)
        val config = Configuration(res.configuration).apply { setLocale(Locale.forLanguageTag(language)) }
        return context.createConfigurationContext(config).resources.getString(id)
    }
}

/** Pushes and token changes from Firebase Cloud Messaging. */
class PushService : FirebaseMessagingService() {
    override fun onNewToken(token: String) {
        PushCenter.events.trySend(PushEvent.TokenChanged(PushToken(token, TokenKind.FCM)))
    }

    /** While the app runs (or for data-only pushes): shown here when it has a title. */
    override fun onMessageReceived(m: RemoteMessage) {
        val message = PushCenter.message(this, m)
        if (PushCenter.listening) PushCenter.events.trySend(PushEvent.Received(message))
        if (message.title.isNotEmpty() || message.body.isNotEmpty()) show(this, message)
    }
}

private const val CHANNEL = "realnative_push"

private fun show(context: Context, m: PushMessage) {
    val manager = context.getSystemService(NotificationManager::class.java)
    if (Build.VERSION.SDK_INT >= 26 && manager.getNotificationChannel(CHANNEL) == null) {
        val name = context.applicationInfo.loadLabel(context.packageManager).toString()
        manager.createNotificationChannel(NotificationChannel(CHANNEL, name, NotificationManager.IMPORTANCE_DEFAULT))
    }
    val open = (context.packageManager.getLaunchIntentForPackage(context.packageName) ?: return).apply {
        flags = Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP
        putExtra(PushCenter.ID, m.id.ifEmpty { System.currentTimeMillis().toString() })
        putExtra(PushCenter.TITLE, m.title)
        putExtra(PushCenter.BODY, m.body)
        putExtra(PushCenter.IMAGE, m.imageUrl)
        m.data.forEach { (k, v) -> putExtra(k, v) }
    }
    val tap = PendingIntent.getActivity(
        context, m.id.hashCode(), open, PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
    )
    // The service runs this off the main thread: the picture can be fetched here.
    val picture = m.imageUrl.takeIf { it.isNotEmpty() }?.let { url ->
        runCatching { URL(url).openStream().use(BitmapFactory::decodeStream) }.getOrNull()
    }
    val n = NotificationCompat.Builder(context, CHANNEL)
        .setSmallIcon(context.applicationInfo.icon)
        .setContentTitle(m.title)
        .setContentText(m.body)
        .setStyle(
            if (picture != null) NotificationCompat.BigPictureStyle().bigPicture(picture).bigLargeIcon(null as Bitmap?)
            else NotificationCompat.BigTextStyle().bigText(m.body),
        )
        .apply { if (picture != null) setLargeIcon(picture) }
        .setAutoCancel(true)
        .setContentIntent(tap)
        .build()
    if (Build.VERSION.SDK_INT < 33 ||
        ContextCompat.checkSelfPermission(context, Manifest.permission.POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED
    ) {
        NotificationManagerCompat.from(context).notify(m.id.hashCode(), n)
    }
}

class FcmPush internal constructor(private val context: Context) : Push {
    // Main thread only.
    internal var launcher: ManagedActivityResultLauncher<String, Boolean>? = null
    private var pending: CompletableDeferred<Boolean>? = null

    internal fun onPermission(granted: Boolean) {
        val p = pending
        pending = null
        p?.complete(granted)
    }

    override suspend fun requestPermission(): PushPermission = withContext(Dispatchers.Main) {
        if (Build.VERSION.SDK_INT < 33 ||
            ContextCompat.checkSelfPermission(context, Manifest.permission.POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED
        ) {
            return@withContext permission()
        }
        val l = launcher ?: throw PushException.Platform("no visible UI to ask for permission")
        val result = CompletableDeferred<Boolean>()
        pending = result
        l.launch(Manifest.permission.POST_NOTIFICATIONS)
        if (result.await()) PushPermission.GRANTED else PushPermission.DENIED
    }

    override suspend fun permission(): PushPermission =
        if (NotificationManagerCompat.from(context).areNotificationsEnabled()) PushPermission.GRANTED else PushPermission.DENIED

    override suspend fun token(): PushToken = try {
        PushToken(FirebaseMessaging.getInstance().token.await(), TokenKind.FCM)
    } catch (e: Exception) {
        throw PushException.Unavailable(e.message ?: "no Firebase Cloud Messaging token")
    }

    override suspend fun deleteToken() {
        try {
            FirebaseMessaging.getInstance().deleteToken().await()
        } catch (e: Exception) {
            throw PushException.Platform(e.message ?: "deleting the token failed")
        }
    }

    override suspend fun openedMessage(): PushMessage? = PushCenter.launchMessage.also { PushCenter.launchMessage = null }

    override suspend fun nextEvent(): PushEvent = PushCenter.events.receive()

    override suspend fun setBadge(count: UInt) {
        if (count == 0u) NotificationManagerCompat.from(context).cancelAll()
    }

    override suspend fun subscribe(topic: String) {
        try {
            FirebaseMessaging.getInstance().subscribeToTopic(topic).await()
        } catch (e: Exception) {
            throw PushException.Platform(e.message ?: "subscribing failed")
        }
    }

    override suspend fun unsubscribe(topic: String) {
        try {
            FirebaseMessaging.getInstance().unsubscribeFromTopic(topic).await()
        } catch (e: Exception) {
            throw PushException.Platform(e.message ?: "unsubscribing failed")
        }
    }
}
