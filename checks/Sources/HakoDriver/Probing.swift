import AppKit
import ApplicationServices
import Foundation
import ServiceManagement

/// A probe, not for merge.
public enum Probing {
    /// Why the switch of the settings reads as it does.
    public static func switchReading(_ hako: Hako) -> String {
        func read(_ element: AXUIElement, _ name: String) -> (AnyObject?, AXError) {
            var value: AnyObject?
            let error = AXUIElementCopyAttributeValue(element, name as CFString, &value)
            return (value, error)
        }
        let app = AXUIElementCreateApplication(hako.pid)
        let (children, error) = read(app, "AXChildren")
        guard let children = children as? [AXUIElement] else {
            return "no children of the app (\(error.rawValue))"
        }
        let titles = children.map { read($0, "AXTitle") }
        guard let index = titles.firstIndex(where: { $0.0 as? String == SettingsWindow.title })
        else {
            return "no window: "
                + titles.map { "\($0.0 as? String ?? "nil")(\($0.1.rawValue))" }.joined(
                    separator: ",")
        }
        guard let box = Accessibility.find("AXCheckBox", in: children[index]) else {
            let (below, error) = read(children[index], "AXChildren")
            return "no switch: \((below as? [AXUIElement])?.count ?? -1) below (\(error.rawValue))"
        }
        let enabled = read(box, "AXEnabled")
        let value = read(box, "AXValue")
        return "enabled \(enabled.0 as? Bool as Any) (\(enabled.1.rawValue))"
            + " value \((value.0 as? NSNumber) as Any) (\(value.1.rawValue))"
    }

    /// Opens the pane, presses the switch once it is there, looking each `every`,
    /// and says each change of it.
    public static func background(_ name: String, _ on: Bool, every: Duration) async throws -> Bool
    {
        let began = Recording.now()
        func at() -> String { String(format: "%.3f", Recording.now() - began) }
        func find() -> AXUIElement? {
            guard
                let app = NSRunningApplication.runningApplications(
                    withBundleIdentifier: "com.apple.systempreferences"
                ).first
            else { return nil }
            var queue = [AXUIElementCreateApplication(app.processIdentifier)]
            var looked = 0
            while !queue.isEmpty, looked < 5000 {
                let next = queue.removeFirst()
                looked += 1
                if Accessibility.attribute(next, "AXIdentifier") as? String
                    == "background-switch-\(name)",
                    Accessibility.attribute(next, "AXSubrole") as? String == "AXSwitch"
                {
                    return next
                }
                queue.append(contentsOf: Accessibility.children(next))
            }
            return nil
        }
        func say2(_ found: AXUIElement?) -> String {
            guard let found else { return "gone" }
            let value = Accessibility.attribute(found, "AXValue") as? NSNumber
            let enabled = Accessibility.attribute(found, "AXEnabled") as? Bool
            return
                "value \(value.map { "\($0)" } ?? "nil") enabled \(enabled.map { "\($0)" } ?? "nil")"
                + " y \(Int(Accessibility.frame(found).minY))"
        }
        try run(
            "/usr/bin/open", ["x-apple.systempreferences:com.apple.LoginItems-Settings.extension"])
        var found = find()
        while found == nil, Recording.now() - began < 30 {
            try await pause(every)
            found = find()
        }
        guard let first = found else {
            say("probe-bg: no switch in 30 s")
            return false
        }
        var last = say2(first)
        say("probe-bg: \(at()) there: \(last), status \(OldLoginItem.probed)")
        let result = AXUIElementPerformAction(first, kAXPressAction as CFString)
        say("probe-bg: \(at()) pressed: \(result.rawValue)")
        let pressed = Recording.now()
        var right: Double?
        while Recording.now() - pressed < 8 {
            let now = find()
            let reads = say2(now) + ", status \(OldLoginItem.probed)"
            if reads != last {
                say("probe-bg: \(at()) \(reads)")
                last = reads
            }
            let value = now.flatMap {
                (Accessibility.attribute($0, "AXValue") as? NSNumber)?.boolValue
            }
            if value == on {
                if right == nil { right = Recording.now() }
            } else {
                right = nil
            }
            if let right, Recording.now() - right > 2.5 { break }
            try await pause(.milliseconds(30))
        }
        say("probe-bg: \(right == nil ? "LOST" : "done") \(on ? "on" : "off")")
        if right == nil {
            let log =
                (try? run(
                    "/usr/bin/log",
                    [
                        "show", "--last", "20s", "--style", "compact", "--predicate",
                        "process == \"backgroundtaskmanagementd\" OR process == \"LoginItems\"",
                    ])) ?? "no log"
            say(log.split(separator: "\n").suffix(80).joined(separator: "\n"))
        }
        return right != nil
    }

    /// Takes pictures one after the other for so long, and says which failed.
    public static func shots(_ what: String, for seconds: Double) {
        let began = Recording.now()
        var (all, failed) = (0, 0)
        let file = FileManager.default.temporaryDirectory.appending(path: "probe-shot.png")
        while Recording.now() - began < seconds {
            let at = Recording.now() - began
            all += 1
            do {
                try Screen.shootAll(to: file)
            } catch {
                failed += 1
                say(String(format: "probe-shot: %@ failed at %.3f: ", what, at) + "\(error)")
            }
        }
        say("probe-shot: \(what): \(failed) of \(all) failed")
    }
}

extension OldLoginItem {
    static var probed: Int { status.rawValue }
    public static func writeFile() async throws {
        try FileManager.default.createDirectory(
            at: file.deletingLastPathComponent(), withIntermediateDirectories: true)
        try job(["--login"]).write(to: file)
        try await wait(for: "macOS notices the file of an older Hako") {
            [.enabled, .requiresApproval].contains(status)
        }
    }
    public static var isOn: Bool { status == .enabled }
}
