// Adapter: Notifications contract → UNUserNotificationCenter. No logic. A tap on a notification
// opens its deep link through the system, which delivers it to the app's `onOpenURL`.
import UIKit
import UserNotifications

/// Factory used by the generated root view (UI-scoped contract, ADR-0004).
@MainActor public func makeNotifications() -> any Notifications { SystemNotifications.shared }

public final class SystemNotifications: NSObject, Notifications, UNUserNotificationCenterDelegate, @unchecked Sendable {
    public static let shared = SystemNotifications()

    override init() {
        super.init()
        // Set at once: a tap that launched the app is delivered to the delegate.
        UNUserNotificationCenter.current().delegate = self
    }

    public func requestPermission() async throws -> Bool {
        do {
            return try await UNUserNotificationCenter.current().requestAuthorization(options: [.alert, .sound, .badge])
        } catch {
            throw NotificationError.Platform(detail: error.localizedDescription)
        }
    }

    public func schedule(notification n: NotificationsUI.Notification) async throws {
        let content = UNMutableNotificationContent()
        content.title = n.title
        content.body = n.body
        content.sound = .default
        if let link = n.link { content.userInfo = ["link": link] }
        // A time trigger needs more than 0 s; "now" is a nil trigger.
        let trigger = n.delaySeconds > 0 ? UNTimeIntervalNotificationTrigger(timeInterval: n.delaySeconds, repeats: false) : nil
        do {
            try await UNUserNotificationCenter.current().add(UNNotificationRequest(identifier: n.id, content: content, trigger: trigger))
        } catch {
            throw NotificationError.Platform(detail: error.localizedDescription)
        }
    }

    public func cancel(id: String) async throws {
        let c = UNUserNotificationCenter.current()
        c.removePendingNotificationRequests(withIdentifiers: [id])
        c.removeDeliveredNotifications(withIdentifiers: [id])
    }

    public func pending() async throws -> [String] {
        await UNUserNotificationCenter.current().pendingNotificationRequests().map(\.identifier).sorted()
    }

    // Shown while the app is open too (as a banner).
    public func userNotificationCenter(_ center: UNUserNotificationCenter, willPresent notification: UNNotification) async -> UNNotificationPresentationOptions {
        [.banner, .sound, .list]
    }

    public func userNotificationCenter(_ center: UNUserNotificationCenter, didReceive response: UNNotificationResponse) async {
        guard let link = response.notification.request.content.userInfo["link"] as? String, let url = URL(string: link) else { return }
        await MainActor.run { UIApplication.shared.open(url) }
    }
}
