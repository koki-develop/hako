import AppKit
import ApplicationServices
import Foundation
import HakoDriver
import Testing

private func ms() -> Int { Int(Date().timeIntervalSince1970 * 1000) }
private func note(_ words: String) { say("PROBE \(ms()) \(words)") }

extension Checks {
    @Suite struct Probe {
        @Test("p1 covered by System Settings")
        func p1settings() async throws {
            try await withWindow { hako in
                try run(
                    "/usr/bin/open",
                    [
                        "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"
                    ])
                try await wait(for: "System Settings has a window") {
                    ProbeTools.settings() != nil
                }
                try await pause(.seconds(3))
                let area = try await Desktop.usableArea()
                if ProbeTools.settings() != nil {
                    note("settings at first \(ProbeTools.frame())")
                    ProbeTools.set(area)
                    try await pause(.seconds(1))
                    note("settings as large as it gets \(ProbeTools.frame()) of \(area)")
                    let hakoFrame = try PermissionsWindow.frame(of: hako)
                    let size = ProbeTools.frame().size
                    ProbeTools.set(
                        CGRect(
                            x: hakoFrame.midX - size.width / 2, y: area.minY, width: size.width,
                            height: size.height))
                    try await pause(.seconds(1))
                    note(
                        "settings \(ProbeTools.frame()) hako \(hakoFrame) covers"
                            + " \(ProbeTools.frame().contains(hakoFrame))")
                }
                note("windows\n\(Evidence.onScreenWindows())")
                try await pause(.seconds(30))
                try Permission.give()
                note("given while System Settings is over it")
                try await pause(.seconds(8))
                try SystemSettings.quit()
                note("System Settings is gone")
                await switched(hako)
            }
        }

        @Test("p2 covered whole by another app, given, and seen again")
        func p2covered() async throws {
            try await withWindow { hako in
                try TextEdit.place(try await Desktop.usableArea())
                try TextEdit.activate()
                try await TextEdit.waitInFront(in: hako)
                note(
                    "covered: \(try TextEdit.frame()) hako \(try PermissionsWindow.frame(of: hako))"
                )
                try await pause(.seconds(40))
                try Permission.give()
                note("given while covered")
                try await pause(.seconds(8))
                try TextEdit.place(CGRect(x: 0, y: 500, width: 300, height: 200))
                note("seen again")
                await switched(hako)
            }
        }

        @Test("p3 many quick turns off and on")
        func p3turns() async throws {
            try await withWindow { hako in
                try Permission.give()
                try await Record.wait(for: "given", in: hako, lines: "others now: All")
                let end = Date().addingTimeInterval(110)
                var round = 0
                while Date() < end {
                    round += 1
                    let nones = try Record.count("others now: None")
                    let alls = try Record.count("others now: All")
                    try Permission.turnOff()
                    let off = ms()
                    let saw = await seen("others now: None", more: nones)
                    // From at once to a second later.
                    try await pause(.milliseconds((round % 5) * 200))
                    try Permission.give()
                    let on = ms()
                    let back = await seen("others now: All", more: alls)
                    note(
                        "round \(round): off seen \(saw) \(on - off) on seen \(back) after"
                            + " \(ms() - on)")
                    if !saw || !back {
                        note("the row: \(row())")
                        note(tail(system("process == \"tccd\" AND eventMessage CONTAINS \"hako\"")))
                    }
                }
            }
        }

        @Test("p4 in front and still")
        func p4front() async throws {
            try await withWindow { hako in
                try await pause(.seconds(45))
                try Permission.give()
                note("given in front")
                await switched(hako)
            }
        }

        @Test("p5 seen beside another app in front")
        func p5beside() async throws {
            try await withWindow { hako in
                try TextEdit.place(CGRect(x: 0, y: 560, width: 300, height: 150))
                try TextEdit.activate()
                try await TextEdit.waitInFront(in: hako)
                note("TextEdit is in front beside it")
                try await pause(.seconds(60))
                try Permission.give()
                note("given beside")
                await switched(hako)
            }
        }

        @Test("p6 opened many times")
        func p6opened() async throws {
            try await withWindow { hako in
                for round in 1...18 {
                    try PermissionsWindow.close(hako)
                    try await PermissionsWindow.waitClosed(hako, "closed \(round)")
                    let before = try Record.count("probe [0-9]+ asked")
                    try await Keyboard.press(.v, [.maskShift, .maskCommand])
                    try await PermissionsWindow.waitInFront(hako, "opened \(round)")
                    try await pause(.seconds(5))
                    note("round \(round): asked \(try Record.count("probe [0-9]+ asked") - before)")
                }
            }
        }
    }
}

private func withWindow(_ body: (Hako) async throws -> Void) async throws {
    try Permission.forget()
    defer { try? Permission.forget() }
    try await withHako(japanese + ["--login"], start: .opened) { hako in
        try await Record.wait(
            for: "Hako listens for its hotkeys", in: hako, lines: "registered the global hotkeys")
        try await Record.wait(
            for: "the history is open", in: hako, lines: "opened the clipboard history")
        try await TextEdit.typeInEmptyDocument("1")
        try await Keyboard.press(.v, [.maskShift, .maskCommand])
        try await PermissionsWindow.waitInFront(hako, "the permissions show")
        note("the window shows")
        try await body(hako)
        note(
            tail(
                system(
                    "process == \"hako\" AND subsystem == \"com.apple.WebKit\" AND"
                        + " (eventMessage CONTAINS \"updateThrottleState\" OR eventMessage CONTAINS"
                        + " \"visibility state changed\" OR eventMessage CONTAINS \"uspen\")")))
    }
}

/// Waits until the switch is on, looking often, and says when.
private func switched(_ hako: Hako) async {
    let start = ms()
    while ms() - start < 30_000 {
        if PermissionsWindow.switches(of: hako) == [true] {
            note("the switch is on after \(ms() - start) ms")
            return
        }
        try? await Task.sleep(for: .milliseconds(50))
    }
    note("the switch is NOT on: \(PermissionsWindow.switches(of: hako))")
}

private func seen(_ words: String, more than: Int) async -> Bool {
    let start = ms()
    while ms() - start < 30_000 {
        if ((try? Record.count(words)) ?? 0) > than { return true }
        try? await Task.sleep(for: .milliseconds(30))
    }
    return false
}

private func row() -> String {
    (try? run(
        "/usr/bin/sudo",
        [
            "/usr/bin/sqlite3", "/Library/Application Support/com.apple.TCC/TCC.db",
            "select client, auth_value, last_modified from access"
                + " where service = 'kTCCServiceAccessibility'",
        ])) ?? "?"
}

private func system(_ predicate: String) -> String {
    (try? run(
        "/usr/bin/sudo",
        [
            "/usr/bin/log", "show", "--last", "2m", "--style", "compact", "--info", "--debug",
            "--predicate", predicate,
        ])) ?? "no log"
}

private func tail(_ text: String) -> String {
    text.split(separator: "\n").suffix(70).map { String($0.prefix(260)) }.joined(separator: "\n")
}
