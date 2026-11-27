// Adapter: Notifications contract → NotificationManager + AlarmManager (exact alarms when the app may
// schedule them, else as close as the system allows). Scheduled notifications are kept in the app's
// preferences, so repeating ones are armed again after each showing and after the device restarts.
// A tap opens the app (its deep link with a VIEW intent, if any) and is reported to app logic. No logic.
package dev.realnative.nm.notifications

import android.Manifest
import android.app.Activity
import android.app.AlarmManager
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.ContextWrapper
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.Color
import android.media.AudioAttributes
import android.media.RingtoneManager
import android.net.Uri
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
import java.util.Calendar
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.channels.Channel as Queue
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import uniffi.notifications.Channel
import uniffi.notifications.Importance
import uniffi.notifications.Notification
import uniffi.notifications.NotificationEvent
import uniffi.notifications.NotificationException
import uniffi.notifications.Notifications
import uniffi.notifications.PermissionRequest
import uniffi.notifications.PermissionStatus
import uniffi.notifications.Scheduled
import uniffi.notifications.Trigger
import uniffi.notifications.validateNotification

/** Factory used by the generated root composable (UI-scoped contract, ADR-0004). */
@Composable
fun rememberNotifications(): Notifications {
    val context = LocalContext.current
    val n = remember { SystemNotifications(context.applicationContext) }
    val launcher = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { n.onPermission(it) }
    DisposableEffect(context, launcher) {
        n.launcher = launcher
        val activity = context.activity()
        n.activity = activity
        // The tap that started the app, then the ones that bring it back.
        activity?.intent?.let(Events::openedFrom)
        val onIntent = Consumer<Intent> { Events.openedFrom(it) }
        (activity as? ComponentActivity)?.addOnNewIntentListener(onIntent)
        Events.listening = true
        onDispose {
            Events.listening = false
            (activity as? ComponentActivity)?.removeOnNewIntentListener(onIntent)
            n.launcher = null
            n.activity = null
            n.onPermission(false)
        }
    }
    return n
}

private fun Context.activity(): Activity? {
    var c: Context? = this
    while (c is ContextWrapper) {
        if (c is Activity) return c
        c = c.baseContext
    }
    return null
}

/** Shown and tapped notifications, for `next_event`; the tap that started the app. */
internal object Events {
    val queue = Queue<NotificationEvent>(Queue.UNLIMITED)
    @Volatile var launch: NotificationEvent? = null
    @Volatile var listening = false
    const val ID = "dev.realnative.notifications.id"
    const val DATA = "dev.realnative.notifications.data"

    fun openedFrom(intent: Intent) {
        val id = intent.getStringExtra(ID) ?: return
        val bundle = intent.getBundleExtra(DATA) ?: Bundle()
        val data = bundle.keySet().associateWith { bundle.getString(it).orEmpty() }
        // Read once: the activity keeps its intent across recreation.
        intent.removeExtra(ID)
        val e = NotificationEvent.Opened(id, data)
        if (listening && launch == null) queue.trySend(e) else launch = e
    }
}

class SystemNotifications internal constructor(private val context: Context) : Notifications {
    // Main thread only.
    internal var launcher: ManagedActivityResultLauncher<String, Boolean>? = null
    internal var activity: Activity? = null
    private var pendingAnswer: CompletableDeferred<Boolean>? = null

    internal fun onPermission(granted: Boolean) {
        val p = pendingAnswer
        pendingAnswer = null
        p?.complete(granted)
    }

    override suspend fun requestPermission(request: PermissionRequest): PermissionStatus = withContext(Dispatchers.Main) {
        if (Build.VERSION.SDK_INT < 33 || granted(context)) return@withContext permission()
        val l = launcher ?: throw NotificationException.Platform("no visible UI to ask for permission")
        val answer = CompletableDeferred<Boolean>()
        pendingAnswer = answer
        Store.prefs(context).edit().putBoolean(ASKED, true).apply()
        l.launch(Manifest.permission.POST_NOTIFICATIONS)
        answer.await()
        permission()
    }

    override suspend fun permission(): PermissionStatus = when {
        NotificationManagerCompat.from(context).areNotificationsEnabled() && granted(context) -> PermissionStatus.GRANTED
        Build.VERSION.SDK_INT >= 33 && !Store.prefs(context).getBoolean(ASKED, false) -> PermissionStatus.UNDETERMINED
        else -> PermissionStatus.DENIED
    }

    override suspend fun setChannel(channel: Channel) {
        if (Build.VERSION.SDK_INT < 26) return
        val c = NotificationChannel(channel.id, channel.name, importance(channel.importance)).apply {
            description = channel.description
            if (channel.vibration.isNotEmpty()) {
                enableVibration(true)
                vibrationPattern = channel.vibration.toLongArray()
            }
            if (!channel.sound) setSound(null, null)
            else setSound(
                RingtoneManager.getDefaultUri(RingtoneManager.TYPE_NOTIFICATION),
                AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_NOTIFICATION).build(),
            )
            channel.lightColor?.let {
                enableLights(true)
                lightColor = Color.parseColor(it)
            }
            lockscreenVisibility = if (channel.showOnLockScreen) android.app.Notification.VISIBILITY_PUBLIC
            else android.app.Notification.VISIBILITY_PRIVATE
        }
        context.getSystemService(NotificationManager::class.java).createNotificationChannel(c)
    }

    override suspend fun deleteChannel(id: String) {
        if (Build.VERSION.SDK_INT >= 26) context.getSystemService(NotificationManager::class.java).deleteNotificationChannel(id)
    }

    override suspend fun schedule(notification: Notification) {
        validateNotification(notification)
        if (notification.trigger is Trigger.Now ||
            (notification.trigger as? Trigger.After)?.let { it.seconds <= 0.0 && !it.repeats } == true
        ) {
            Alarms.cancel(context, notification.id)
            Store.remove(context, notification.id)
            show(context, notification)
            return
        }
        if (notification.trigger is Trigger.Date && (notification.trigger as Trigger.Date).epochMs <= System.currentTimeMillis()) {
            throw NotificationException.Invalid("${notification.id}: the date is in the past")
        }
        Store.put(context, notification)
        Alarms.arm(context, notification, System.currentTimeMillis())
    }

    override suspend fun cancel(id: String) {
        Alarms.cancel(context, id)
        Store.remove(context, id)
        NotificationManagerCompat.from(context).cancel(id, 0)
    }

    override suspend fun cancelAll() {
        Store.all(context).forEach { Alarms.cancel(context, it.id) }
        Store.clear(context)
    }

    override suspend fun pending(): List<Scheduled> =
        Store.all(context).map { Scheduled(it, Store.next(context, it.id)) }.sortedBy { it.notification.id }

    override suspend fun delivered(): List<String> =
        context.getSystemService(NotificationManager::class.java).activeNotifications.mapNotNull { it.tag }.sorted()

    override suspend fun dismiss(id: String?) {
        if (id != null) NotificationManagerCompat.from(context).cancel(id, 0)
        else NotificationManagerCompat.from(context).cancelAll()
    }

    /** Launchers show their own dot from the notifications shown. */
    override suspend fun setBadge(count: UInt) {}

    override suspend fun openedNotification(): NotificationEvent? = Events.launch.also { Events.launch = null }

    override suspend fun nextEvent(): NotificationEvent = Events.queue.receive()

    companion object {
        internal const val DEFAULT_CHANNEL = "default"
        private const val ASKED = "asked_permission"
    }
}

private fun granted(context: Context) = Build.VERSION.SDK_INT < 33 ||
    ContextCompat.checkSelfPermission(context, Manifest.permission.POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED

private fun importance(i: Importance) = when (i) {
    Importance.MIN -> NotificationManager.IMPORTANCE_MIN
    Importance.LOW -> NotificationManager.IMPORTANCE_LOW
    Importance.DEFAULT -> NotificationManager.IMPORTANCE_DEFAULT
    Importance.HIGH -> NotificationManager.IMPORTANCE_HIGH
    Importance.MAX -> NotificationManager.IMPORTANCE_MAX
}

/** Shows `n` now; reported to app logic while it listens. */
internal fun show(context: Context, n: Notification) {
    val manager = context.getSystemService(NotificationManager::class.java)
    val channel = n.channel ?: SystemNotifications.DEFAULT_CHANNEL
    if (Build.VERSION.SDK_INT >= 26 && manager.getNotificationChannel(channel) == null) {
        val name = context.applicationInfo.loadLabel(context.packageManager).toString()
        manager.createNotificationChannel(NotificationChannel(channel, name, NotificationManager.IMPORTANCE_DEFAULT))
    }
    val data = Bundle().apply { n.data.forEach { (k, v) -> putString(k, v) } }
    val open = (n.link?.let { Intent(Intent.ACTION_VIEW, Uri.parse(it)).setPackage(context.packageName) }
        ?: context.packageManager.getLaunchIntentForPackage(context.packageName))
        ?.apply {
            addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP)
            putExtra(Events.ID, n.id)
            putExtra(Events.DATA, data)
        }
    val tap = open?.let {
        PendingIntent.getActivity(context, n.id.hashCode(), it, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
    }
    val built = NotificationCompat.Builder(context, channel)
        .setSmallIcon(context.applicationInfo.icon.takeIf { it != 0 } ?: android.R.drawable.ic_dialog_info)
        .setContentTitle(n.title)
        .setContentText(n.body)
        .setStyle(NotificationCompat.BigTextStyle().bigText(n.body))
        .apply { if (n.subtitle.isNotEmpty()) setSubText(n.subtitle) }
        .apply { if (!n.sound) setSilent(true) }
        .setAutoCancel(true)
        .apply { if (tap != null) setContentIntent(tap) }
        .build()
    if (granted(context)) NotificationManagerCompat.from(context).notify(n.id, 0, built)
    if (Events.listening) Events.queue.trySend(NotificationEvent.Shown(n.id, n.data))
}

/** Alarms for scheduled notifications. */
internal object Alarms {
    private fun intent(context: Context, id: String) = PendingIntent.getBroadcast(
        context, id.hashCode(),
        Intent(context, AlarmReceiver::class.java).setAction(ACTION).putExtra(Events.ID, id),
        PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
    )

    /** Arms the next showing after `now`; `false` when there is none (a date that passed). */
    fun arm(context: Context, n: Notification, now: Long): Boolean {
        val at = next(n.trigger, now) ?: return false
        Store.setNext(context, n.id, at)
        val alarms = context.getSystemService(AlarmManager::class.java)
        val pi = intent(context, n.id)
        if (Build.VERSION.SDK_INT >= 31 && !alarms.canScheduleExactAlarms()) {
            alarms.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, pi)
        } else {
            alarms.setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, pi)
        }
        return true
    }

    fun cancel(context: Context, id: String) {
        context.getSystemService(AlarmManager::class.java).cancel(intent(context, id))
    }

    /** The next local time after `now` the trigger fires. */
    fun next(t: Trigger, now: Long): Long? {
        fun calendar(set: Calendar.() -> Unit, step: Int): Long {
            val c = Calendar.getInstance().apply {
                timeInMillis = now
                set(Calendar.SECOND, 0)
                set(Calendar.MILLISECOND, 0)
                set()
            }
            // Months without the day (31st) are skipped: the calendar would move it into the next month.
            var guard = 0
            while (c.timeInMillis <= now || !matches(t, c)) {
                c.add(step, 1)
                if (t is Trigger.Monthly || t is Trigger.Yearly) c.apply(set)
                if (++guard > 400) return Long.MAX_VALUE
            }
            return c.timeInMillis
        }
        return when (t) {
            is Trigger.Now -> now
            is Trigger.After -> now + (t.seconds * 1000).toLong()
            is Trigger.Date -> t.epochMs.takeIf { it > now }
            is Trigger.Daily -> calendar({ set(Calendar.HOUR_OF_DAY, t.hour.toInt()); set(Calendar.MINUTE, t.minute.toInt()) }, Calendar.DAY_OF_MONTH)
            is Trigger.Weekly -> calendar({ set(Calendar.HOUR_OF_DAY, t.hour.toInt()); set(Calendar.MINUTE, t.minute.toInt()) }, Calendar.DAY_OF_MONTH)
            is Trigger.Monthly -> calendar({
                set(Calendar.HOUR_OF_DAY, t.hour.toInt()); set(Calendar.MINUTE, t.minute.toInt())
                set(Calendar.DAY_OF_MONTH, minOf(t.day.toInt(), getActualMaximum(Calendar.DAY_OF_MONTH)))
            }, Calendar.MONTH)
            is Trigger.Yearly -> calendar({
                set(Calendar.DAY_OF_MONTH, 1); set(Calendar.MONTH, t.month.toInt() - 1)
                set(Calendar.HOUR_OF_DAY, t.hour.toInt()); set(Calendar.MINUTE, t.minute.toInt())
                set(Calendar.DAY_OF_MONTH, minOf(t.day.toInt(), getActualMaximum(Calendar.DAY_OF_MONTH)))
            }, Calendar.YEAR)
        }
    }

    private fun matches(t: Trigger, c: Calendar): Boolean = when (t) {
        // Calendar weekdays: 1 Sunday … 7 Saturday.
        is Trigger.Weekly -> c.get(Calendar.DAY_OF_WEEK) == t.weekday.toInt() % 7 + 1
        is Trigger.Monthly -> c.get(Calendar.DAY_OF_MONTH) == t.day.toInt()
        is Trigger.Yearly -> c.get(Calendar.DAY_OF_MONTH) == t.day.toInt() && c.get(Calendar.MONTH) == t.month.toInt() - 1
        else -> true
    }

    /** Arms every kept notification again (after a restart or a clock change); drops dates that passed. */
    fun armAll(context: Context) {
        val now = System.currentTimeMillis()
        Store.all(context).forEach { if (!arm(context, it, now)) Store.remove(context, it.id) }
    }

    const val ACTION = "dev.realnative.notifications.SHOW"
}

/** An alarm went off: show the notification, arm the next showing of a repeating one. */
class AlarmReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val id = intent.getStringExtra(Events.ID) ?: return
        val n = Store.get(context, id) ?: return
        show(context, n)
        val repeats = when (val t = n.trigger) {
            is Trigger.After -> t.repeats
            is Trigger.Daily, is Trigger.Weekly, is Trigger.Monthly, is Trigger.Yearly -> true
            else -> false
        }
        if (!repeats || !Alarms.arm(context, n, System.currentTimeMillis())) Store.remove(context, id)
    }
}

/** Alarms do not survive a restart of the device or a change of its clock: armed again here. */
class RearmReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        Alarms.armAll(context)
    }
}

/** Scheduled notifications, as JSON in the app's preferences. */
internal object Store {
    fun prefs(context: Context) = context.getSharedPreferences("realnative.notifications", Context.MODE_PRIVATE)
    private const val N = "n:"
    private const val NEXT = "next:"

    fun put(context: Context, n: Notification) = prefs(context).edit().putString(N + n.id, encode(n).toString()).apply()
    fun get(context: Context, id: String) = prefs(context).getString(N + id, null)?.let { decode(JSONObject(it)) }
    fun remove(context: Context, id: String) = prefs(context).edit().remove(N + id).remove(NEXT + id).apply()
    fun all(context: Context) = prefs(context).all.filterKeys { it.startsWith(N) }.values
        .mapNotNull { (it as? String)?.let { s -> runCatching { decode(JSONObject(s)) }.getOrNull() } }
    fun clear(context: Context) = prefs(context).edit().apply {
        prefs(context).all.keys.filter { it.startsWith(N) || it.startsWith(NEXT) }.forEach(::remove)
    }.apply()
    fun setNext(context: Context, id: String, at: Long) = prefs(context).edit().putLong(NEXT + id, at).apply()
    fun next(context: Context, id: String): Long? = prefs(context).getLong(NEXT + id, -1).takeIf { it >= 0 }

    private fun encode(n: Notification) = JSONObject().apply {
        put("id", n.id); put("title", n.title); put("subtitle", n.subtitle); put("body", n.body)
        put("data", JSONObject(n.data as Map<*, *>)); put("sound", n.sound)
        n.link?.let { put("link", it) }
        n.badge?.let { put("badge", it.toLong()) }
        n.channel?.let { put("channel", it) }
        put("trigger", when (val t = n.trigger) {
            is Trigger.Now -> JSONArray(listOf("now"))
            is Trigger.After -> JSONArray(listOf("after", t.seconds, t.repeats))
            is Trigger.Date -> JSONArray(listOf("date", t.epochMs))
            is Trigger.Daily -> JSONArray(listOf("daily", t.hour.toInt(), t.minute.toInt()))
            is Trigger.Weekly -> JSONArray(listOf("weekly", t.weekday.toInt(), t.hour.toInt(), t.minute.toInt()))
            is Trigger.Monthly -> JSONArray(listOf("monthly", t.day.toInt(), t.hour.toInt(), t.minute.toInt()))
            is Trigger.Yearly -> JSONArray(listOf("yearly", t.month.toInt(), t.day.toInt(), t.hour.toInt(), t.minute.toInt()))
        })
    }

    private fun decode(o: JSONObject): Notification {
        val t = o.getJSONArray("trigger")
        fun u(i: Int) = t.getInt(i).toUByte()
        val trigger = when (t.getString(0)) {
            "after" -> Trigger.After(t.getDouble(1), t.getBoolean(2))
            "date" -> Trigger.Date(t.getLong(1))
            "daily" -> Trigger.Daily(u(1), u(2))
            "weekly" -> Trigger.Weekly(u(1), u(2), u(3))
            "monthly" -> Trigger.Monthly(u(1), u(2), u(3))
            "yearly" -> Trigger.Yearly(u(1), u(2), u(3), u(4))
            else -> Trigger.Now
        }
        val data = o.optJSONObject("data")?.let { d -> d.keys().asSequence().associateWith { d.getString(it) } } ?: emptyMap()
        return Notification(
            id = o.getString("id"),
            title = o.optString("title"),
            subtitle = o.optString("subtitle"),
            body = o.optString("body"),
            trigger = trigger,
            data = data,
            link = if (o.has("link")) o.getString("link") else null,
            sound = o.optBoolean("sound", true),
            badge = if (o.has("badge")) o.getLong("badge").toUInt() else null,
            channel = if (o.has("channel")) o.getString("channel") else null,
        )
    }
}
