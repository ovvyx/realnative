// Adapter: SystemFormat contract → Foundation formatters with the user's settings. No logic.
import Foundation

public final class FoundationSystemFormat: SystemFormat, @unchecked Sendable {
    public init() {}

    /// The system's format locale with only the language replaced, so the region's formats and the
    /// user's overrides (24-hour time, first weekday, number separators) stay.
    private func locale(_ language: String) -> Locale {
        let current = Locale.autoupdatingCurrent
        guard !language.isEmpty else { return current }
        let wanted = Locale.Language(identifier: language)
        if wanted.languageCode == current.language.languageCode { return current }
        var c = Locale.Components(locale: current)
        c.languageComponents = Locale.Language.Components(language: wanted)
        // The app's language names no region: keep the device's.
        if c.languageComponents.region == nil { c.languageComponents.region = current.language.region }
        return Locale(components: c)
    }

    private func style(_ s: Style) -> DateFormatter.Style {
        switch s {
        case .none: .none
        case .short: .short
        case .medium: .medium
        case .long: .long
        case .full: .full
        }
    }

    public func dateTime(epochMs: Int64, timeZone: String, date: Style, time: Style, language: String) -> String {
        let f = DateFormatter()
        f.locale = locale(language)
        f.timeZone = TimeZone(identifier: timeZone) ?? .current
        f.dateStyle = style(date)
        f.timeStyle = style(time)
        return f.string(from: Date(timeIntervalSince1970: Double(epochMs) / 1000))
    }

    public func relative(value: Int64, unit: TimeUnit, language: String) -> String {
        let f = RelativeDateTimeFormatter()
        f.locale = locale(language)
        f.dateTimeStyle = .named
        f.unitsStyle = .full
        let n = Int(value)
        var c = DateComponents()
        switch unit {
        case .second: c.second = n
        case .minute: c.minute = n
        case .hour: c.hour = n
        case .day: c.day = n
        case .week: c.weekOfMonth = n
        case .month: c.month = n
        case .year: c.year = n
        }
        return f.localizedString(from: c)
    }

    public func decimal(value: Double, fractionDigits: UInt8, language: String) -> String {
        let f = NumberFormatter()
        f.locale = locale(language)
        f.numberStyle = .decimal
        f.minimumFractionDigits = Int(fractionDigits)
        f.maximumFractionDigits = Int(fractionDigits)
        f.roundingMode = .halfUp
        return f.string(from: NSNumber(value: value)) ?? String(value)
    }

    public func uses24HourClock() -> Bool {
        let pattern = DateFormatter.dateFormat(fromTemplate: "j", options: 0, locale: .autoupdatingCurrent) ?? ""
        return !pattern.contains("a")
    }

    public func timeZone() -> String { TimeZone.current.identifier }

    public func locale() -> String { Locale.autoupdatingCurrent.identifier(.bcp47) }
}
