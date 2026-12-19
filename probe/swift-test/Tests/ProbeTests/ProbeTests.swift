import AppKit
import ApplicationServices
import CoreGraphics
import CoreMedia
import Foundation
import ScreenCaptureKit
import Testing

// MARK: - Hako

func launcherWindows(_ pid: pid_t) -> Int {
    let windows = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
    return windows.filter { window in
        guard let owner = window[kCGWindowOwnerPID as String] as? NSNumber, owner.int32Value == pid,
              let bounds = window[kCGWindowBounds as String] as? [String: Any],
              let width = bounds["Width"] as? NSNumber, width.doubleValue >= 700
        else { return false }
        return true
    }.count
}

// MARK: - Accessibility

func attribute(_ element: AXUIElement, _ name: String) -> AnyObject? {
    var value: AnyObject?
    return AXUIElementCopyAttributeValue(element, name as CFString, &value) == .success ? value : nil
}

func find(_ role: String, in element: AXUIElement, depth: Int = 0) -> AXUIElement? {
    if attribute(element, "AXRole") as? String == role { return element }
    if depth == 20 { return nil }
    for child in attribute(element, "AXChildren") as? [AXUIElement] ?? [] {
        if let found = find(role, in: child, depth: depth + 1) { return found }
    }
    return nil
}

func inputValue(_ pid: pid_t) -> String? {
    let app = AXUIElementCreateApplication(pid)
    guard let input = find("AXTextField", in: app) else { return nil }
    return attribute(input, "AXValue") as? String ?? ""
}

// MARK: - Keys

func press(_ key: CGKeyCode, _ flags: CGEventFlags = []) {
    let source = CGEventSource(stateID: .hidSystemState)
    for down in [true, false] {
        let event = CGEvent(keyboardEventSource: source, virtualKey: key, keyDown: down)!
        event.flags = flags
        event.post(tap: .cghidEventTap)
        usleep(30000)
    }
}

/// Types text by its characters, not by key codes.
func typeCharacters(_ text: String) {
    let source = CGEventSource(stateID: .hidSystemState)
    for unit in text.utf16 {
        var character = unit
        for down in [true, false] {
            let event = CGEvent(keyboardEventSource: source, virtualKey: 0, keyDown: down)!
            event.keyboardSetUnicodeString(stringLength: 1, unicodeString: &character)
            event.post(tap: .cghidEventTap)
            usleep(30000)
        }
    }
}

let optionSpace: (CGKeyCode, CGEventFlags) = (49, .maskAlternate)

// MARK: - Waiting

@discardableResult
func waitUntil(_ what: String, seconds: Double = 15, _ check: () -> Bool) async -> Bool {
    let end = Date().addingTimeInterval(seconds)
    while Date() < end {
        if check() {
            print("PROBE ok: \(what)")
            return true
        }
        try? await Task.sleep(nanoseconds: 250_000_000)
    }
    print("PROBE FAILED: \(what)")
    Issue.record("timed out: \(what)")
    return false
}

// MARK: - Recording

final class FrameCounter: NSObject, SCStreamOutput, @unchecked Sendable {
    private let lock = NSLock()
    private var count = 0
    var frames: Int {
        lock.lock()
        defer { lock.unlock() }
        return count
    }

    func stream(_ stream: SCStream, didOutputSampleBuffer sample: CMSampleBuffer, of type: SCStreamOutputType) {
        guard type == .screen,
              let info = CMSampleBufferGetSampleAttachmentsArray(sample, createIfNecessary: false) as? [[SCStreamFrameInfo: Any]],
              let status = info.first?[.status] as? Int, SCFrameStatus(rawValue: status) == .complete
        else { return }
        lock.lock()
        count += 1
        lock.unlock()
    }
}

// MARK: - The probe

@Test func permissionsFromSwiftTest() async throws {
    print("PROBE process: \(ProcessInfo.processInfo.processName) pid \(getpid()) parent \(getppid())")
    print("PROBE AXIsProcessTrusted: \(AXIsProcessTrusted())")
    print("PROBE CGPreflightPostEventAccess: \(CGPreflightPostEventAccess())")
    print("PROBE CGPreflightScreenCaptureAccess: \(CGPreflightScreenCaptureAccess())")

    let appPath = try #require(ProcessInfo.processInfo.environment["HAKO_APP"])
    let bundle = try #require(Bundle(path: appPath))
    let hako = Process()
    hako.executableURL = try #require(bundle.executableURL)
    try hako.run()
    defer { hako.terminate() }
    let pid = hako.processIdentifier

    await waitUntil("starting Hako shows the launcher") { launcherWindows(pid) == 1 }

    // Option+Space through CGEvent reaches Hako's global hotkey.
    try await Task.sleep(nanoseconds: 1_000_000_000)
    press(optionSpace.0, optionSpace.1)
    await waitUntil("Option+Space from swift test hides the launcher") { launcherWindows(pid) == 0 }
    try await Task.sleep(nanoseconds: 1_000_000_000)
    press(optionSpace.0, optionSpace.1)
    await waitUntil("Option+Space from swift test shows the launcher") { launcherWindows(pid) == 1 }

    // Accessibility reads the input, and typed characters reach it.
    await waitUntil("accessibility reads the input") { inputValue(pid) != nil }
    try await Task.sleep(nanoseconds: 1_000_000_000)
    typeCharacters("finder")
    await waitUntil("characters typed from swift test reach the input") { inputValue(pid) == "finder" }
    print("PROBE input reads: \(inputValue(pid) ?? "<nil>")")

    // The pasteboard and Command+V, the way Japanese is typed.
    press(0, .maskCommand) // Command+A
    NSPasteboard.general.clearContents()
    NSPasteboard.general.setString("テキスト", forType: .string)
    press(9, .maskCommand) // Command+V
    await waitUntil("Japanese pasted from swift test reaches the input") { inputValue(pid) == "テキスト" }
    print("PROBE input reads: \(inputValue(pid) ?? "<nil>")")

    // ScreenCaptureKit records frames while the launcher is hidden and shown.
    let content = try await SCShareableContent.excludingDesktopWindows(false, onScreenWindowsOnly: false)
    let display = try #require(content.displays.first)
    let configuration = SCStreamConfiguration()
    configuration.width = display.width
    configuration.height = display.height
    configuration.minimumFrameInterval = CMTime(value: 1, timescale: 120)
    configuration.pixelFormat = kCVPixelFormatType_32BGRA
    let stream = SCStream(filter: SCContentFilter(display: display, excludingWindows: []), configuration: configuration, delegate: nil)
    let counter = FrameCounter()
    try stream.addStreamOutput(counter, type: .screen, sampleHandlerQueue: DispatchQueue(label: "frames"))
    try await stream.startCapture()
    press(53) // Escape
    await waitUntil("Escape hides the launcher while recording") { launcherWindows(pid) == 0 }
    try await Task.sleep(nanoseconds: 1_000_000_000)
    press(optionSpace.0, optionSpace.1)
    await waitUntil("Option+Space shows the launcher while recording") { launcherWindows(pid) == 1 }
    try await Task.sleep(nanoseconds: 1_000_000_000)
    try await stream.stopCapture()
    print("PROBE frames recorded: \(counter.frames)")
    #expect(counter.frames > 10)
}
