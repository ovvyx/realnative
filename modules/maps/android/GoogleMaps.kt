// Adapter: Maps contract → Google Maps for Compose. App logic's markers, circles and camera moves
// reach the `map_view` on screen through `MapsHub`; its taps and region changes go back as events.
// No logic: values in, events out.
package dev.realnative.nm.maps

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import com.google.android.gms.maps.CameraUpdateFactory
import com.google.android.gms.maps.model.BitmapDescriptorFactory
import com.google.android.gms.maps.model.LatLng
import com.google.android.gms.maps.model.LatLngBounds
import com.google.maps.android.compose.ComposeMapColorScheme
import com.google.maps.android.compose.GoogleMap
import com.google.maps.android.compose.MapProperties
import com.google.maps.android.compose.MapUiSettings
import com.google.maps.android.compose.MarkerState
import com.google.maps.android.compose.rememberCameraPositionState
import com.google.maps.android.compose.rememberUpdatedMarkerState
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.filter
import uniffi.maps.Circle as MapCircle
import uniffi.maps.Coordinate
import uniffi.maps.MapEvent
import uniffi.maps.Maps
import uniffi.maps.Marker as MapMarker
import uniffi.maps.Region
import uniffi.maps.MapOptions
import uniffi.maps.ScreenPoint
import uniffi.maps.MapsException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlin.coroutines.resume
import uniffi.maps.Camera
import uniffi.maps.EdgeInsets
import com.google.android.gms.maps.model.CameraPosition
import androidx.compose.ui.unit.dp
import uniffi.maps.MapType as RnMapType
import uniffi.maps.Polyline as MapPolyline
import uniffi.maps.Polygon as MapPolygon
import com.google.android.gms.maps.model.MapStyleOptions
import com.google.maps.android.compose.MapType

/** Factory used by the generated root composable (UI-scoped contract, ADR-0004). */
@Composable
fun rememberMaps(): Maps = remember { GoogleMapsAdapter() }

class GoogleMapsAdapter internal constructor() : Maps {
    override suspend fun nextEvent(): MapEvent = MapsHub.events.receive()
    override suspend fun setMarkers(map: String, markers: List<MapMarker>) { MapsHub.markers[map] = markers }
    override suspend fun setCircles(map: String, circles: List<MapCircle>) { MapsHub.circles[map] = circles }
    override suspend fun setPolylines(map: String, polylines: List<MapPolyline>) { MapsHub.polylines[map] = polylines }
    override suspend fun setPolygons(map: String, polygons: List<MapPolygon>) { MapsHub.polygons[map] = polygons }
    override suspend fun setOptions(map: String, options: MapOptions) { MapsHub.options[map] = options }
    override suspend fun moveTo(map: String, region: Region, animated: Boolean) = move(map, position(region), animated)
    override suspend fun moveCamera(map: String, camera: Camera, animated: Boolean) = move(map, position(camera), animated)

    override suspend fun pointFor(map: String, coordinate: Coordinate): ScreenPoint? = withContext(Dispatchers.Main) {
        val g = MapsHub.views[map] ?: return@withContext null
        val p = g.projection.toScreenLocation(LatLng(coordinate.latitude, coordinate.longitude))
        val d = MapsHub.density
        ScreenPoint((p.x / d).toDouble(), (p.y / d).toDouble())
    }

    override suspend fun coordinateFor(map: String, point: ScreenPoint): Coordinate? = withContext(Dispatchers.Main) {
        val g = MapsHub.views[map] ?: return@withContext null
        val d = MapsHub.density
        coordinate(g.projection.fromScreenLocation(android.graphics.Point((point.x * d).toInt(), (point.y * d).toInt())))
    }

    override suspend fun snapshot(map: String): String {
        val g = withContext(Dispatchers.Main) { MapsHub.views[map] } ?: throw MapsException.Platform("map $map is not on screen")
        val bitmap = suspendCancellableCoroutine<android.graphics.Bitmap?> { cont ->
            g.snapshot { cont.resume(it) }
        } ?: throw MapsException.Platform("no snapshot")
        return withContext(Dispatchers.IO) {
            val f = java.io.File(MapsHub.cacheDir ?: throw MapsException.Platform("no cache directory"), "map-${System.currentTimeMillis()}.png")
            f.outputStream().use { bitmap.compress(android.graphics.Bitmap.CompressFormat.PNG, 100, it) }
            f.absolutePath
        }
    }

    private suspend fun move(map: String, to: CameraPosition, animated: Boolean) {
        // Kept for a map not on screen yet: it starts there.
        MapsHub.starts[map] = to
        MapsHub.moves.emit(Move(map, to, animated))
    }
}

internal data class Move(val map: String, val to: CameraPosition, val animated: Boolean)

/** What app logic set for each map (by id), and the events of all maps. */
object MapsHub {
    internal val markers = mutableStateMapOf<String, List<MapMarker>>()
    internal val circles = mutableStateMapOf<String, List<MapCircle>>()
    internal val polylines = mutableStateMapOf<String, List<MapPolyline>>()
    internal val polygons = mutableStateMapOf<String, List<MapPolygon>>()
    internal val options = mutableStateMapOf<String, MapOptions>()
    internal val starts = mutableMapOf<String, CameraPosition>()
    /** The Google map of each `map_view` on screen (projection, snapshot). Main thread. */
    internal val views = mutableMapOf<String, com.google.android.gms.maps.GoogleMap>()
    internal var density = 1f
    internal var cacheDir: java.io.File? = null
    internal val moves = MutableSharedFlow<Move>(extraBufferCapacity = 8)
    internal val events = Channel<MapEvent>(Channel.UNLIMITED)
}

/**
 * The `map_view(id, shows_user_location)` on Android: a Google map, light or dark with the app.
 * Needs the app's Maps API key (`MAPS_API_KEY` manifest placeholder); without it the map stays empty.
 */
@OptIn(com.google.maps.android.compose.MapsComposeExperimentalApi::class)
@Composable
fun RNMap(id: String, showsUserLocation: Boolean, modifier: Modifier = Modifier, drawable: (String) -> Int = { 0 }) {
    val camera = rememberCameraPositionState()
    val loaded = remember { androidx.compose.runtime.mutableStateOf(false) }
    val context = androidx.compose.ui.platform.LocalContext.current
    MapsHub.density = density()
    MapsHub.cacheDir = context.cacheDir
    androidx.compose.runtime.DisposableEffect(id) { onDispose { MapsHub.views.remove(id) } }
    // Where app logic asked this map to be before it was shown.
    LaunchedEffect(id) {
        MapsHub.starts[id]?.let { camera.position = it }
    }
    LaunchedEffect(id) {
        MapsHub.moves.filter { it.map == id }.collect { m ->
            // CameraUpdateFactory works only once the map is loaded; until then the position is set.
            if (m.animated && loaded.value) camera.animate(CameraUpdateFactory.newCameraPosition(m.to), 350)
            else camera.position = m.to
        }
    }
    // The region once the camera settles (after a gesture or a move).
    LaunchedEffect(id) {
        snapshotFlow { camera.isMoving }.filter { !it }.collect {
            val b = camera.projection?.visibleRegion?.latLngBounds ?: return@collect
            val p = camera.position
            MapsHub.events.trySend(MapEvent.RegionChanged(id, region(b), Camera(coordinate(p.target), p.zoom.toDouble(), p.bearing.toDouble(), p.tilt.toDouble())))
        }
    }
    val markers = MapsHub.markers[id].orEmpty()
    val circles = MapsHub.circles[id].orEmpty()
    val polylines = MapsHub.polylines[id].orEmpty()
    val polygons = MapsHub.polygons[id].orEmpty()
    val o = MapsHub.options[id] ?: DEFAULT_OPTIONS
    Box(modifier) {
        GoogleMap(
            modifier = Modifier.matchParentSize(),
            cameraPositionState = camera,
            properties = MapProperties(
                isMyLocationEnabled = showsUserLocation,
                mapType = when (o.mapType) {
                    RnMapType.STANDARD -> MapType.NORMAL
                    RnMapType.SATELLITE -> MapType.SATELLITE
                    RnMapType.HYBRID -> MapType.HYBRID
                    RnMapType.TERRAIN -> MapType.TERRAIN
                },
                isTrafficEnabled = o.showsTraffic,
                isBuildingEnabled = o.showsBuildings,
                mapStyleOptions = if (o.showsPointsOfInterest) null else MapStyleOptions(NO_POI),
                minZoomPreference = o.minZoom?.toFloat() ?: 3f,
                maxZoomPreference = o.maxZoom?.toFloat() ?: 21f,
                latLngBoundsForCameraTarget = o.bounds?.let { bounds(it) },
            ),
            contentPadding = androidx.compose.foundation.layout.PaddingValues(
                start = o.padding.left.dp, top = o.padding.top.dp, end = o.padding.right.dp, bottom = o.padding.bottom.dp,
            ),
            uiSettings = MapUiSettings(
                compassEnabled = o.showsCompass,
                myLocationButtonEnabled = showsUserLocation && o.showsMyLocationButton,
                zoomControlsEnabled = false,
                mapToolbarEnabled = false,
                scrollGesturesEnabled = o.scrollEnabled,
                zoomGesturesEnabled = o.zoomEnabled,
                rotationGesturesEnabled = o.rotateEnabled,
                tiltGesturesEnabled = o.pitchEnabled,
            ),
            mapColorScheme = if (isSystemInDarkTheme()) ComposeMapColorScheme.DARK else ComposeMapColorScheme.LIGHT,
            onMapLoaded = { loaded.value = true },
            onMapClick = { MapsHub.events.trySend(MapEvent.Tapped(id, coordinate(it))) },
            onMapLongClick = { MapsHub.events.trySend(MapEvent.LongPressed(id, coordinate(it))) },
        ) {
            com.google.maps.android.compose.MapEffect(id) { g -> MapsHub.views[id] = g }
            for (m in markers) {
                androidx.compose.runtime.key(m.id) {
                    val at = LatLng(m.coordinate.latitude, m.coordinate.longitude)
                    // Its own state: a drag moves it, and app logic's coordinate moves it back.
                    val state = remember { MarkerState(at) }
                    LaunchedEffect(at) { if (!state.isDragging) state.position = at }
                    if (m.draggable) {
                        LaunchedEffect(Unit) {
                            snapshotFlow { state.isDragging }.filter { !it }.collect {
                                if (state.position != at) MapsHub.events.trySend(MapEvent.MarkerDragged(id, m.id, coordinate(state.position)))
                            }
                        }
                    }
                    val res = m.image?.let { drawable(it) } ?: 0
                    com.google.maps.android.compose.Marker(
                        state = state,
                        title = m.title.ifEmpty { null },
                        snippet = m.subtitle.ifEmpty { null },
                        icon = when {
                            res != 0 -> BitmapDescriptorFactory.fromResource(res)
                            m.color != null -> BitmapDescriptorFactory.defaultMarker(hue(m.color!!))
                            else -> null
                        },
                        anchor = androidx.compose.ui.geometry.Offset(m.anchorX.toFloat(), m.anchorY.toFloat()),
                        draggable = m.draggable,
                        rotation = m.rotation.toFloat(),
                        alpha = m.opacity.toFloat(),
                        zIndex = m.zIndex.toFloat(),
                        onClick = {
                            MapsHub.events.trySend(MapEvent.MarkerTapped(id, m.id))
                            false // the default: the info window opens and the camera centers it
                        },
                    )
                }
            }
            for (l in polylines) {
                androidx.compose.runtime.key(l.id) {
                    com.google.maps.android.compose.Polyline(
                        points = l.points.map { LatLng(it.latitude, it.longitude) },
                        color = Color(l.color.toInt()),
                        width = l.width.toFloat() * density(),
                        geodesic = l.geodesic,
                    )
                }
            }
            for (g in polygons) {
                androidx.compose.runtime.key(g.id) {
                    com.google.maps.android.compose.Polygon(
                        points = g.points.map { LatLng(it.latitude, it.longitude) },
                        strokeColor = Color(g.strokeColor.toInt()),
                        strokeWidth = g.strokeWidth.toFloat() * density(),
                        fillColor = Color(g.fillColor.toInt()),
                    )
                }
            }
            for (c in circles) {
                androidx.compose.runtime.key(c.id) {
                    com.google.maps.android.compose.Circle(
                        center = LatLng(c.center.latitude, c.center.longitude),
                        radius = c.radiusMeters,
                        strokeColor = Color(c.strokeColor.toInt()),
                        strokeWidth = c.strokeWidth.toFloat() * density(),
                        fillColor = Color(c.fillColor.toInt()),
                    )
                }
            }
        }
    }
}

@Composable
private fun density(): Float = androidx.compose.ui.platform.LocalDensity.current.density

private fun coordinate(p: LatLng) = Coordinate(p.latitude, p.longitude)

/**
 * The camera showing a region: its center, zoomed so the region's height fits (a zoom level shows
 * 180° / 2^zoom of latitude on a square map, about). A position, not a CameraUpdate: it can be set
 * before the map is loaded.
 */
private fun position(r: Region) = CameraPosition.fromLatLngZoom(
    LatLng(r.center.latitude, r.center.longitude),
    (kotlin.math.ln(180.0 / r.latitudeDelta.coerceAtLeast(1e-6)) / kotlin.math.ln(2.0)).toFloat().coerceIn(2f, 20f),
)

private fun position(c: Camera) = CameraPosition(
    LatLng(c.center.latitude, c.center.longitude), c.zoom.toFloat(), c.pitch.toFloat().coerceIn(0f, 90f), c.heading.toFloat(),
)

private fun bounds(r: Region) = LatLngBounds(
    LatLng(r.center.latitude - r.latitudeDelta / 2, r.center.longitude - r.longitudeDelta / 2),
    LatLng(r.center.latitude + r.latitudeDelta / 2, r.center.longitude + r.longitudeDelta / 2),
)

private fun region(b: LatLngBounds) = Region(
    Coordinate((b.northeast.latitude + b.southwest.latitude) / 2, (b.northeast.longitude + b.southwest.longitude) / 2),
    b.northeast.latitude - b.southwest.latitude,
    b.northeast.longitude - b.southwest.longitude,
)

/** A 0xRRGGBB color as the hue of Google's default pin. */
private fun hue(rgb: UInt): Float {
    val hsv = FloatArray(3)
    android.graphics.Color.colorToHSV(rgb.toInt() or 0xFF000000.toInt(), hsv)
    return hsv[0]
}

/** `MapOptions::default()` of the contract: until app logic sets options. */
private val DEFAULT_OPTIONS = MapOptions(
    mapType = RnMapType.STANDARD, showsTraffic = false, showsBuildings = true, showsPointsOfInterest = true,
    showsCompass = true, showsScale = false, showsMyLocationButton = false, scrollEnabled = true, zoomEnabled = true,
    rotateEnabled = true, pitchEnabled = true, minZoom = null, maxZoom = null, bounds = null,
    padding = EdgeInsets(0.0, 0.0, 0.0, 0.0),
)

/** A map style without points of interest (Google's style JSON). */
private const val NO_POI = """[{"featureType":"poi","stylers":[{"visibility":"off"}]},{"featureType":"transit","elementType":"labels.icon","stylers":[{"visibility":"off"}]}]"""
