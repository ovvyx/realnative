// Adapter: Location contract → the system LocationManager (LocationManagerCompat) and Geocoder. No
// Google Play services. No logic: the permission, positions and addresses as the system gives them.
package dev.realnative.nm.location

import android.Manifest
import android.annotation.SuppressLint
import android.content.Context
import android.content.pm.PackageManager
import android.location.Geocoder
import android.location.LocationListener
import android.location.LocationManager
import android.os.Build
import android.os.CancellationSignal
import android.os.Looper
import androidx.activity.compose.ManagedActivityResultLauncher
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts.RequestMultiplePermissions
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.platform.LocalContext
import androidx.core.content.ContextCompat
import androidx.core.location.LocationManagerCompat
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull
import uniffi.location.Accuracy
import uniffi.location.Address
import uniffi.location.Coordinate
import uniffi.location.Location
import uniffi.location.LocationException
import uniffi.location.LocationPermission
import uniffi.location.Position
import kotlin.coroutines.resume
import android.location.Address as AndroidAddress
import android.location.Location as AndroidLocation

/** Factory used by the generated root composable (UI-scoped contract, ADR-0004). */
@Composable
fun rememberLocation(): Location {
    val context = LocalContext.current.applicationContext
    val location = remember { SystemLocation(context) }
    val launcher = rememberLauncherForActivityResult(RequestMultiplePermissions()) { location.onPermission() }
    DisposableEffect(location, launcher) {
        location.launcher = launcher
        onDispose {
            location.launcher = null
            location.onPermission()
        }
    }
    return location
}

class SystemLocation internal constructor(private val context: Context) : Location {
    private val manager = context.getSystemService(Context.LOCATION_SERVICE) as LocationManager
    // Main thread only.
    internal var launcher: ManagedActivityResultLauncher<Array<String>, Map<String, Boolean>>? = null
    private var pending: CompletableDeferred<Unit>? = null
    /** Set once the app asked: a refusal after that is final (no prompt again). */
    private val prefs = context.getSharedPreferences("realnative.location", Context.MODE_PRIVATE)
    private var updates: Channel<Position>? = null
    private var listener: LocationListener? = null

    private fun granted(p: String) = ContextCompat.checkSelfPermission(context, p) == PackageManager.PERMISSION_GRANTED

    private fun state(): LocationPermission = when {
        // Background location is not part of the module yet: granted is while in use.
        granted(Manifest.permission.ACCESS_FINE_LOCATION) || granted(Manifest.permission.ACCESS_COARSE_LOCATION) ->
            LocationPermission.WHILE_IN_USE
        prefs.getBoolean("asked", false) -> LocationPermission.DENIED
        else -> LocationPermission.NOT_DETERMINED
    }

    override suspend fun permission(): LocationPermission = state()

    override suspend fun requestPermission(): LocationPermission = withContext(Dispatchers.Main) {
        if (state() != LocationPermission.NOT_DETERMINED) return@withContext state()
        val l = launcher ?: throw LocationException.Platform("no visible UI to ask for the location")
        val answer = pending ?: CompletableDeferred<Unit>().also {
            pending = it
            l.launch(arrayOf(Manifest.permission.ACCESS_FINE_LOCATION, Manifest.permission.ACCESS_COARSE_LOCATION))
        }
        answer.await()
        prefs.edit().putBoolean("asked", true).apply()
        state()
    }

    internal fun onPermission() {
        pending?.complete(Unit)
        pending = null
    }

    override suspend fun servicesEnabled(): Boolean = LocationManagerCompat.isLocationEnabled(manager)

    private fun checkAllowed() {
        if (state() !in listOf(LocationPermission.WHILE_IN_USE, LocationPermission.ALWAYS)) throw LocationException.NotAllowed()
        if (!LocationManagerCompat.isLocationEnabled(manager)) throw LocationException.ServicesOff()
    }

    /** The providers to use for an accuracy, the best first, among those that are on. */
    private fun providers(accuracy: Accuracy): List<String> {
        val fine = granted(Manifest.permission.ACCESS_FINE_LOCATION)
        val wanted = when (accuracy) {
            Accuracy.HIGH -> listOf(LocationManager.GPS_PROVIDER, LocationManager.NETWORK_PROVIDER)
            Accuracy.BALANCED -> listOf(LocationManager.NETWORK_PROVIDER, LocationManager.GPS_PROVIDER)
            Accuracy.LOW -> listOf(LocationManager.NETWORK_PROVIDER, LocationManager.PASSIVE_PROVIDER)
        }
        return wanted.filter { (fine || it != LocationManager.GPS_PROVIDER) && runCatching { manager.isProviderEnabled(it) }.getOrDefault(false) }
    }

    @SuppressLint("MissingPermission") // checked in checkAllowed
    override suspend fun currentPosition(accuracy: Accuracy, timeoutMs: UInt): Position {
        checkAllowed()
        val provider = providers(accuracy).firstOrNull() ?: throw LocationException.Unavailable()
        val fix = withTimeoutOrNull(timeoutMs.toLong()) {
            suspendCancellableCoroutine<AndroidLocation?> { cont ->
                val cancel = CancellationSignal()
                cont.invokeOnCancellation { cancel.cancel() }
                LocationManagerCompat.getCurrentLocation(manager, provider, cancel, ContextCompat.getMainExecutor(context)) { cont.resume(it) }
            }
        }
        return position(fix ?: throw LocationException.Unavailable())
    }

    @SuppressLint("MissingPermission")
    override suspend fun lastKnownPosition(maxAgeMs: UInt): Position? {
        if (state() !in listOf(LocationPermission.WHILE_IN_USE, LocationPermission.ALWAYS)) throw LocationException.NotAllowed()
        val newest = manager.getProviders(true)
            .mapNotNull { runCatching { manager.getLastKnownLocation(it) }.getOrNull() }
            .maxByOrNull { it.time }
            ?: return null
        val age = System.currentTimeMillis() - newest.time
        return if (age <= maxAgeMs.toLong()) position(newest) else null
    }

    @SuppressLint("MissingPermission")
    override suspend fun startUpdates(accuracy: Accuracy, distanceMeters: Double) = withContext(Dispatchers.Main) {
        checkAllowed()
        stopUpdates()
        val channel = Channel<Position>(Channel.CONFLATED)
        val l = LocationListener { channel.trySend(position(it)) }
        val interval = if (accuracy == Accuracy.HIGH) 1000L else 5000L
        for (p in providers(accuracy)) {
            manager.requestLocationUpdates(p, interval, distanceMeters.toFloat(), l, Looper.getMainLooper())
        }
        updates = channel
        listener = l
    }

    override suspend fun nextUpdate(): Position {
        val channel = updates ?: throw LocationException.Unavailable()
        return channel.receiveCatching().getOrNull() ?: throw LocationException.Unavailable()
    }

    override suspend fun stopUpdates() = withContext(Dispatchers.Main) {
        listener?.let { manager.removeUpdates(it) }
        listener = null
        updates?.close()
        updates = null
    }

    override suspend fun reverseGeocode(coordinate: Coordinate): List<Address> = geocoder { g, done ->
        if (Build.VERSION.SDK_INT >= 33) {
            g.getFromLocation(coordinate.latitude, coordinate.longitude, 5, object : Geocoder.GeocodeListener {
                override fun onGeocode(addresses: MutableList<AndroidAddress>) = done(addresses)
                override fun onError(message: String?) = done(null)
            })
        } else {
            @Suppress("DEPRECATION")
            done(runCatching { g.getFromLocation(coordinate.latitude, coordinate.longitude, 5) }.getOrNull())
        }
    }

    override suspend fun geocode(query: String): List<Address> = geocoder { g, done ->
        if (Build.VERSION.SDK_INT >= 33) {
            g.getFromLocationName(query, 5, object : Geocoder.GeocodeListener {
                override fun onGeocode(addresses: MutableList<AndroidAddress>) = done(addresses)
                override fun onError(message: String?) = done(null)
            })
        } else {
            @Suppress("DEPRECATION")
            done(runCatching { g.getFromLocationName(query, 5) }.getOrNull())
        }
    }

    /** Runs a geocoder lookup off the main thread; `null` from it is a failure. */
    private suspend fun geocoder(lookup: (Geocoder, (List<AndroidAddress>?) -> Unit) -> Unit): List<Address> {
        if (!Geocoder.isPresent()) throw LocationException.Platform("no geocoder on this device")
        val found = withContext(Dispatchers.IO) {
            suspendCancellableCoroutine<List<AndroidAddress>?> { cont -> lookup(Geocoder(context)) { if (cont.isActive) cont.resume(it) } }
        } ?: throw LocationException.Platform("geocoding failed")
        return found.map(::address)
    }

    private fun position(l: AndroidLocation) = Position(
        coordinate = Coordinate(l.latitude, l.longitude),
        accuracyMeters = if (l.hasAccuracy()) l.accuracy.toDouble() else 0.0,
        altitudeMeters = if (l.hasAltitude()) l.altitude else null,
        speed = if (l.hasSpeed()) l.speed.toDouble() else null,
        course = if (l.hasBearing()) l.bearing.toDouble() else null,
        timestampMs = l.time,
    )

    private fun address(a: AndroidAddress) = Address(
        name = a.featureName ?: "",
        street = a.thoroughfare ?: "",
        houseNumber = a.subThoroughfare ?: "",
        postalCode = a.postalCode ?: "",
        city = a.locality ?: "",
        region = a.adminArea ?: "",
        country = a.countryName ?: "",
        countryCode = a.countryCode ?: "",
        coordinate = Coordinate(if (a.hasLatitude()) a.latitude else 0.0, if (a.hasLongitude()) a.longitude else 0.0),
    )
}
