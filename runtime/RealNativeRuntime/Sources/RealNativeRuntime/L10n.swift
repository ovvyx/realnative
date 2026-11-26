import SwiftUI
import UIKit

/// UI strings of the current locale (Locon, `locon`): loaded from app logic in one FFI
/// call at start and after the language changes; views read them with a dictionary lookup.
@MainActor @Observable
public final class RNStrings {
    public static let shared = RNStrings()
    public private(set) var locale = "en"
    public private(set) var rtl = false
    public private(set) var revision: UInt64 = 0
    @ObservationIgnored private var table: [String: String] = [:]
    /// Changes with the table, so views reading strings re-render.
    private var version = 0

    public func set(locale: String, rtl: Bool, revision: UInt64, strings: [String: String]) {
        self.locale = locale
        self.rtl = rtl
        self.revision = revision
        table = strings
        version += 1
    }

    /// The language the user chose in the app (`realnative_l10n::set_language`), kept across launches;
    /// `nil` follows the device.
    public nonisolated static var savedLanguage: String? {
        get { UserDefaults.standard.string(forKey: "rn.language") }
        set {
            if let newValue { UserDefaults.standard.set(newValue, forKey: "rn.language") }
            else { UserDefaults.standard.removeObject(forKey: "rn.language") }
        }
    }

    /// The string of a key (`realnative generate` resolved phrases to keys).
    public func t(_ key: String) -> String {
        _ = version
        return table[key] ?? key
    }
}

/// The color scheme the app chose: system, light or dark, kept across
/// launches. Set by `ui.set_color_scheme(..)`; applied to every window, so system alerts, sheets and
/// dynamic colors follow it.
@MainActor @Observable
public final class RNAppearance {
    public static let shared = RNAppearance()
    public static let system = 0, light = 1, dark = 2

    public private(set) var scheme = UserDefaults.standard.integer(forKey: "rn.colorScheme")

    public func set(_ value: Int) {
        scheme = value
        UserDefaults.standard.set(value, forKey: "rn.colorScheme")
        apply()
    }

    /// Pushes the choice to the windows (at start and after a change).
    public func apply() {
        let style: UIUserInterfaceStyle = scheme == Self.light ? .light : scheme == Self.dark ? .dark : .unspecified
        for scene in UIApplication.shared.connectedScenes {
            for window in (scene as? UIWindowScene)?.windows ?? [] { window.overrideUserInterfaceStyle = style }
        }
    }
}

extension View {
    /// Writing direction and locale of the app's current language; the app's color scheme.
    public func rnLocale() -> some View {
        let s = RNStrings.shared
        return self
            .onAppear { RNAppearance.shared.apply() }
            .tint(RNColor.primary)
            .environment(\.layoutDirection, s.rtl ? .rightToLeft : .leftToRight)
            .environment(\.locale, Locale(identifier: s.locale))
    }
}
