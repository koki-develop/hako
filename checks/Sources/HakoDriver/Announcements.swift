import ApplicationServices
import Foundation
import Synchronization

/// What Hako has macOS announce through assistive technology, heard as VoiceOver
/// hears it, which does not have to be on. Whether VoiceOver says it too is not
/// checked: it says nothing of a live region of the launcher, though macOS is told
/// of one all the same.
public final class Announcements: Sendable {
    private struct Heard {
        var hears = false
        var texts: [String] = []
    }

    private let heard = Mutex(Heard())

    /// The announcements so far.
    public var texts: [String] { heard.withLock { $0.texts } }

    /// Hears those of this Hako from now on, until it quits.
    public static func start(_ hako: Hako) async throws -> Announcements {
        let announcements = Announcements()
        let pid = hako.pid
        Thread.detachNewThread { announcements.hear(pid) }
        try await wait(for: "the checks hear what Hako announces", in: hako) {
            announcements.heard.withLock { $0.hears }
        }
        return announcements
    }

    private func hear(_ pid: pid_t) {
        var made: AXObserver?
        let add: AXObserverCallbackWithInfo = { _, _, _, info, announcements in
            guard let announcements,
                let text = (info as NSDictionary)["AXAnnouncementKey"] as? String
            else { return }
            Unmanaged<Announcements>.fromOpaque(announcements).takeUnretainedValue()
                .heard.withLock { $0.texts.append(text) }
        }
        guard AXObserverCreateWithInfoCallback(pid, add, &made) == .success, let observer = made
        else { return }
        CFRunLoopAddSource(
            CFRunLoopGetCurrent(), AXObserverGetRunLoopSource(observer), .defaultMode)
        let app = AXUIElementCreateApplication(pid)
        while kill(pid, 0) == 0 {
            // Hako can be too busy to answer the first time.
            if !heard.withLock({ $0.hears }) {
                let added = AXObserverAddNotification(
                    observer, app, "AXAnnouncementRequested" as CFString,
                    Unmanaged.passUnretained(self).toOpaque())
                heard.withLock {
                    $0.hears = added == .success || added == .notificationAlreadyRegistered
                }
            }
            CFRunLoopRunInMode(.defaultMode, 0.2, false)
        }
    }
}
