// One program in four parts: the app whose hotkeys open others, an app with a
// window, and what presses the keys and looks at what came of it.
import AppKit
import Carbon.HIToolbox

let arguments = CommandLine.arguments
let home = FileManager.default.homeDirectoryForCurrentUser
func out(_ text: String) {
    print(text)
    fflush(stdout)
}

// MARK: the app with the hotkeys, as Hako is: no Dock icon and never in front

/// Control+Option+1 opens the first, and so on. With Shift, the app that runs from
/// another place does not stand in for it.
nonisolated(unsafe) var targets: [String] = []
let digits = [kVK_ANSI_1, kVK_ANSI_2, kVK_ANSI_3, kVK_ANSI_4, kVK_ANSI_5, kVK_ANSI_6]

func opened(_ id: Int) {
    let path = targets[id % 100]
    let configuration = NSWorkspace.OpenConfiguration()
    if id >= 100 { configuration.allowsRunningApplicationSubstitution = false }
    NSWorkspace.shared.openApplication(
        at: URL(fileURLWithPath: path), configuration: configuration
    ) { app, error in
        NSLog("probe: opened \(path): \(app?.bundleURL?.path ?? "nothing") \(error as Any)")
    }
}

@MainActor func listen() {
    targets = Array(arguments.dropFirst(2))
    var kind = EventTypeSpec(
        eventClass: OSType(kEventClassKeyboard), eventKind: UInt32(kEventHotKeyPressed))
    InstallEventHandler(
        GetApplicationEventTarget(),
        { _, event, _ in
            var id = EventHotKeyID()
            GetEventParameter(
                event, EventParamName(kEventParamDirectObject), EventParamType(typeEventHotKeyID),
                nil, MemoryLayout<EventHotKeyID>.size, nil, &id)
            opened(Int(id.id))
            return noErr
        }, 1, &kind, nil, nil)
    for (index, _) in targets.enumerated() {
        for (held, base) in [(controlKey | optionKey, 0), (controlKey | optionKey | shiftKey, 100)]
        {
            var hotkey: EventHotKeyRef?
            let status = RegisterEventHotKey(
                UInt32(digits[index]), UInt32(held),
                EventHotKeyID(signature: 0x6861_6b6f, id: UInt32(base + index)),
                GetApplicationEventTarget(), 0, &hotkey)
            if status != noErr { NSLog("probe: no hotkey \(base + index): \(status)") }
        }
    }
    let app = NSApplication.shared
    // As the settings of Hako: a window, and an icon in the Dock.
    if let front = ProcessInfo.processInfo.environment["PROBE_WINDOW"], front == "1" {
        app.setActivationPolicy(.regular)
        show("Settings")
        app.activate(ignoringOtherApps: true)
    } else {
        app.setActivationPolicy(.accessory)
    }
    app.run()
}

// MARK: an app with a window

nonisolated(unsafe) var window: NSWindow?
@MainActor func show(_ title: String) {
    let made = NSWindow(
        contentRect: NSRect(x: 200, y: 200, width: 300, height: 200),
        styleMask: [.titled, .closable, .miniaturizable], backing: .buffered, defer: false)
    made.title = title
    made.isReleasedWhenClosed = false
    made.makeKeyAndOrderFront(nil)
    window = made
}
@MainActor func beAnApp() {
    let app = NSApplication.shared
    app.setActivationPolicy(.regular)
    show(Bundle.main.bundleURL.lastPathComponent)
    app.run()
}

// MARK: pressing and looking

func sh(_ command: String) -> String {
    let process = Process()
    let pipe = Pipe()
    process.executableURL = URL(fileURLWithPath: "/bin/bash")
    process.arguments = ["-c", command]
    process.standardOutput = pipe
    process.standardError = pipe
    try? process.run()
    let data = pipe.fileHandleForReading.readDataToEndOfFile()
    process.waitUntilExit()
    return String(decoding: data, as: UTF8.self).trimmingCharacters(in: .whitespacesAndNewlines)
}
func press(_ index: Int, exact: Bool = false) {
    var flags: CGEventFlags = [.maskControl, .maskAlternate]
    if exact { flags.insert(.maskShift) }
    for down in [true, false] {
        let event = CGEvent(
            keyboardEventSource: nil, virtualKey: CGKeyCode(digits[index]), keyDown: down)
        event?.flags = flags
        event?.post(tap: .cghidEventTap)
        usleep(40_000)
    }
}
/// The place of the app in front, from macOS each time.
func front() -> String {
    let asn = sh("lsappinfo front")
    return sh("lsappinfo info -only bundlepath \(asn)")
        .replacingOccurrences(of: "\"LSBundlePath\"=", with: "")
        .replacingOccurrences(of: "\"", with: "")
}
func windows(_ owner: String) -> Int {
    let all =
        CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements], kCGNullWindowID)
        as? [[String: Any]] ?? []
    return all.filter {
        $0[kCGWindowOwnerName as String] as? String == owner
            && $0[kCGWindowLayer as String] as? Int == 0
    }.count
}
func running(_ name: String) -> Int {
    Int(sh("pgrep -x '\(name)' | wc -l").trimmingCharacters(in: .whitespaces)) ?? -1
}
func ask(_ script: String) { out("   " + sh("osascript -e '\(script)' 2>&1")) }

/// Presses the keys, and tells what is in front after a while, and how soon it came.
func check(_ what: String, _ index: Int, _ path: String, _ owner: String, exact: Bool = false) {
    let before = "front \(front()), \(windows(owner)) windows"
    let start = Date()
    press(index, exact: exact)
    var soon: Double?
    while Date().timeIntervalSince(start) < 6 {
        if soon == nil, front() == path { soon = Date().timeIntervalSince(start) }
        usleep(50_000)
    }
    let ok = front() == path && windows(owner) > 0
    out(
        "\(ok ? "OK " : "NO ") \(what)\(exact ? " [exact]" : ""): before \(before); after front \(front()),"
            + " \(windows(owner)) windows, \(running(owner)) running, first in front after"
            + " \(soon.map { String(format: "%.2f s", $0) } ?? "never")")
}

func drive() {
    let one = home.appending(path: "Applications/ProbeOne.app").path
    let two = home.appending(path: "Applications/ProbeTwo.app").path
    let twin = home.appending(path: "Applications/ProbeTwin.app").path
    let textEdit = "/System/Applications/TextEdit.app"
    let finder = "/System/Library/CoreServices/Finder.app"
    let safari = "/Applications/Safari.app"
    let paths = [one, two, twin, textEdit, finder, safari].map { "'\($0)'" }.joined(separator: " ")
    let agent = home.appending(path: "Applications/ProbeAgent.app").path
    func start(window: Bool) {
        _ = sh("pkill -x ProbeAgent; sleep 1")
        _ = sh(
            "open -n --env PROBE_WINDOW=\(window ? 1 : 0) '\(agent)' --args listen \(paths)")
        sleep(3)
    }
    out("macOS \(ProcessInfo.processInfo.operatingSystemVersionString)")
    start(window: false)
    _ = sh("open '\(two)'")
    sleep(2)
    check("not running, another app in front", 0, one, "ProbeOne")
    check("already in front", 0, one, "ProbeOne")
    check("behind another app", 1, two, "ProbeTwo")
    ask("tell application \"System Events\" to set visible of process \"ProbeOne\" to false")
    check("hidden", 0, one, "ProbeOne")
    ask(
        "tell application \"System Events\" to set value of attribute \"AXMinimized\" of window 1 of process \"ProbeOne\" to true"
    )
    sleep(2)
    _ = sh("open '\(two)'; sleep 2")
    check("in the Dock", 0, one, "ProbeOne")
    ask(
        "tell application \"System Events\" to click (first button of window 1 of process \"ProbeOne\" whose subrole is \"AXCloseButton\")"
    )
    _ = sh("open '\(two)'; sleep 2")
    check("window closed", 0, one, "ProbeOne")
    // ProbeTwin has the identifier of ProbeTwo, which runs.
    for exact in [false, true] {
        _ = sh("pkill -x ProbeTwin; sleep 1; open '\(two)'; sleep 2; open '\(one)'; sleep 2")
        check("another app with its identifier runs", 2, twin, "ProbeTwin", exact: exact)
        out("   ProbeTwo \(running("ProbeTwo")) running")
    }
    check("TextEdit, not running", 3, textEdit, "TextEdit")
    ask("tell application \"TextEdit\" to close every document saving no")
    _ = sh("open '\(two)'; sleep 2")
    check("TextEdit without a document", 3, textEdit, "TextEdit")
    ask("tell application \"Finder\" to close every window")
    _ = sh("open '\(two)'; sleep 2")
    check("the Finder without a window", 4, finder, "Finder")
    check("the Finder, already in front", 4, finder, "Finder")
    for exact in [false, true] {
        check("Safari", 5, safari, "Safari", exact: exact)
        _ = sh("open '\(two)'; sleep 2")
        check("Safari, running", 5, safari, "Safari", exact: exact)
        ask("tell application \"Safari\" to close every window")
        _ = sh("open '\(two)'; sleep 2")
        check("Safari without a window", 5, safari, "Safari", exact: exact)
        _ = sh("pkill -x Safari; sleep 2")
    }
    start(window: true)
    out("the app with the hotkeys is in front: \(front())")
    check("the app with the hotkeys in front", 0, one, "ProbeOne")
}

switch arguments.dropFirst().first {
case "listen": MainActor.assumeIsolated { listen() }
case "drive": drive()
default: MainActor.assumeIsolated { beAnApp() }
}
