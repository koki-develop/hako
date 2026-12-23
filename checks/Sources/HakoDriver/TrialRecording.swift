import AppKit
import ApplicationServices
import Carbon
import Foundation

/// TRIAL (DEV-417): what the launcher shows frame by frame, told by how bright
/// its input and its right half are.
public final class TrialRecording: @unchecked Sendable {
    public struct Shot: Sendable {
        public let time: Double
        public let input: Int
        public let right: Int
    }

    private let lock = NSLock()
    private var shots: [Shot] = []
    private var stream: ScreenStream?

    private init() {}

    public static func start(left: Int, top: Int) async throws -> TrialRecording {
        let recording = TrialRecording()
        recording.stream = try await ScreenStream.start("the trial", scale: 1) {
            [weak recording] frame in
            guard let recording else { return }
            func mean(_ xs: Range<Int>, _ ys: Range<Int>) -> Int {
                var sum = 0
                var count = 0
                for y in stride(from: ys.lowerBound, to: ys.upperBound, by: 3) {
                    for x in stride(from: xs.lowerBound, to: xs.upperBound, by: 3) {
                        let pixel = frame.pixels + y * frame.rowBytes + x * 4
                        sum += Int(pixel[1])
                        count += 1
                    }
                }
                return sum / max(count, 1)
            }
            let shot = Shot(
                time: frame.time, input: mean(left + 300..<left + 740, top + 6..<top + 54),
                right: mean(left + 340..<left + 720, top + 80..<top + 330))
            recording.lock.withLock { recording.shots.append(shot) }
        }
        return recording
    }

    public static func now() -> Double { ScreenStream.now() }

    public func stop() async throws -> [Shot] {
        try await stream?.stop()
        return lock.withLock { shots }
    }
}

public enum Trial {
    /// Presses a key at once.
    public static func tap(_ code: CGKeyCode, _ flags: CGEventFlags = []) {
        let source = CGEventSource(stateID: .hidSystemState)
        for down in [true, false] {
            let event = CGEvent(keyboardEventSource: source, virtualKey: code, keyDown: down)
            event?.flags = flags
            event?.post(tap: .cghidEventTap)
        }
    }

    /// The role and the words of what has the keyboard in Hako.
    public static func focused(in hako: Hako) -> String {
        let app = AXUIElementCreateApplication(hako.pid)
        guard let value = Accessibility.attribute(app, "AXFocusedUIElement") else {
            return "nothing"
        }
        let element = value as! AXUIElement
        let parts = ["AXRole", "AXTitle", "AXDescription", "AXValue"].map {
            Accessibility.attribute(element, $0) as? String ?? "-"
        }
        return parts.joined(separator: " | ") + " | children: "
            + Accessibility.children(element).map {
                Accessibility.attribute($0, "AXValue") as? String ?? "-"
            }.joined(separator: ",")
    }

    /// Switches to the Japanese input method, and says what came of it.
    @MainActor
    public static func useJapanese() -> String {
        let all =
            TISCreateInputSourceList(nil, true)?.takeRetainedValue() as? [TISInputSource] ?? []
        func id(_ source: TISInputSource) -> String {
            guard let pointer = TISGetInputSourceProperty(source, kTISPropertyInputSourceID) else {
                return ""
            }
            return Unmanaged<CFString>.fromOpaque(pointer).takeUnretainedValue() as String
        }
        var said: [String] = []
        for wanted in [
            "com.apple.inputmethod.Kotoeri.RomajiTyping",
            "com.apple.inputmethod.Kotoeri.RomajiTyping.Japanese",
        ] {
            guard let source = all.first(where: { id($0) == wanted }) else {
                said.append("no \(wanted)")
                continue
            }
            said.append("enable \(TISEnableInputSource(source))")
            said.append("select \(TISSelectInputSource(source))")
        }
        if let now = TISCopyCurrentKeyboardInputSource()?.takeRetainedValue() {
            said.append("now \(id(now))")
        }
        return said.joined(separator: ", ")
    }

    @MainActor
    public static func useRoman() {
        if let roman = TISCopyCurrentASCIICapableKeyboardLayoutInputSource()?.takeRetainedValue() {
            TISSelectInputSource(roman)
        }
    }
}
