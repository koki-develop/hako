import CoreGraphics
import Foundation
import HakoDriver
import Testing

/// The version of the old Hako.
private let old = UpdateServer.oldVersion

/// Longer than Hako has to be left alone before it updates itself: a minute,
/// and the 10 seconds until it looks again.
private let leftAlone: Duration = .seconds(80)

extension Checks {
    /// An old Hako in /Applications updates itself to the Hako under check.
    /// `check-update.sh` runs these, as they need that old Hako.
    @Suite struct Update {
        /// TextEdit is what the user is typing in meanwhile.
        @Test("the item in the menu bar updates Hako, which goes on without taking the keyboard")
        func fromTheMenuBar() async throws {
            try await withOldHako { hako, server in
                try await TextEdit.typeInEmptyDocument("1")
                try await update(hako, to: server.version)
                try await checkGoesOn(hako, server.version)
            }
        }

        @Test("left alone, Hako updates itself and goes on without taking the keyboard")
        func byItself() async throws {
            try await withOldHako { hako, server in
                try await waitFound(hako, server.version)
                try await TextEdit.typeInEmptyDocument("1")
                try await holds(
                    "the old Hako is left as it is until a minute after the last key", in: hako,
                    for: .seconds(50)
                ) {
                    try HakoApp.version() == old
                }
                try await hako.waitReplaced("Hako updates itself with nothing pressed")
                try await checkGoesOn(hako, server.version)
            }
        }

        @Test("Hako does not update itself while a window of it is open")
        func notWhileInUse() async throws {
            try await withOldHako { hako, server in
                try await waitFound(hako, server.version)
                try await MenuBar.choose("設定…", in: hako)
                try await SettingsWindow.waitInFront(hako, "the settings show in front")
                try await holds("the old Hako is left as it is", in: hako, for: leftAlone) {
                    try HakoApp.version() == old
                }
                try SettingsWindow.close(hako)
                try await hako.waitReplaced("Hako updates itself once its window is closed")
                try checkVersion(server.version)
            }
        }

        @Test("an update that fails by itself is told to nobody")
        func failsByItself() async throws {
            try await withOldHako(.newer, .altered) { hako, server in
                try await waitFailure(hako)
                try await holds("no dialog says so", in: hako, for: .seconds(4)) {
                    try Desktop.alerts().isEmpty
                }
                try checkStillOld(hako)
                try checkOffered(try await MenuBar.look(hako), server.version)
            }
        }

        /// Where the user cannot write, the updater has macOS ask for the password
        /// of an administrator.
        @Test("Hako does not ask for a password by itself, and marks its icon instead")
        func whereAPasswordIsNeeded() async throws {
            // Not in $TMPDIR, for the reason in check-update.sh.
            let folder = FileManager.default.homeDirectoryForCurrentUser
                .appending(path: "hako-not-writable")
            try FileManager.default.createDirectory(
                at: folder, withIntermediateDirectories: false)
            defer {
                _ = try? run("/bin/chmod", ["755", folder.path])
                try? FileManager.default.removeItem(at: folder)
            }
            let app = folder.appending(path: "Hako.app").path
            try install(at: app)
            try run("/bin/chmod", ["555", folder.path])
            try await HakoApp.$other.withValue(app) {
                try await withOldHako(.same, installed: false) { hako, server in
                    try await Record.wait(
                        for: "Hako finds no newer version at the start", in: hako,
                        lines: "found no newer Hako")
                    let plain = try await Icon(of: hako)
                    server.offer(.newer)
                    try await ask(
                        hako, isTold: "Hako v\(server.version) があります", "アップデート", "あとで")
                    try await press("あとで", hako)
                    try checkOffered(try await MenuBar.look(hako), server.version)
                    try checkMark(plain, try await Icon(of: hako))
                    try await holds(
                        "Hako does not try to update itself", in: hako, for: leftAlone
                    ) {
                        try Record.count("updating to Hako") == 0
                    }
                    try checkStillOld(hako)
                }
            }
        }

        @Test("a Hako started at login goes on running once it has updated itself")
        func startedAtLogin() async throws {
            defer { LoginItem.remove() }
            try await withOldHako(start: .launchd) { hako, server in
                try await update(hako, to: server.version)
                LoginItem.remove()
                try await holds(
                    "the new Hako is not stopped with the job that started the old one", in: hako,
                    for: .seconds(4)
                ) { true }
            }
        }

        @Test("asked for an update, Hako says what it found, and あとで leaves all as it was")
        func askedByHand() async throws {
            try await withOldHako(.same) { hako, server in
                try await Record.wait(
                    for: "Hako finds no newer version at the start", in: hako,
                    lines: "found no newer Hako")
                let plain = try await Icon(of: hako)

                try await ask(hako, isTold: "Hako は最新です", "[OK]")
                try await press("OK", hako)

                server.offer(.nothing)
                try await ask(hako, isTold: "アップデートを確認できません", "[OK]")
                try await press("OK", hako)

                server.offer(.newer)
                try await ask(hako, isTold: "Hako v\(server.version) があります", "アップデート", "あとで")
                try await press("あとで", hako)

                try checkOffered(try await MenuBar.look(hako), server.version)
                try checkNoMark(plain, try await Icon(of: hako))
                try checkStillOld(hako)
            }
        }

        @Test("アップデート in the answer to who asked updates Hako")
        func fromTheAnswer() async throws {
            try await withOldHako { hako, server in
                try await waitFound(hako, server.version)
                try await ask(hako, isTold: "Hako v\(server.version) があります", "アップデート", "あとで")
                try await press("アップデート", hako)
                try await hako.waitReplaced("アップデート in the dialog updates Hako")
                try checkVersion(server.version)
            }
        }

        @Test(
            "a download that is not what was signed leaves the old Hako as it was",
            arguments: [UpdateServer.Download.altered, .cut, .stalled, .gone])
        func badDownload(_ download: UpdateServer.Download) async throws {
            try await withOldHako(.newer, download) { hako, server in
                try await failToUpdate(hako, to: server.version)
            }
        }

        /// As when Hako is opened in the disk image it comes in.
        @Test("a Hako where nothing can be written to stays as it was")
        func whereNothingCanBeWritten() async throws {
            guard let mounted = ProcessInfo.processInfo.environment["HAKO_OLD_APP"] else {
                throw CheckFailure("HAKO_OLD_APP names no old Hako")
            }
            try await HakoApp.$other.withValue(mounted) {
                try await withOldHako(installed: false) { hako, server in
                    try await failToUpdate(hako, to: server.version)
                }
            }
        }
    }
}

private func updateItem(_ version: String) -> String {
    "アップデート（v\(version)）"
}

/// Puts the old Hako in /Applications and starts it, as at login, with an
/// update offered to it.
private func withOldHako(
    _ offer: UpdateServer.Offer = .newer, _ download: UpdateServer.Download = .whole,
    start: Start = .executable, installed: Bool = true,
    _ body: (Hako, UpdateServer) async throws -> Void
) async throws {
    try HakoApp.requireCI()
    // What a check that failed may have left: a Hako it did not follow, and
    // the dialogs of one, which outlive it.
    // The first check finds no app there at all.
    try? Hako.killAll()
    _ = try? run("/usr/bin/pkill", ["UserNotificationCenter"])
    if installed {
        try install(at: try HakoApp.path())
    }
    let server = try UpdateServer(offer, download)
    try await server.start()
    defer { server.stop() }
    try await withHako(["--login"], start: start) { hako in
        try await body(hako, server)
    }
}

private func install(at to: String) throws {
    guard let from = ProcessInfo.processInfo.environment["HAKO_OLD_APP"] else {
        throw CheckFailure("HAKO_OLD_APP names no old Hako")
    }
    if FileManager.default.fileExists(atPath: to) {
        try FileManager.default.removeItem(atPath: to)
    }
    try FileManager.default.copyItem(atPath: from, toPath: to)
}

private func waitFound(_ hako: Hako, _ version: String) async throws {
    try await Record.wait(
        for: "Hako finds the newer version at the start", in: hako,
        lines: "found Hako \(NSRegularExpression.escapedPattern(for: version))")
}

/// Chooses the update in the menu once Hako has found it.
private func chooseUpdate(_ hako: Hako, _ version: String) async throws {
    try await waitFound(hako, version)
    try await MenuBar.choose(updateItem(version), in: hako)
}

private func update(_ hako: Hako, to version: String) async throws {
    try await chooseUpdate(hako, version)
    try await hako.waitReplaced("the new Hako runs in the place of the old one")
}

/// Checks that the new Hako has taken the place of the old one, with "1" typed
/// in TextEdit before.
private func checkGoesOn(_ hako: Hako, _ version: String) async throws {
    try checkVersion(version)
    try run(
        "/usr/bin/codesign", ["--verify", "--deep", "--strict", try HakoApp.bundle().bundlePath])
    say("ok: the app is Hako \(version), with its signature intact")

    try await Record.wait(
        for: "the new Hako listens for Option+Space", in: hako,
        lines: "registered the global hotkeys", count: 2)
    try await holds("the new Hako does not show the launcher", in: hako, for: .seconds(4)) {
        Launcher.windows(of: hako).isEmpty
    }
    try await Keyboard.type("2")
    try await TextEdit.wait(toHold: "12", in: hako, "TextEdit still has the keyboard")
    try await Keyboard.optionSpace()
    try await Launcher.waitShown(hako, "Option+Space shows the launcher of the new Hako")
    try await Keyboard.optionSpace()
    try await Launcher.waitHidden(hako, "Option+Space hides it")
    let items = try await MenuBar.look(hako)
    try check(
        !items.contains { $0.title == updateItem(version) },
        "the new Hako offers the version it is: \(items)")
    say("ok: the new Hako does not offer the version it is")
}

/// Chooses the update, which fails, and checks that nothing changed but what
/// the user is told.
private func failToUpdate(_ hako: Hako, to version: String) async throws {
    try await chooseUpdate(hako, version)
    // A download that stalls is given up after 30 seconds.
    try await waitAlert(
        hako, "アップデートできませんでした", "Hako は今のバージョンのまま使えます。", "[OK]", timeout: .seconds(60))
    try await press("OK", hako)
    try await waitFailure(hako)
    try checkStillOld(hako)
    try checkOffered(try await MenuBar.look(hako), version)
    try await Keyboard.optionSpace()
    try await Launcher.waitShown(hako, "Option+Space still shows the launcher")
}

private func waitFailure(_ hako: Hako) async throws {
    try await Record.wait(
        for: "the record says why the update failed", in: hako,
        lines: "\\[ERROR\\]\\[hako_lib::updates\\] failed to update to Hako")
}

/// Checks that the menu starts with the update, which can be chosen.
private func checkOffered(_ items: [MenuBar.Item], _ version: String) throws {
    try check(
        items.first.map { $0.title == updateItem(version) && $0.isEnabled } == true,
        "the menu does not start with an update to choose: \(items)")
}

/// Checks which Hako is where the one under check was started from.
private func checkVersion(_ version: String) throws {
    let there = try HakoApp.version()
    try check(there == version, "the app is Hako \(there), not \(version)")
}

private func checkStillOld(_ hako: Hako) throws {
    try check(hako.isRunning, "the old Hako is no longer running")
    try checkVersion(old)
    try run(
        "/usr/bin/codesign", ["--verify", "--deep", "--strict", try HakoApp.bundle().bundlePath])
    say("ok: the old Hako runs, and is as it was")
}

private func ask(_ hako: Hako, isTold words: String...) async throws {
    try await MenuBar.choose("アップデートを確認…", in: hako)
    try await waitAlert(hako, words)
}

private func waitAlert(_ hako: Hako, _ words: String..., timeout: Duration = patience) async throws
{
    try await waitAlert(hako, words, timeout: timeout)
}

/// Waits for one dialog that has all the words.
private func waitAlert(_ hako: Hako, _ words: [String], timeout: Duration = patience) async throws {
    try await wait(
        for: "a dialog says \(words.joined(separator: " "))", in: hako, timeout: timeout,
        seen: "the dialogs: \((try? Desktop.alerts()) ?? "could not be read")"
    ) {
        let alerts = try Desktop.alerts().split(separator: "\n")
        return alerts.count == 1 && words.allSatisfy(alerts[0].contains)
    }
}

/// Presses the button of the dialog, and waits until it is gone.
private func press(_ button: String, _ hako: Hako) async throws {
    try Desktop.press(button)
    try await wait(for: "\(button) closes the dialog", in: hako) {
        try Desktop.alerts().isEmpty
    }
}

/// A picture of the screen, and where the icon in the menu bar is on it.
private struct Icon {
    let picture: Picture
    let frame: CGRect

    init(of hako: Hako) async throws {
        try await Pointer.park()
        guard let frame = MenuBar.iconFrame(of: hako) else {
            throw CheckFailure("Hako has no icon in the menu bar")
        }
        self.frame = frame
        picture = try Picture.screen()
    }

    /// How many pixels in the part of the icon differ from the other picture of
    /// it.
    func changed(from other: Icon, in part: CGRect) -> Int {
        zip(picture.luminances(in: part), other.picture.luminances(in: part))
            .filter { abs($0 - $1) > 0.1 }.count
    }
}

/// The mark is a dot at the upper right of the icon, and the lower half of the
/// icon stays as it is.
private func checkMark(_ plain: Icon, _ marked: Icon) throws {
    let frame = marked.frame
    try check(frame == plain.frame, "the icon moved from \(plain.frame) to \(frame)")
    let (width, height) = (frame.width / 2, frame.height / 2)
    let corner = marked.changed(
        from: plain, in: CGRect(x: frame.midX, y: frame.minY, width: width, height: height))
    let below = marked.changed(
        from: plain, in: CGRect(x: frame.minX, y: frame.midY, width: frame.width, height: height))
    try check(
        corner >= 15 && below == 0,
        "the icon has no mark at its upper right: \(corner) pixels changed there, and \(below) in"
            + " its lower half")
    say("ok: the icon has a mark at its upper right")
}

private func checkNoMark(_ before: Icon, _ now: Icon) throws {
    let changed = now.changed(from: before, in: now.frame)
    try check(
        now.frame == before.frame && changed == 0,
        "the icon changed: \(changed) pixels, from \(before.frame) to \(now.frame)")
    say("ok: the icon has no mark")
}
