package dev.realnative.examples.places.ui

import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import dev.realnative.nm.maps.RNMap
import dev.realnative.runtime.rnFillOffer

/** `map_view(id, provider, shows_user_location)` of the `maps` module: Google Maps whatever the provider. */
@Composable
fun MapViewView(id: String, provider: String, showsUserLocation: Boolean, modifier: Modifier) {
    // Marker images by name: the app's drawables (`assets/images`), mapped by the generated `rnAsset`.
    RNMap(id, showsUserLocation, modifier.rnFillOffer(width = true, height = true).fillMaxSize()) { rnAsset(it) }
}
