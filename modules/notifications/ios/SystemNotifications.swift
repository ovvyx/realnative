// Adapter: Notifications contract → UNUserNotificationCenter. No logic. A tap reports the
// notification to app logic and opens its deep link through the system (`onOpenURL`).
import UIKit
import UserNotifications

/// Factory used by the generated root view (UI-scoped contract, ADR-0004).
@MainActor public func makeNotifications() -> any Notifications { SystemNotifications.shared }

public final class SystemNotifications: NSObject, Notifications, UNUserNotificationCenterDelegate, @unchecked Sendable {
    public static let shared = SystemNotifications()

    /// The delegate that was there before (a push module): it gets the notifications that are not ours.
    private weak var previous: UNUserNotificationCenterDelegate?
    private let events = EventQueue()
    /// Keys in `userInfo`: the data app logic passed, the link, the notification as scheduled.
    private static let dataKey = "dev.realnative.notifications.data"
    private static let linkKey = "link"
    private static let encodedKey = "dev.realnative.notifications.notification"

    override init() {
        super.init()
        // Set at once: a tap that launched the app is delivered to the delegate.
        let center = UNUserNotificationCenter.current()
        if center.delegate !== self { previous = center.delegate }
        center.delegate = self
    }

    // MARK: Permission

    public func requestPermission(request: PermissionRequest) async throws -> PermissionStatus {
        var options: UNAuthorizationOptions = []
        if request.alert { options.insert(.alert) }
        if request.sound { options.insert(.sound) }
        if request.badge { options.insert(.badge) }
        if request.provisional { options.insert(.provisional) }
        do {
            _ = try await UNUserNotificationCenter.current().requestAuthorization(options: options)
        } catch {
            throw NotificationError.Platform(detail: error.localizedDescription)
        }
        return try await permission()
    }

    public func permission() async throws -> PermissionStatus {
        switch await UNUserNotificationCenter.current().notificationSettings().authorizationStatus {
        case .authorized, .ephemeral: .granted
        case .provisional: .provisional
        case .denied: .denied
        default: .undetermined
        }
    }

    // MARK: Channels (Android only)

    public func setChannel(channel: Channel) async throws {}
    public func deleteChannel(id: String) async throws {}

    // MARK: Scheduling

    public func schedule(notification n: Notification) async throws {
        try validateNotification(n: n)
        let content = UNMutableNotificationContent()
        content.title = n.title
        content.subtitle = n.subtitle
        content.body = n.body
        if n.sound { content.sound = .default }
        if let badge = n.badge { content.badge = NSNumber(value: badge) }
        var info: [String: Any] = [Self.dataKey: n.data, Self.encodedKey: Self.encode(n)]
        if let link = n.link { info[Self.linkKey] = link }
        content.userInfo = info
        let request = UNNotificationRequest(identifier: n.id, content: content, trigger: try Self.trigger(n.trigger))
        do {
            try await UNUserNotificationCenter.current().add(request)
        } catch {
            throw NotificationError.Platform(detail: error.localizedDescription)
        }
    }

    private static func trigger(_ t: Trigger) throws -> UNNotificationTrigger? {
        func at(_ c: (inout DateComponents) -> Void, repeats: Bool) -> UNCalendarNotificationTrigger {
            var d = DateComponents()
            c(&d)
            return UNCalendarNotificationTrigger(dateMatching: d, repeats: repeats)
        }
        switch t {
        case .now:
            return nil
        case .after(let seconds, let repeats):
            // A time trigger needs more than 0 s; "now" is a nil trigger.
            return seconds > 0 ? UNTimeIntervalNotificationTrigger(timeInterval: seconds, repeats: repeats) : nil
        case .date(let ms):
            let date = Date(timeIntervalSince1970: Double(ms) / 1000)
            guard date > Date() else { throw NotificationError.Invalid(detail: "the date is in the past") }
            let parts = Calendar.current.dateComponents([.year, .month, .day, .hour, .minute, .second], from: date)
            return UNCalendarNotificationTrigger(dateMatching: parts, repeats: false)
        case .daily(let hour, let minute):
            return at({ $0.hour = Int(hour); $0.minute = Int(minute) }, repeats: true)
        case .weekly(let weekday, let hour, let minute):
            // Calendar weekdays: 1 Sunday … 7 Saturday.
            return at({ $0.weekday = Int(weekday) % 7 + 1; $0.hour = Int(hour); $0.minute = Int(minute) }, repeats: true)
        case .monthly(let day, let hour, let minute):
            return at({ $0.day = Int(day); $0.hour = Int(hour); $0.minute = Int(minute) }, repeats: true)
        case .yearly(let month, let day, let hour, let minute):
            return at({ $0.month = Int(month); $0.day = Int(day); $0.hour = Int(hour); $0.minute = Int(minute) }, repeats: true)
        }
    }

    public func cancel(id: String) async throws {
        let c = UNUserNotificationCenter.current()
        c.removePendingNotificationRequests(withIdentifiers: [id])
        c.removeDeliveredNotifications(withIdentifiers: [id])
    }

    public func cancelAll() async throws {
        // Only ours: a push module's notifications stay.
        let c = UNUserNotificationCenter.current()
        let ids = await c.pendingNotificationRequests().filter { $0.content.userInfo[Self.encodedKey] != nil }.map(\.identifier)
        c.removePendingNotificationRequests(withIdentifiers: ids)
    }

    public func pending() async throws -> [Scheduled] {
        await UNUserNotificationCenter.current().pendingNotificationRequests()
            .compactMap { r -> Scheduled? in
                guard let n = Self.decode(r.content.userInfo[Self.encodedKey]) else { return nil }
                let next: Date? = switch r.trigger {
                case let t as UNCalendarNotificationTrigger: t.nextTriggerDate()
                case let t as UNTimeIntervalNotificationTrigger: t.nextTriggerDate()
                default: nil
                }
                return Scheduled(notification: n, nextMs: next.map { Int64($0.timeIntervalSince1970 * 1000) })
            }
            .sorted { $0.notification.id < $1.notification.id }
    }

    public func delivered() async throws -> [String] {
        await UNUserNotificationCenter.current().deliveredNotifications().map(\.request.identifier).sorted()
    }

    public func dismiss(id: String?) async throws {
        let c = UNUserNotificationCenter.current()
        if let id { c.removeDeliveredNotifications(withIdentifiers: [id]) } else { c.removeAllDeliveredNotifications() }
    }

    public func setBadge(count: UInt32) async throws {
        do {
            try await UNUserNotificationCenter.current().setBadgeCount(Int(count))
        } catch {
            throw NotificationError.Platform(detail: error.localizedDescription)
        }
    }

    // MARK: Events

    public func openedNotification() async throws -> NotificationEvent? { events.takeLaunch() }

    public func nextEvent() async throws -> NotificationEvent { try await events.next() }

    /// Scheduled here: not a remote push, and not a push a push module showed itself.
    private static func ours(_ n: UNNotification) -> Bool {
        !(n.request.trigger is UNPushNotificationTrigger) && n.request.content.userInfo["dev.realnative.push.local"] == nil
    }

    private static func data(_ n: UNNotification) -> [String: String] {
        n.request.content.userInfo[dataKey] as? [String: String] ?? [:]
    }

    // Shown while the app is open too (as a banner).
    public func userNotificationCenter(_ center: UNUserNotificationCenter, willPresent notification: UNNotification) async -> UNNotificationPresentationOptions {
        if !Self.ours(notification), let previous,
           previous.responds(to: #selector(UNUserNotificationCenterDelegate.userNotificationCenter(_:willPresent:withCompletionHandler:))) {
            return await withCheckedContinuation { done in
                previous.userNotificationCenter?(center, willPresent: notification) { done.resume(returning: $0) }
            }
        }
        events.post(.shown(id: notification.request.identifier, data: Self.data(notification)), launch: false)
        return [.banner, .sound, .list]
    }

    public func userNotificationCenter(_ center: UNUserNotificationCenter, didReceive response: UNNotificationResponse) async {
        if !Self.ours(response.notification), let previous {
            if previous.responds(to: #selector(UNUserNotificationCenterDelegate.userNotificationCenter(_:didReceive:withCompletionHandler:))) {
                await withCheckedContinuation { done in
                    previous.userNotificationCenter?(center, didReceive: response) { done.resume() }
                }
            }
            return
        }
        let n = response.notification
        events.post(.opened(id: n.request.identifier, data: Self.data(n)), launch: true)
        guard let link = n.request.content.userInfo[Self.linkKey] as? String, let url = URL(string: link) else { return }
        await MainActor.run { UIApplication.shared.open(url) }
    }

    // MARK: The notification kept in `userInfo` (for `pending`)

    private static func encode(_ n: Notification) -> [String: Any] {
        var o: [String: Any] = ["id": n.id, "title": n.title, "subtitle": n.subtitle, "body": n.body, "data": n.data, "sound": n.sound]
        if let link = n.link { o["link"] = link }
        if let badge = n.badge { o["badge"] = Int(badge) }
        if let channel = n.channel { o["channel"] = channel }
        switch n.trigger {
        case .now: o["trigger"] = ["now"]
        case .after(let s, let r): o["trigger"] = ["after", s, r]
        case .date(let ms): o["trigger"] = ["date", ms]
        case .daily(let h, let m): o["trigger"] = ["daily", Int(h), Int(m)]
        case .weekly(let w, let h, let m): o["trigger"] = ["weekly", Int(w), Int(h), Int(m)]
        case .monthly(let d, let h, let m): o["trigger"] = ["monthly", Int(d), Int(h), Int(m)]
        case .yearly(let mo, let d, let h, let m): o["trigger"] = ["yearly", Int(mo), Int(d), Int(h), Int(m)]
        }
        return o
    }

    private static func decode(_ value: Any?) -> Notification? {
        guard let o = value as? [String: Any], let id = o["id"] as? String, let t = o["trigger"] as? [Any],
              let kind = t.first as? String else { return nil }
        func u(_ i: Int) -> UInt8 { UInt8((t[i] as? Int) ?? 0) }
        let trigger: Trigger
        switch kind {
        case "after": trigger = .after(seconds: t[1] as? Double ?? 0, repeats: t[2] as? Bool ?? false)
        case "date": trigger = .date(epochMs: (t[1] as? Int64) ?? Int64((t[1] as? Int) ?? 0))
        case "daily": trigger = .daily(hour: u(1), minute: u(2))
        case "weekly": trigger = .weekly(weekday: u(1), hour: u(2), minute: u(3))
        case "monthly": trigger = .monthly(day: u(1), hour: u(2), minute: u(3))
        case "yearly": trigger = .yearly(month: u(1), day: u(2), hour: u(3), minute: u(4))
        default: trigger = .now
        }
        return Notification(
            id: id,
            title: o["title"] as? String ?? "",
            subtitle: o["subtitle"] as? String ?? "",
            body: o["body"] as? String ?? "",
            trigger: trigger,
            data: o["data"] as? [String: String] ?? [:],
            link: o["link"] as? String,
            sound: o["sound"] as? Bool ?? true,
            badge: (o["badge"] as? Int).map(UInt32.init),
            channel: o["channel"] as? String
        )
    }
}

/// Events for `next_event`, and the tap that started the app (kept until asked, before anyone listens).
final class EventQueue: @unchecked Sendable {
    private let lock = NSLock()
    private var queue: [NotificationEvent] = []
    private var waiting: CheckedContinuation<NotificationEvent, Error>?
    private var launch: NotificationEvent?
    private var listening = false

    func post(_ e: NotificationEvent, launch isTap: Bool) {
        let cont: CheckedContinuation<NotificationEvent, Error>? = lock.withLock {
            if isTap && !listening && launch == nil {
                launch = e
                return nil
            }
            if let w = waiting {
                waiting = nil
                return w
            }
            queue.append(e)
            return nil
        }
        cont?.resume(returning: e)
    }

    func takeLaunch() -> NotificationEvent? {
        lock.withLock { defer { launch = nil }; return launch }
    }

    func next() async throws -> NotificationEvent {
        try await withCheckedThrowingContinuation { cont in
            enum Taken { case event(NotificationEvent), busy, wait }
            let taken: Taken = lock.withLock {
                listening = true
                if !queue.isEmpty { return .event(queue.removeFirst()) }
                if waiting != nil { return .busy }
                waiting = cont
                return .wait
            }
            switch taken {
            case .event(let e): cont.resume(returning: e)
            case .busy: cont.resume(throwing: NotificationError.Platform(detail: "next_event is already waiting"))
            case .wait: break
            }
        }
    }
}
