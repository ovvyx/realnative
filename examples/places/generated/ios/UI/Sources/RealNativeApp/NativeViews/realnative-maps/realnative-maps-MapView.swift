import MapsUI
import SwiftUI

/// `map_view(id, provider, shows_user_location)` of the `maps` module: the whole size offered.
struct MapViewView: View {
    let id: String
    let provider: String
    let showsUserLocation: Bool

    var body: some View {
        // Marker images by name: the app's pictures (`assets/images`), in this generated package.
        RNMap(id: id, provider: provider, showsUserLocation: showsUserLocation) { UIImage(named: $0, in: .module, with: nil) }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
    }
}
