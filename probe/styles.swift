// A probe, not for merge (DEV-376): how much TextEdit's icon differs between
// light and dark in each icon style, and how System Settings offers Auto.
import AppKit
import ApplicationServices
import Foundation

setvbuf(stdout, nil, _IOLBF, 0)
func say(_ s: String) { print(s); fflush(stdout) }

let side = 56
let textEdit = "/System/Applications/TextEdit.app"
let worker = DispatchQueue(label: "icons")

func sh(_ command: String) -> String {
    let p = Process()
    p.executableURL = URL(fileURLWithPath: "/bin/bash")
    p.arguments = ["-c", command]
    let out = Pipe()
    p.standardOutput = out
    p.standardError = out
    try? p.run()
    p.waitUntilExit()
    return String(data: out.fileHandleForReading.readDataToEndOfFile(), encoding: .utf8)?
        .trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
}

/// RGBA bytes of TextEdit's icon drawn as Hako draws it.
func pixels(_ appearance: NSAppearance.Name) -> [UInt8] {
    worker.sync {
        autoreleasepool {
            let icon = NSWorkspace.shared.icon(forFile: textEdit)
            let bitmap = NSBitmapImageRep(
                bitmapDataPlanes: nil, pixelsWide: side, pixelsHigh: side, bitsPerSample: 8,
                samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB,
                bytesPerRow: side * 4, bitsPerPixel: 32)!
            let context = NSGraphicsContext(bitmapImageRep: bitmap)!
            NSGraphicsContext.saveGraphicsState()
            NSGraphicsContext.current = context
            NSAppearance(named: appearance)!.performAsCurrentDrawingAppearance {
                icon.draw(
                    in: NSRect(x: 0, y: 0, width: side, height: side), from: .zero,
                    operation: .copy, fraction: 1)
            }
            context.flushGraphics()
            NSGraphicsContext.restoreGraphicsState()
            return Array(UnsafeBufferPointer(start: bitmap.bitmapData!, count: side * side * 4))
        }
    }
}

/// Mean absolute difference of RGB (premultiplied) and of alpha, 0...1, over
/// the whole icon and over its middle half.
func diff(_ a: [UInt8], _ b: [UInt8]) -> String {
    func over(_ inside: (Int, Int) -> Bool) -> (Double, Double) {
        var rgb = 0.0, alpha = 0.0, n = 0.0
        for y in 0..<side { for x in 0..<side where inside(x, y) {
            let i = (y * side + x) * 4
            rgb += (0..<3).map { abs(Double(a[i + $0]) - Double(b[i + $0])) }.reduce(0, +) / 3
            alpha += abs(Double(a[i + 3]) - Double(b[i + 3]))
            n += 1
        } }
        return (rgb / n / 255, alpha / n / 255)
    }
    let whole = over { _, _ in true }
    let middle = over { x, y in (14..<42).contains(x) && (14..<42).contains(y) }
    return String(
        format: "whole rgb %.3f alpha %.3f | middle rgb %.3f alpha %.3f",
        whole.0, whole.1, middle.0, middle.1)
}

func mean(_ a: [UInt8]) -> String {
    var s = [0.0, 0.0, 0.0, 0.0]
    for i in stride(from: 0, to: a.count, by: 4) { for c in 0..<4 { s[c] += Double(a[i + c]) } }
    let n = Double(a.count / 4) * 255
    return String(format: "mean r %.2f g %.2f b %.2f a %.2f", s[0] / n, s[1] / n, s[2] / n, s[3] / n)
}

// MARK: - System Settings

func attr(_ e: AXUIElement, _ a: String) -> AnyObject? {
    var v: AnyObject?
    AXUIElementCopyAttributeValue(e, a as CFString, &v)
    return v
}

func describe(_ e: AXUIElement) -> String {
    [kAXRoleAttribute, kAXSubroleAttribute, kAXTitleAttribute, kAXDescriptionAttribute,
     kAXValueAttribute, kAXIdentifierAttribute, kAXHelpAttribute, "AXEnabled"]
        .compactMap { a -> String? in
            guard let v = attr(e, a) else { return nil }
            let s = "\(v)"
            return s.isEmpty ? nil : "\(a.replacingOccurrences(of: "AX", with: ""))=\(s.prefix(70))"
        }.joined(separator: " ")
}

func walk(_ e: AXUIElement, _ depth: Int, _ path: String, _ list: inout [(String, AXUIElement, String)]) {
    list.append((path, e, describe(e)))
    guard depth < 30, let children = attr(e, kAXChildrenAttribute) as? [AXUIElement] else { return }
    for (i, c) in children.enumerated() { walk(c, depth + 1, path + "/\(i)", &list) }
}

func tree() -> [(String, AXUIElement, String)] {
    guard let app = NSRunningApplication.runningApplications(
        withBundleIdentifier: "com.apple.systempreferences").first
    else { return [] }
    let ax = AXUIElementCreateApplication(app.processIdentifier)
    var list: [(String, AXUIElement, String)] = []
    for (i, w) in ((attr(ax, kAXWindowsAttribute) as? [AXUIElement]) ?? []).enumerated() {
        walk(w, 0, "w\(i)", &list)
    }
    return list
}

/// Everything in the group of the icon styles, and the next few siblings.
func styleArea() -> [(String, AXUIElement, String)] {
    let all = tree()
    guard let heading = all.first(where: { $0.2.contains("Value=Icon & widget style") }) else {
        say("   no heading"); return []
    }
    let parent = heading.0.split(separator: "/").dropLast().joined(separator: "/")
    let grand = parent.split(separator: "/").dropLast().joined(separator: "/")
    return all.filter { $0.0.hasPrefix(grand + "/") || $0.0 == grand }
}

func dumpArea(_ why: String) {
    say("-- area \(why)")
    for e in styleArea() { say("   \(e.0) \(e.2)") }
}

func pressStyle(_ name: String) {
    let all = tree()
    guard let heading = all.first(where: { $0.2.contains("Value=Icon & widget style") }) else { return }
    let parent = heading.0.split(separator: "/").dropLast().joined(separator: "/")
    guard let button = all.first(where: {
        $0.0.hasPrefix(parent + "/") && $0.2.contains("Role=AXButton")
            && $0.2.range(of: "Description=\(name)( |$)", options: .regularExpression) != nil
    }) else { say("   no style \(name)"); return }
    say("   press \(name) \(button.0): \(AXUIElementPerformAction(button.1, kAXPressAction as CFString).rawValue)")
}

func setDark(_ dark: Bool) {
    _ = sh("osascript -e 'tell application \"System Events\" to tell appearance preferences to set dark mode to \(dark)'")
}

/// Opens each pop-up in the area, prints its items, and picks `pick` if given.
func popups(pick: String?) {
    for e in styleArea() where e.2.contains("Role=AXPopUpButton") {
        say("   popup \(e.0) \(e.2)")
        _ = AXUIElementPerformAction(e.1, kAXPressAction as CFString)
        Thread.sleep(forTimeInterval: 1)
        var items: [(String, AXUIElement, String)] = []
        walk(e.1, 0, "p", &items)
        for i in items { say("     \(i.0) \(i.2)") }
        if let pick, let item = items.first(where: { $0.2.contains("Role=AXMenuItem") && $0.2.contains("Title=\(pick)") }) {
            say("     pick \(pick): \(AXUIElementPerformAction(item.1, kAXPressAction as CFString).rawValue)")
        } else {
            _ = AXUIElementPerformAction(e.1, kAXCancelAction as CFString)
            _ = sh("osascript -e 'tell application \"System Events\" to key code 53'")
        }
        Thread.sleep(forTimeInterval: 2)
    }
}

func measure(_ label: String) {
    var shots: [String: [UInt8]] = [:]
    for dark in [false, true] {
        setDark(dark)
        Thread.sleep(forTimeInterval: 4)
        let theme = sh("defaults read -g AppleIconAppearanceTheme 2>&1")
        let a = pixels(.aqua), d = pixels(.darkAqua)
        shots["\(dark)-aqua"] = a
        shots["\(dark)-dark"] = d
        say("   \(label) mac=\(dark ? "dark" : "light") theme=\(theme)")
        say("     drawn aqua vs darkAqua: \(diff(a, d))")
        say("     aqua \(mean(a)) / darkAqua \(mean(d))")
    }
    // As Hako draws: the drawing appearance follows the Mac.
    say("   \(label) Hako light vs Hako dark: \(diff(shots["false-aqua"]!, shots["true-dark"]!))")
    setDark(false)
    Thread.sleep(forTimeInterval: 2)
}

/// Presses the radio button with the name under the icon styles.
func pickRadio(_ name: String) {
    guard let radio = styleArea().first(where: {
        $0.2.contains("Role=AXRadioButton")
            && $0.2.range(of: "Description=\(name)( |$)", options: .regularExpression) != nil
            && $0.0.contains("/3/5/")
    }) else { say("   no radio \(name)"); return }
    say("   pick \(name) \(radio.0): \(AXUIElementPerformAction(radio.1, kAXPressAction as CFString).rawValue)")
}

func radios() {
    for e in styleArea() where e.2.contains("Role=AXRadioButton") && e.0.contains("/3/5/") {
        say("   \(e.0) \(e.2)")
    }
}

func drive() {
    say(sh("open 'x-apple.systempreferences:com.apple.Appearance-Settings.extension'; sleep 8; echo opened"))
    say("macOS " + sh("sw_vers -productVersion"))
    for (style, sub) in [("Dark", "Auto"), ("Clear", "Auto"), ("Tinted", "Auto"), ("Tinted", "Dark"), ("Clear", "Light")] {
        say("== \(style) \(sub)")
        pressStyle(style)
        Thread.sleep(forTimeInterval: 3)
        pickRadio(sub)
        Thread.sleep(forTimeInterval: 3)
        radios()
        measure("\(style) \(sub)")
    }
    // Back to how a runner starts.
    pressStyle("Dark"); Thread.sleep(forTimeInterval: 2); pickRadio("Always")
    pressStyle("Clear"); Thread.sleep(forTimeInterval: 2); pickRadio("Dark")
    pressStyle("Tinted"); Thread.sleep(forTimeInterval: 2); pickRadio("Light")
    pressStyle("Default")
    Thread.sleep(forTimeInterval: 2)
    say("done")
    exit(0)
}

let app = NSApplication.shared
app.setActivationPolicy(.accessory)
Thread.detachNewThread(drive)
app.run()
