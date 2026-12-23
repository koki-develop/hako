import Foundation
import HakoDriver
import Testing

/// Who signs Hako, by whose name System Settings lists the file of an older one.
private let developer = "Koki Sato"

extension Checks {
    /// Starting at login when it is changed outside Hako, and what an older Hako
    /// left of it.
    @Suite struct LoginItem {
        @Test("taken off the list of macOS, the open settings say so once in front, and turn it on")
        func takenOff() async throws {
            try await withHako(["--login"] + japanese) { hako in
                try await WayIn.menuBar.open(hako)
                try await SettingsWindow.pressLaunchAtLogin(in: hako)
                try await waitLaunchAtLogin(true, hako, "the switch is pressed")
                try Desktop.activateFinder()
                try await wait(for: "the Finder is in front", in: hako) {
                    !SettingsWindow.isInFront(hako)
                }
                try StartAtLogin.remove()
                try hako.openAgain()
                try await waitLaunchAtLogin(false, hako, "the settings are in front again")
                try await SettingsWindow.waitInFront(hako, "opening Hako brings them forward")
                try await SettingsWindow.pressLaunchAtLogin(in: hako)
                try await waitLaunchAtLogin(true, hako, "the switch is pressed again")
            }
        }

        @Test("what an older Hako had macOS start goes on being started, without its file")
        func carriedOver() async throws {
            let before = { try await OldLoginItem.write() }
            try await withHako(["--login"] + japanese, before: before) { hako in
                try await wait(for: "the file of the older Hako is gone", in: hako) {
                    !OldLoginItem.isThere
                }
                try await WayIn.menuBar.open(hako)
                try await waitLaunchAtLogin(true, hako, "Hako took over from an older one")
            }
        }

        @Test("what was switched off of an older Hako in System Settings stays off until turned on")
        func switchedOff() async throws {
            let before = { try await OldLoginItem.write() }
            try await withOldLoginItemOff {
                try await withHako(["--login"] + japanese, before: before) { hako in
                    try await wait(for: "the file of the older Hako is gone", in: hako) {
                        !OldLoginItem.isThere
                    }
                    try await WayIn.menuBar.open(hako)
                    try await waitLaunchAtLogin(false, hako, "Hako took over from an older one")
                    try await SettingsWindow.pressLaunchAtLogin(in: hako)
                    try await waitLaunchAtLogin(true, hako, "the switch is pressed")
                }
            }
        }

        @Test("moved to another folder, Hako goes on being started at login")
        func moved() async throws {
            let folder = FileManager.default.homeDirectoryForCurrentUser
                .appending(path: "Applications/hako-check")
            defer { try? FileManager.default.removeItem(at: folder) }
            let elsewhere = folder.appending(path: "elsewhere")
            try FileManager.default.createDirectory(
                at: elsewhere, withIntermediateDirectories: true)
            let from = folder.appending(path: "Hako.app")
            let to = elsewhere.appending(path: "Hako.app")
            try FileManager.default.copyItem(at: try HakoApp.bundle().bundleURL, to: from)
            try await HakoApp.$other.withValue(from.path) {
                try await withHako(["--login"] + japanese) { hako in
                    try await WayIn.menuBar.open(hako)
                    try await SettingsWindow.pressLaunchAtLogin(in: hako)
                    try await waitLaunchAtLogin(true, hako, "the switch is pressed")
                    hako.stop()
                    try FileManager.default.moveItem(at: from, to: to)
                    // What follows the check looks for it where it was.
                    defer { try? FileManager.default.moveItem(at: to, to: from) }
                    try await HakoApp.$other.withValue(to.path) {
                        let moved = try await Hako.start(["--login"] + japanese)
                        defer { moved.stop() }
                        try await WayIn.menuBar.open(moved)
                        try await waitLaunchAtLogin(true, moved, "Hako is in another folder")
                    }
                }
            }
        }
    }
}

/// Runs the check with the file of an older Hako switched off in System
/// Settings, which macOS remembers when the file is gone, and switches it on
/// again afterwards for the checks that follow.
private func withOldLoginItemOff(_ body: () async throws -> Void) async throws {
    try await OldLoginItem.write()
    try await SystemSettings.setBackground(developer, false)
    let outcome: Result<Void, any Error>
    do {
        outcome = .success(try await body())
    } catch {
        outcome = .failure(error)
    }
    try await OldLoginItem.write()
    try await SystemSettings.setBackground(developer, true)
    try OldLoginItem.remove()
    try outcome.get()
}
