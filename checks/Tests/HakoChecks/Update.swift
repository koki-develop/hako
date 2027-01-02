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
        @Test(
            "the item in the menu bar updates Hako, which goes on with the clipboard history and without taking the keyboard"
        )
        func fromTheMenuBar() async throws {
            // The new Hako is opened by macOS, and has what it allows Hako alone. It
            // is given once the old one is there, which says what Hako is called.
            defer { try? Permission.control.forget() }
            let before = { try Permission.control.give() }
            try await withOldHako(before: before) { hako, server in
                try await Record.wait(
                    for: "the history is open", in: hako, lines: "opened the clipboard history")
                try await copy("before")
                try await TextEdit.typeInEmptyDocument("1")
                // Then the rest takes less than a second.
                try await Record.wait(
                    for: "Hako has downloaded the update by itself", in: hako,
                    lines: "downloaded Hako")
                var chosen = 0.0
                let looks = try await IconLook.film(of: hako) { _ in
                    chosen = try await update(hako, to: server.version)
                }
                try checkMoved(looks, onceAfter: chosen)
                try await checkGoesOn(hako, server.version)
                try await openHistory(hako, listing: ["before"])
            }
        }

        @Test(
            "the icon moves while Hako updates for the user, also with the menu open",
            arguments: [false, true])
        func iconMoves(reduceMotion: Bool) async throws {
            let look = MacLook(
                .light, .black, reduceTransparency: true, reduceMotion: reduceMotion)
            try await withOldHako(.newer, .held, look: look) { hako, server in
                try await waitFound(hako, server.version)
                let looks = try await IconLook.film(of: hako) { film in
                    try await MenuBar.choose(updateItem(server.version), in: hako)
                    try await wait(for: "the icon moves", in: hako, seen: "\(film.laps) laps") {
                        film.laps >= 2
                    }
                    let items = try await MenuBar.open(hako)
                    try check(
                        items.first.map { $0.title == "アップデート中…" && !$0.isEnabled } == true,
                        "the menu does not start with the update on its way: \(items)")
                    let laps = film.laps
                    try await wait(
                        for: "the icon goes on with the menu open", in: hako,
                        seen: "\(film.laps) laps"
                    ) { film.laps >= laps + 2 }
                    try check(MenuBar.isOpen(hako), "the menu closed before the update ended")
                    server.release()
                    try await hako.waitReplaced("the update ends with the menu open")
                }
                try checkMoved(looks, reduceMotion: reduceMotion)
                try checkVersion(server.version)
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

        /// A Hako from before the user could turn the AI features off had Bots running with
        /// nothing said of it: the old Hako here has them, and then not the word that they
        /// are on.
        @Test("nothing of the Bots runs after an update until the user turned them on")
        func leavesNoBotRunning() async throws {
            let asked = FileManager.default.temporaryDirectory.appending(path: "asked-\(UUID())")
            let input = #"{"command":"touch \#(asked.path)","description":"Make a file"}"#
            let server = try ModelServer(
                saying: "Fine, thanks.",
                uses: [.init(when: "make a file", tool: "Bash", input: input)])
            try await server.start()
            defer { server.stop() }
            var talked: TalkedBefore?
            defer { try? talked?.restore() }
            let before: () async throws -> Void = {
                try AiFeatures.write(on: true)
                talked = try TalkedBefore(["Said before."], did: [], server: server)
            }
            try await withOldHako(before: before) { hako, updates in
                try await Record.wait(
                    for: "Hako listens for Option+Space", in: hako,
                    lines: "registered the global hotkeys")
                try await openBots(hako)
                try await Keyboard.type("make a file")
                try await Keyboard.press(.enter)
                // Claude Code is downloaded first. It runs, and waits for the answer.
                try await waitText(
                    "このコマンドの実行を許可しますか？", hako, "the Bot asks", timeout: .seconds(100))
                try check(!(try AiFeatures.processes().isEmpty), "Claude Code does not run")
                try BotsWindow.close(hako)
                try AiFeatures.forget()

                try await update(hako, to: updates.version)
                try await Record.wait(
                    for: "the new Hako listens for Option+Space", in: hako,
                    lines: "registered the global hotkeys", count: 2)
                try await waitNothingRuns(hako)
                try check(
                    !FileManager.default.fileExists(atPath: asked.path), "the command ran")
                try await holds("nothing starts by itself", in: hako, for: .seconds(10)) {
                    try AiFeatures.processes().isEmpty
                }
                try await pressBots(hako, "Bots Hako 有効化が必要")
                try await AiWindow.waitAsks(hako)
            }
        }

        @Test("an update that fails by itself is told to nobody")
        func failsByItself() async throws {
            try await withOldHako(.newer, .altered) { hako, server in
                hako.expectedErrors = [updateFailed]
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
                        try Record.count(updating) == 0
                    }
                    try checkStillOld(hako)
                }
            }
        }

        @Test(
            "a Hako started at login goes on running, and being started, once it has updated itself"
        )
        func startedAtLogin() async throws {
            defer { OldLoginItem.stop() }
            let before = { try await OldLoginItem.write(on: true) }
            try await withOldHako(start: .launchd, before: before) { hako, server in
                try await update(hako, to: server.version)
                try await wait(for: "macOS starts the new Hako at login", in: hako) {
                    try StartAtLogin.isOn()
                }
                OldLoginItem.stop()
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
                try await ask(hako, isTold: "アップデートの確認に失敗しました", "[OK]")
                try await press("OK", hako)

                server.offer(.newer)
                try await ask(hako, isTold: "Hako v\(server.version) があります", "アップデート", "あとで")
                try await press("あとで", hako)

                try checkOffered(try await MenuBar.look(hako), server.version)
                try checkNoMark(plain, try await Icon(of: hako))
                try checkStillOld(hako)
            }
        }

        @Test("アップデート in the answer to who asked from the launcher updates Hako")
        func fromTheAnswer() async throws {
            try await withOldHako { hako, server in
                try await waitFound(hako, server.version)
                try await chooseInLauncher("アップデートを確認", hako)
                try await waitAlert(
                    hako, ["Hako v\(server.version) があります", "アップデート", "あとで"])
                try await press("アップデート", hako)
                try await hako.waitReplaced("アップデート in the dialog updates Hako")
                try checkVersion(server.version)
            }
        }

        @Test("the item in the launcher updates Hako, and the app before has the keyboard")
        func fromTheLauncher() async throws {
            try await withOldHako { hako, server in
                try await waitFound(hako, server.version)
                try await TextEdit.typeInEmptyDocument("1")
                try await chooseInLauncher(updateItem(server.version), typing: "アップデート", hako)
                try await hako.waitReplaced("アップデート in the launcher updates Hako")
                try await checkGoesOn(hako, server.version)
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
                    try await failToUpdate(hako, to: server.version, marked: true)
                }
            }
        }
    }
}

/// What the record says once Hako starts to update itself.
private let updating = "updating to Hako"

/// What the record says when that fails.
private let updateFailed = "failed to update to Hako"

private func updateItem(_ version: String) -> String {
    "アップデート（v\(version)）"
}

/// Puts the old Hako in /Applications and starts it, as at login, with an
/// update offered to it.
private func withOldHako(
    _ offer: UpdateServer.Offer = .newer, _ download: UpdateServer.Download = .whole,
    start: Start = .executable, installed: Bool = true, look: MacLook? = nil,
    before: () async throws -> Void = {},
    _ body: (Hako, UpdateServer) async throws -> Void
) async throws {
    try HakoApp.requireCI()
    // What a check that failed may have left: a Hako it did not follow. The
    // first check finds no app there at all.
    try? Hako.killAll()
    if installed {
        try install(at: try HakoApp.path())
    }
    let server = try UpdateServer(offer, download)
    try await server.start()
    defer { server.stop() }
    try await withHako(["--login"], look: look, start: start, before: before) { hako in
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

/// Chooses the update in the menu once Hako has found it, and returns when.
@discardableResult
private func chooseUpdate(_ hako: Hako, _ version: String) async throws -> Double {
    try await waitFound(hako, version)
    return try await MenuBar.choose(updateItem(version), in: hako)
}

/// Updates Hako from its menu, and returns when the update was chosen.
@discardableResult
private func update(_ hako: Hako, to version: String) async throws -> Double {
    let chosen = try await chooseUpdate(hako, version)
    try await hako.waitReplaced("the new Hako runs in the place of the old one")
    try check(
        try Record.count(updating) == 1, "the record does not say once that Hako updates itself")
    return chosen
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
/// the user is told. The icon has the mark before and after, or neither.
private func failToUpdate(_ hako: Hako, to version: String, marked: Bool = false) async throws {
    hako.expectedErrors = [updateFailed]
    try await waitFound(hako, version)
    if marked {
        try await Record.wait(
            for: "Hako marks its icon", in: hako, lines: "the menu bar icon: Marked")
    }
    let looks = try await IconLook.film(of: hako) { _ in
        try await chooseUpdate(hako, version)
        // A download that stalls is given up after 30 seconds.
        try await waitAlert(
            hako, "アップデートに失敗しました", "Hako は今のバージョンのまま使えます。", "[OK]", timeout: .seconds(60))
    }
    try checkMoved(looks, marked: marked)
    try check(
        looks.last.map { ($0.dot > 0.5) == marked && $0.box > 0.9 * looks[0].box } == true,
        "the icon is not back to what it was: \(summary(looks))")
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
        lines: "\\[ERROR\\]\\[hako_lib::app::updates\\] \(updateFailed)")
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

/// Types the name in the launcher, or what else finds it first, and presses Enter.
private func chooseInLauncher(_ name: String, typing typed: String? = nil, _ hako: Hako)
    async throws
{
    let typed = typed ?? name
    try await Record.wait(
        for: "Hako listens for Option+Space", in: hako, lines: "registered the global hotkeys")
    try await Keyboard.optionSpace()
    try await Launcher.waitShown(hako, "Option+Space shows the launcher")
    try await Keyboard.paste(typed, into: hako)
    try await waitView(hako, "\(name) is the first found") {
        $0.input == typed && $0.selected == "\(name) Hako"
    }
    try await Keyboard.press(.enter)
    try await Launcher.waitHidden(hako, "the launcher hides")
}

/// A picture of the screen, and where the icon in the menu bar is on it.
private struct Icon {
    let picture: Picture
    let frame: CGRect

    init(of hako: Hako) async throws {
        try await Pointer.park()
        frame = try await MenuBar.settledIconFrame(of: hako)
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

/// Checks in a film of the icon that it moved while Hako updated for the user:
/// the box in it goes and comes back, and nothing else but the mark, which goes,
/// changes. It is at rest when the update ends, whether the newer Hako takes
/// over or the mark comes back. An update that takes less than a lap says in
/// `onceAfter` when it was chosen: the icon moves for one lap then, and a whole
/// one. `reduceMotion` is whether the Mac is set to reduce motion, if the check
/// knows.
private func checkMoved(
    _ looks: [IconLook], onceAfter chosen: Double? = nil, marked: Bool = false,
    reduceMotion: Bool? = nil
) throws {
    let before = looks[0]
    try check(
        before.h > 0.2 && before.box > 0.2 && (before.dot > 0.5) == marked,
        "the film does not start with the icon as it is before an update: \(before)")
    guard let from = looks.firstIndex(where: { $0.box < 0.97 * before.box }) else {
        throw CheckFailure("the icon did not move: \(summary(looks))")
    }
    let after = looks[from...]
    let to = after.firstIndex { $0.h < 0.9 * before.h || $0.dot > 0.5 } ?? looks.endIndex
    let moving = looks[from..<to]
    let end = (to < looks.endIndex ? looks[to] : looks[to - 1]).time

    try check(
        moving.allSatisfy { abs($0.h - before.h) < 0.05 && $0.dot < 0.1 },
        "more than the box of the icon changed: \(summary(looks))")
    let gone = IconLook.laps(looks[..<to])
    try check(gone > 0, "the box never went: \(summary(looks))")
    try check(
        moving.last.map { $0.box > 0.97 * before.box && $0.above < 0.05 } == true,
        "the icon was not at rest at the end of the update: \(summary(looks))")
    if let chosen {
        // A lap takes 1.2 seconds. It starts after the update is chosen, and ends
        // before the icon goes. The first frame that moved would not do for its
        // start: a busy Mac shows it late.
        let took = end - chosen
        try check(
            gone == 1 && took >= 1.2,
            "the icon moved \(gone) times and went \(took) s after the update was chosen,"
                + " not once for the 1.2 s of a lap: \(summary(looks))")
    }
    if let reduceMotion {
        let fell = moving.contains { $0.above > 0.3 }
        try check(
            fell != reduceMotion,
            "the box \(fell ? "fell" : "did not fall") with less motion"
                + " \(reduceMotion ? "on" : "off"): \(summary(looks))")
    }
    say(String(format: "ok: the icon moved for %.1f s, and came to rest", end - looks[from].time))
}

/// Each frame, one a line.
private func summary(_ looks: [IconLook]) -> String {
    "\n" + looks.map(\.description).joined(separator: "\n")
}
