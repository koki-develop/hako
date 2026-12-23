import CoreGraphics
import Foundation
import HakoDriver
import Testing

/// Not for merge: the settings a person made in the Hako of the last release stay
/// once the next one has taken its place. `HAKO_APP` is the old one, in
/// /Applications. `PROBE_NEXT` names the next one, to put there by hand, or is
/// empty where the old one is to update itself from the release.
extension Checks {
    @Suite struct Probe {
        @Test("the settings stay") func settingsStay() async throws {
            let environment = ProcessInfo.processInfo.environment
            let next = environment["PROBE_NEXT"] ?? ""
            let version = environment["PROBE_NEW"] ?? ""
            let chosen = Pressed.controlOptionK
            try? StartAtLogin.remove()
            try await withHako(["--login"]) { hako in
                // An open window holds the update back.
                try await WayIn.menuBar.open(hako)
                try await startChoosing(hako)
                try await chosen.press()
                try await waitHotkey(chosen.name, hako)
                try await SettingsWindow.pressLaunchAtLogin(in: hako)
                try await waitLaunchAtLogin(true, hako, "the switch is pressed")
                try await Keyboard.press(.w, .maskCommand)
                try await SettingsWindow.waitClosed(hako, "Command+W closes the settings")
                try await checkOpens(chosen, hako)
                try checkStillOld()
                let kept = try defaults()
                say("--- kept by the old one:\n\(kept)")

                if next.isEmpty {
                    try await hako.waitReplaced(
                        "the old Hako updates itself", timeout: .seconds(180))
                    let there = try HakoApp.version()
                    try check(there == version, "it is Hako \(there), not \(version)")
                    try await checkStayed(hako, chosen)
                } else {
                    hako.stop()
                    let place = try HakoApp.path()
                    try FileManager.default.removeItem(atPath: place)
                    try FileManager.default.copyItem(atPath: next, toPath: place)
                    let new = try await Hako.start(["--updated"])
                    defer { new.stop() }
                    try await checkStayed(new, chosen)
                }
                let stayed = try defaults()
                say("--- kept by the new one:\n\(stayed)")
            }
        }
    }
}

private func checkStillOld() throws {
    let old = ProcessInfo.processInfo.environment["PROBE_OLD"] ?? ""
    let there = try HakoApp.version()
    try check(there == old, "the settings were made in Hako \(there), not \(old)")
}

private func defaults() throws -> String {
    try run("/usr/bin/defaults", ["read", try HakoApp.identifier()])
}

private func checkStayed(_ hako: Hako, _ chosen: Pressed) async throws {
    try await Record.wait(
        for: "the new Hako listens for the hotkeys", in: hako,
        lines: "registered the global hotkeys", count: 2)
    try await Record.wait(
        for: "the page of the launcher is ready", in: hako,
        lines: "the launcher's page has drawn", count: 2)
    try await checkOpens(chosen, hako)
    say("ok: \(chosen.name) opens the launcher of the new Hako")
    try await Pressed.optionSpace.press()
    try await holds("Option+Space does not", in: hako, for: .seconds(2)) {
        Launcher.windows(of: hako).isEmpty
    }
    try await WayIn.menuBar.open(hako)
    try await waitHotkey(chosen.name, hako)
    try await waitLaunchAtLogin(true, hako, "Hako is the new one")
    say("ok: the settings show \(chosen.name), and that Hako is started at login")
    try await SettingsWindow.show(.apps, in: hako)
    let apps = SettingsWindow.apps(in: hako)
    say("ok: the settings of the new Hako list \(apps.count) apps, the first \(apps[0])")
}
