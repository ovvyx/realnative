// Adapter: Push contract → Firebase Cloud Messaging (`Messaging`: FCM tokens from the APNs token),
// `UNUserNotificationCenter` for showing and taps. No logic.
import FirebaseCore
import FirebaseMessaging
import UIKit
import UserNotifications

/// Factory used by the generated root view (UI-scoped contract, ADR-0004).
@MainActor public func makePush() -> any Push { FirebasePush() }

/// The app delegate part of push: Firebase set up at launch (`GoogleService-Info.plist` in the app),
/// the FCM token, pushes shown while the app runs, taps (also the one that starts the app). The host
/// app adopts it once: `@UIApplicationDelegateAdaptor(RNFirebasePushAppDelegate.self) private var push`
/// in its `App`.
public final class RNFirebasePushAppDelegate: NSObject, UIApplicationDelegate, UNUserNotificationCenterDelegate, MessagingDelegate {
    public func application(
        _ application: UIApplication,
        didFinishLaunchingWithOptions launchOptions: [UIApplication.LaunchOptionsKey: Any]? = nil
    ) -> Bool {
        if FirebaseApp.app() == nil { FirebaseApp.configure() }
        Messaging.messaging().delegate = self
        // Before launch ends: the tap that started the app is delivered to this delegate.
        UNUserNotificationCenter.current().delegate = self
        return true
    }

    public func application(_ application: UIApplication, didRegisterForRemoteNotificationsWithDeviceToken deviceToken: Data) {
        // FCM maps it to its own token (`messaging(_:didReceiveRegistrationToken:)`).
        Messaging.messaging().apnsToken = deviceToken
        PushCenter.shared.apnsRegistered()
    }

    public func messaging(_ messaging: Messaging, didReceiveRegistrationToken fcmToken: String?) {
        if let fcmToken { PushCenter.shared.registered(token: fcmToken) }
    }

    public func application(_ application: UIApplication, didFailToRegisterForRemoteNotificationsWithError error: Error) {
        PushCenter.shared.failed(error.localizedDescription)
    }

    /// Data-only (`content-available`) pushes while the app runs or wakes in the background. The
    /// completion-handler form: the payload stays on the main actor where it arrives.
    public func application(
        _ application: UIApplication,
        didReceiveRemoteNotification userInfo: [AnyHashable: Any],
        fetchCompletionHandler completionHandler: @escaping (UIBackgroundFetchResult) -> Void
    ) {
        Messaging.messaging().appDidReceiveMessage(userInfo)
        let message = PushCenter.message(userInfo, id: "", title: "", body: "")
        PushCenter.shared.post(.received(message: message))
        // A data push with a text (or a text key) is shown here, as on Android: the system shows only
        // pushes with an alert.
        guard (userInfo["aps"] as? [String: Any])?["alert"] == nil, !(message.title.isEmpty && message.body.isEmpty) else {
            completionHandler(.newData)
            return
        }
        Task {
            await PushCenter.show(message)
            completionHandler(.newData)
        }
    }

    public nonisolated func userNotificationCenter(
        _ center: UNUserNotificationCenter,
        willPresent notification: UNNotification
    ) async -> UNNotificationPresentationOptions {
        // A data push shown by `show` was reported when it came; local notifications are not pushes.
        if notification.request.trigger is UNPushNotificationTrigger {
            PushCenter.shared.post(.received(message: PushCenter.message(notification)))
        }
        return [.banner, .list, .sound]
    }

    public nonisolated func userNotificationCenter(
        _ center: UNUserNotificationCenter,
        didReceive response: UNNotificationResponse,
        withCompletionHandler completionHandler: @escaping () -> Void
    ) {
        // UIKit's tap completion must run on main. The async delegate bridge completes on its
        // executor, so use the callback form and control where it is called explicitly.
        Task { @MainActor in
            defer { completionHandler() }
            let n = response.notification
            // A local notification with a deep link (the `notifications` module): open the link.
            if !(n.request.trigger is UNPushNotificationTrigger), n.request.content.userInfo[PushCenter.local] == nil {
                if let link = n.request.content.userInfo["link"] as? String, let url = URL(string: link) {
                    UIApplication.shared.open(url)
                }
                return
            }
            PushCenter.shared.opened(PushCenter.message(n))
        }
    }
}

/// What the app delegate learned, for the adapter: the token, events, the tap that started the app.
final class PushCenter: @unchecked Sendable {
    static let shared = PushCenter()
    private let lock = NSLock()
    private var token: String?
    private var tokenWaiters: [UUID: CheckedContinuation<String, Error>] = [:]
    private var apnsReady = false
    private var apnsWaiters: [UUID: CheckedContinuation<Void, Error>] = [:]
    private var events: [PushEvent] = []
    private var waiting: CheckedContinuation<PushEvent, Error>?
    private var launchMessage: PushMessage?
    /// Any adapter has asked for events: taps go to them, not to `launchMessage`.
    private var listening = false

    /// Install the waiter before starting registration: its delegate may reply immediately.
    @MainActor func registerForRemoteNotifications() async throws {
        try await withCheckedThrowingContinuation { (cont: CheckedContinuation<Void, Error>) in
            let id = UUID()
            let ready = lock.withLock {
                if apnsReady { return true }
                apnsWaiters[id] = cont
                return false
            }
            if ready {
                cont.resume()
            } else {
                UIApplication.shared.registerForRemoteNotifications()
                Task { try? await Task.sleep(for: Self.timeout); self.apnsTimedOut(id) }
            }
        }
    }

    func apnsRegistered() {
        let waiters = lock.withLock {
            apnsReady = true
            defer { apnsWaiters = [:] }
            return Array(apnsWaiters.values)
        }
        waiters.forEach { $0.resume() }
    }

    func registered(token new: String) {
        let (waiters, changed): ([CheckedContinuation<String, Error>], Bool) = lock.withLock {
            let changed = token != nil && token != new
            token = new
            defer { tokenWaiters = [:] }
            return (Array(tokenWaiters.values), changed)
        }
        waiters.forEach { $0.resume(returning: new) }
        if changed { post(.tokenChanged(token: PushToken(token: new, kind: .fcm))) }
    }

    func failed(_ detail: String) {
        let (tokens, registrations) = lock.withLock {
            apnsReady = false
            defer { tokenWaiters = [:]; apnsWaiters = [:] }
            return (Array(tokenWaiters.values), Array(apnsWaiters.values))
        }
        tokens.forEach { $0.resume(throwing: PushError.Unavailable(detail: detail)) }
        registrations.forEach { $0.resume(throwing: PushError.Unavailable(detail: detail)) }
    }

    func waitToken() async throws -> String {
        try await withCheckedThrowingContinuation { cont in
            let id = UUID()
            let known: String? = lock.withLock {
                if let token { return token }
                tokenWaiters[id] = cont
                return nil
            }
            if let known {
                cont.resume(returning: known)
            } else {
                Task { try? await Task.sleep(for: Self.timeout); self.tokenTimedOut(id) }
            }
        }
    }

    /// The system answers a registration within seconds, or never (no network on the first launch, a
    /// missing `aps-environment` entitlement): a waiting `token()` fails after this instead of hanging.
    static let timeout: Duration = .seconds(30)

    private func tokenTimedOut(_ id: UUID) {
        guard let cont = lock.withLock({ tokenWaiters.removeValue(forKey: id) }) else { return }
        cont.resume(throwing: PushError.Unavailable(detail: "no push token within 30 s: check the network and the aps-environment entitlement"))
    }

    private func apnsTimedOut(_ id: UUID) {
        guard let cont = lock.withLock({ apnsWaiters.removeValue(forKey: id) }) else { return }
        cont.resume(throwing: PushError.Unavailable(detail: "no answer from APNs within 30 s: check the network and the aps-environment entitlement"))
    }

    func forgetToken() { lock.withLock { token = nil } }

    func opened(_ message: PushMessage) {
        let kept: Bool = lock.withLock {
            if listening { return false }
            launchMessage = message
            return true
        }
        if !kept { post(.opened(message: message)) }
    }

    func takeLaunchMessage() -> PushMessage? {
        lock.withLock { defer { launchMessage = nil }; return launchMessage }
    }

    func post(_ event: PushEvent) {
        let cont: CheckedContinuation<PushEvent, Error>? = lock.withLock {
            if let w = waiting {
                waiting = nil
                return w
            }
            events.append(event)
            return nil
        }
        cont?.resume(returning: event)
    }

    func next() async throws -> PushEvent {
        try await withCheckedThrowingContinuation { cont in
            enum Taken { case event(PushEvent), busy, wait }
            let taken: Taken = lock.withLock {
                listening = true
                if !events.isEmpty { return .event(events.removeFirst()) }
                if waiting != nil { return .busy }
                waiting = cont
                return .wait
            }
            switch taken {
            case .event(let e): cont.resume(returning: e)
            case .busy: cont.resume(throwing: PushError.Platform(detail: "next_event is already waiting"))
            case .wait: break
            }
        }
    }

    func stopListening() {
        let cont = lock.withLock { () -> CheckedContinuation<PushEvent, Error>? in
            listening = false
            defer { waiting = nil }
            return waiting
        }
        cont?.resume(throwing: CancellationError())
    }

    static func message(_ n: UNNotification) -> PushMessage {
        message(n.request.content.userInfo, id: n.request.identifier, title: n.request.content.title, body: n.request.content.body)
    }

    /// The custom keys as strings; the picture from the usual places (`fcm_options.image`, `image`,
    /// `imageUrl`).
    static func message(_ userInfo: [AnyHashable: Any], id: String, title: String, body: String) -> PushMessage {
        var data: [String: String] = [:]
        for (k, v) in userInfo {
            guard let key = k as? String, key != "aps", key != "fcm_options", key != local else { continue }
            data[key] = v as? String ?? "\(v)"
        }
        let fcmImage = (userInfo["fcm_options"] as? [String: Any])?["image"] as? String
        return PushMessage(
            id: id.isEmpty ? (data["gcm.message_id"] ?? "") : id,
            title: title.isEmpty ? text(data, "title") : title,
            body: body.isEmpty ? text(data, "body") : body,
            imageUrl: fcmImage ?? data["image"] ?? data["imageUrl"] ?? "",
            data: data
        )
    }

    /// Marks a notification `show` made from a data push.
    static let local = "dev.realnative.push.local"

    /// The `title` / `body` of a data push: the app's string for the key in `title_loc_key`
    /// (`titleLocKey`) if it has one, else the text itself.
    static func text(_ data: [String: String], _ field: String) -> String {
        (data["\(field)_loc_key"] ?? data["\(field)LocKey"]).flatMap(localized) ?? data[field] ?? ""
    }

    /// An app string (its string catalogs, also those of its packages) in the language chosen in the
    /// app, else the device's.
    static func localized(_ key: String) -> String? {
        // The runtime keeps the chosen language here (`realnative_l10n::set_language`).
        let language = UserDefaults.standard.string(forKey: "rn.language")
        let bundles = [Bundle.main] + (Bundle.main.urls(forResourcesWithExtension: "bundle", subdirectory: nil) ?? [])
            .compactMap(Bundle.init(url:))
        let missing = "\u{1}"
        for bundle in bundles {
            let chosen = language.flatMap { bundle.path(forResource: $0, ofType: "lproj") }.flatMap(Bundle.init(path:)) ?? bundle
            let s = chosen.localizedString(forKey: key, value: missing, table: nil)
            if s != missing { return s }
        }
        return nil
    }

    /// Shows a data push as a notification now (with its picture); a tap reports it as opened.
    static func show(_ m: PushMessage) async {
        let content = UNMutableNotificationContent()
        content.title = m.title
        content.body = m.body
        content.sound = .default
        content.userInfo = m.data.merging([local: "1"]) { a, _ in a }
        if !m.imageUrl.isEmpty, let url = URL(string: m.imageUrl), let a = await attachment(url) {
            content.attachments = [a]
        }
        let id = m.id.isEmpty ? UUID().uuidString : m.id
        try? await UNUserNotificationCenter.current().add(UNNotificationRequest(identifier: id, content: content, trigger: nil))
    }

    /// The picture in a temporary file with its own extension (the attachment's type comes from it).
    private static func attachment(_ url: URL) async -> UNNotificationAttachment? {
        guard let (file, response) = try? await URLSession.shared.download(from: url),
              (response as? HTTPURLResponse).map({ (200..<300).contains($0.statusCode) }) ?? true else { return nil }
        var ext = response.suggestedFilename.map { ($0 as NSString).pathExtension } ?? ""
        if ext.isEmpty { ext = url.pathExtension.isEmpty ? "jpg" : url.pathExtension }
        let target = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString + "." + ext)
        guard (try? FileManager.default.moveItem(at: file, to: target)) != nil else { return nil }
        return try? UNNotificationAttachment(identifier: "picture", url: target)
    }
}

public final class FirebasePush: Push, @unchecked Sendable {
    public init() {}

    deinit { PushCenter.shared.stopListening() }

    public func requestPermission() async throws -> PushPermission {
        let granted: Bool
        do {
            granted = try await UNUserNotificationCenter.current().requestAuthorization(options: [.alert, .badge, .sound])
        } catch {
            throw PushError.Platform(detail: error.localizedDescription)
        }
        return granted ? .granted : .denied
    }

    public func permission() async throws -> PushPermission {
        switch await UNUserNotificationCenter.current().notificationSettings().authorizationStatus {
        case .authorized, .ephemeral: .granted
        case .provisional: .provisional
        case .denied: .denied
        default: .notDetermined
        }
    }

    public func token() async throws -> PushToken {
        // Registration is asynchronous. FCM must only be fetched after the APNs delegate replies.
        try await PushCenter.shared.registerForRemoteNotifications()
        do {
            return PushToken(token: try await (Messaging.messaging() as FCMTokens).token(), kind: .fcm)
        } catch {
            throw PushError.Unavailable(detail: error.localizedDescription)
        }
    }

    public func deleteToken() async throws {
        do {
            try await (Messaging.messaging() as FCMTokens).deleteToken()
        } catch {
            throw PushError.Platform(detail: error.localizedDescription)
        }
        PushCenter.shared.forgetToken()
    }

    public func openedMessage() async throws -> PushMessage? { PushCenter.shared.takeLaunchMessage() }

    public func nextEvent() async throws -> PushEvent { try await PushCenter.shared.next() }

    public func setBadge(count: UInt32) async throws {
        do {
            try await UNUserNotificationCenter.current().setBadgeCount(Int(count))
        } catch {
            throw PushError.Platform(detail: error.localizedDescription)
        }
    }

    public func subscribe(topic: String) async throws {
        do {
            try await Messaging.messaging().subscribe(toTopic: topic)
        } catch {
            throw PushError.Platform(detail: error.localizedDescription)
        }
    }

    public func unsubscribe(topic: String) async throws {
        do {
            try await Messaging.messaging().unsubscribe(fromTopic: topic)
        } catch {
            throw PushError.Platform(detail: error.localizedDescription)
        }
    }
}

/// The FCM registration token, which servers send pushes to. Firebase 13 marks these calls deprecated
/// in favor of registering by Installation ID (`register(completion:)`, opt-in with
/// `FirebaseMessagingInstallationIdEnabled`), which servers would have to send to instead; until a
/// server does, the token is the address. Called through this protocol so the build stays clean.
private protocol FCMTokens {
    func token() async throws -> String
    func deleteToken() async throws
}

extension Messaging: FCMTokens {}

