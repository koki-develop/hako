import Foundation
import HakoDriver
import Testing

extension Checks {
    /// Moving an app and its files to the Trash, with Command+K.
    @Suite struct Uninstall {
        /// One that Homebrew tells the folder of, which is not on the runners.
        private static let identifier = "md.obsidian"
        /// What Obsidian leaves in the Library, by its identifier and by its name.
        private static let byIdentifier = [
            "Preferences/\(identifier).plist", "Caches/\(identifier)",
            "Saved Application State/\(identifier).savedState", "Containers/\(identifier)",
        ]
        private static let byName = "Application Support/obsidian"
        /// Opened as a person opens it, as Hako has the permissions of the checks when
        /// they start it themselves.
        private static let start = Start.opened

        @Test("an app that runs quits and goes to the Trash with its files alone")
        func uninstalls() async throws {
            let library = try TestLibrary()
            defer { library.removeAll() }
            // macOS itself removes the state it saved of an app as that starts or quits.
            let its =
                Self.byIdentifier.filter { !$0.hasSuffix(".savedState") }
                + [Self.byName, "Preferences/\(Self.identifier).helper.plist"]
            // Of apps whose name and identifier begin as those of the app.
            let others = ["Application Support/Obsidian Too", "Caches/\(Self.identifier)Too"]
            try FinderPermission.give()

            try await withTestApps(TestApps.init) { apps in
                try apps.makeOneThatQuits("Obsidian", identifier: Self.identifier)
                try apps.makeOneThatQuits(
                    "HakoHelper", identifier: "\(Self.identifier).helper", helping: "Obsidian")
                try await apps.start("HakoHelper")
                try await apps.start("Obsidian", inFront: true)
                for name in its + others { try library.make(name) }
                try await withHako(japanese, start: Self.start) { hako in
                    _ = try await showAgain(hako)
                    try await openFiles(hako)
                    let names = ["Obsidian.app"] + its.map { ($0 as NSString).lastPathComponent }
                    let words = Accessibility.words(in: hako)
                    try check(
                        names.allSatisfy(words.contains) && !words.contains("Obsidian Too")
                            && !words.contains("\(Self.identifier)Too"),
                        "the app and its files are listed, and no others (read: \(words))")

                    try await Keyboard.press(.escape)
                    try await waitView(hako, "Escape goes back to the text typed") {
                        $0.input == "obsidian" && $0.names == ["Obsidian"]
                    }
                    try check(
                        apps.isRunning("Obsidian") && (its + others).allSatisfy(library.has),
                        "nothing happened to the app and its files")

                    try await openFiles(hako)
                    let trashed = try countInTrash()
                    // A key pressed as the files show does nothing.
                    try await pause(.seconds(1))
                    try await Keyboard.press(.enter)
                    try await wait(
                        for: "the app goes", in: hako,
                        seen: "words: \(Accessibility.words(in: hako))"
                    ) {
                        !apps.isThere("Obsidian")
                    }
                    try await Launcher.waitHidden(hako, "the launcher hides")
                    try check(
                        !apps.isRunning("Obsidian") && !apps.isRunning("HakoHelper"),
                        "the app and its helper were quit")
                    // The launcher may hide before them, as the app in front quits.
                    try await wait(
                        for: "its files went with it", in: hako,
                        seen: "there still: \(its.filter(library.has))"
                    ) {
                        !its.contains(where: library.has)
                    }
                    let now = try countInTrash()
                    try check(
                        now >= trashed + names.count,
                        "they are in the Trash (it had \(trashed) things, and has \(now))")
                    try check(others.allSatisfy(library.has), "the files of others are there still")
                    try await Record.wait(
                        for: "the record says they went", in: hako,
                        lines: "\\] moved .*Obsidian\\.app to the Trash, 0 files stayed")

                    try await Keyboard.optionSpace()
                    try await Launcher.waitShown(hako, "the launcher shows")
                    try await Keyboard.type("obsidian")
                    try await waitView(hako, "the app is not listed any more") {
                        $0.input == "obsidian" && $0.drawn == 0
                    }
                }
            }
        }

        /// As Discord is: the one people open starts another, which it keeps with its files.
        @Test("an app that runs from its own folder quits, and goes with that folder")
        func runsFromItsFolder() async throws {
            let library = try TestLibrary()
            defer { library.removeAll() }
            try FinderPermission.give()

            try await withTestApps(TestApps.init) { apps in
                try library.make(Self.byName)
                try apps.make("Obsidian", identifier: Self.identifier)
                try apps.register("Obsidian")
                try apps.makeOneThatQuits(
                    "HakoKept", identifier: Self.identifier,
                    at: "Library/\(Self.byName)/app-1.0/Obsidian.app")
                try apps.makeOneThatQuits(
                    "HakoHelper", identifier: "\(Self.identifier).helper", helping: "HakoKept")
                try await apps.start("HakoHelper")
                try await apps.start("HakoKept", inFront: true)
                try await withHako(japanese, start: Self.start) { hako in
                    _ = try await showAgain(hako)
                    try await openFiles(hako)
                    let words = Accessibility.words(in: hako)
                    try check(words.contains("obsidian"), "its folder is listed (read: \(words))")
                    try await pause(.seconds(1))
                    try await Keyboard.press(.enter)
                    try await wait(for: "the app and its folder go", in: hako) {
                        !apps.isThere("Obsidian") && !library.has(Self.byName)
                    }
                    try check(
                        !apps.isRunning("HakoKept") && !apps.isRunning("HakoHelper"),
                        "the one in the folder and its helper were quit")
                }
            }
        }

        /// The settings go on listing an app that is gone while it has a hotkey.
        @Test("the hotkey of an app goes with it")
        func takesTheHotkey() async throws {
            try FinderPermission.give()
            try await withTestApps(TestApps.init) { apps in
                try apps.make("Obsidian", identifier: Self.identifier)
                try await withHako(japanese, start: Self.start) { hako in
                    _ = try await showAgain(hako)
                    try await giveHotkey(hako)
                    _ = try await openFilesOfOneThatRests(hako, hotkey: changeHotkey)
                    try await pause(.seconds(1))
                    try await Keyboard.press(.enter)
                    try await wait(for: "the app goes", in: hako) { !apps.isThere("Obsidian") }
                    try await Launcher.waitHidden(hako, "the launcher hides")

                    try await WayIn.menuBar.open(hako)
                    try await SettingsWindow.show(.apps, in: hako)
                    let listed = { SettingsWindow.apps(in: hako) }
                    try await wait(
                        for: "the settings list other apps alone", in: hako, seen: "\(listed())"
                    ) {
                        !listed().isEmpty && !listed().contains { $0.hasPrefix("Obsidian") }
                    }
                }
            }
        }

        /// macOS leaves its question behind the windows of the app in front.
        @Test("an app that asks before it quits comes to the front, and nothing goes until then")
        func waitsForTheAnswer() async throws {
            let library = try TestLibrary()
            defer { library.removeAll() }
            try FinderPermission.give()

            try await withTestApps(TestApps.init) { apps in
                try apps.makeOneThatQuits("Obsidian", identifier: Self.identifier, asks: true)
                try await apps.start("Obsidian")
                try library.make(Self.byName)
                try await withHako(japanese, start: Self.start) { hako in
                    _ = try await showAgain(hako)
                    try await openFiles(hako)
                    try await pause(.seconds(1))
                    try await Keyboard.press(.enter)
                    try await Launcher.waitHidden(hako, "the launcher makes way for the app")
                    // Its name, or that of the file it runs from.
                    let isInFront = {
                        ["Obsidian", "applet"].contains(where: Desktop.isInFront)
                    }
                    try await wait(for: "the app comes to the front", in: hako, until: isInFront)
                    // Longer than it would get if the launcher showed it.
                    try await holds(
                        "nothing goes while the app asks", in: hako, for: .seconds(12)
                    ) {
                        apps.isRunning("Obsidian") && apps.isThere("Obsidian")
                            && library.has(Self.byName) && Launcher.windows(of: hako).isEmpty
                    }

                    try await Keyboard.press(.enter)
                    try await wait(for: "the app and its files go", in: hako) {
                        !apps.isThere("Obsidian") && !library.has(Self.byName)
                    }
                }
            }
        }

        /// Another app that may use some of the files, or all of them.
        enum Other: String, CaseIterable {
            /// Its name goes on after that of Obsidian, as "Zed Nightly" does after "Zed".
            case nameGoesOn = "Obsidian Beta"
            /// It has the identifier of Obsidian, as a second copy with another name has.
            case sameIdentifier = "HakoCopy"
        }

        @Test("what another app may use stays, and so does that app", arguments: Other.allCases)
        func leavesWhatIsShared(with other: Other) async throws {
            let library = try TestLibrary()
            defer { library.removeAll() }
            let all = Self.byIdentifier + [Self.byName]
            for name in all { try library.make(name) }
            let goes = other == .nameGoesOn ? Self.byIdentifier : []
            let stays = other == .nameGoesOn ? [Self.byName] : all
            try FinderPermission.give()

            try await withTestApps(TestApps.init) { apps in
                try apps.make("Obsidian", identifier: Self.identifier)
                try apps.make(
                    other.rawValue,
                    identifier: other == .sameIdentifier ? Self.identifier : "com.example.Beta")
                for name in ["Obsidian", other.rawValue] { try apps.register(name) }
                try await withHako(japanese, start: Self.start) { hako in
                    _ = try await showAgain(hako)
                    let words = try await openFilesOfOneThatRests(
                        hako, others: other == .nameGoesOn ? 1 : 0)
                    let last = { (name: String) in (name as NSString).lastPathComponent }
                    try check(
                        goes.map(last).allSatisfy(words.contains)
                            && !stays.map(last).contains(where: words.contains),
                        "only what is of Obsidian alone is listed (read: \(words))")

                    try await pause(.seconds(1))
                    try await Keyboard.press(.enter)
                    try await wait(for: "the app goes", in: hako) { !apps.isThere("Obsidian") }
                    try await Launcher.waitHidden(hako, "the launcher hides")
                    try check(!goes.contains(where: library.has), "what is of it alone went")
                    try check(
                        stays.allSatisfy(library.has) && apps.isThere(other.rawValue),
                        "what \(other.rawValue) may use is there still, and so is that app")
                }
            }
        }

        @Test("an app that came in the place of the one shown keeps all the files and its hotkey")
        func leavesAnotherInItsPlace() async throws {
            let library = try TestLibrary()
            defer { library.removeAll() }
            let all = Self.byIdentifier + [Self.byName]
            for name in all { try library.make(name) }
            try FinderPermission.give()

            try await withTestApps(TestApps.init) { apps in
                try apps.make("Obsidian", identifier: Self.identifier)
                try apps.register("Obsidian")
                try await withHako(japanese, start: Self.start) { hako in
                    _ = try await showAgain(hako)
                    try await giveHotkey(hako)
                    _ = try await openFilesOfOneThatRests(hako, hotkey: changeHotkey)
                    hako.expectedErrors = ["it is not the one that was shown"]
                    try apps.remove("Obsidian")
                    try apps.make("Obsidian", identifier: Self.identifier)
                    let trashed = try countInTrash()

                    try await pause(.seconds(1))
                    try await Keyboard.press(.enter)
                    try await wait(
                        for: "the launcher says that it did not go", in: hako,
                        seen: "words: \(Accessibility.words(in: hako))"
                    ) {
                        Accessibility.words(in: hako).contains {
                            $0.hasPrefix("Obsidian の") && $0.hasSuffix("項目をゴミ箱に入れられませんでした")
                        }
                    }
                    try check(
                        apps.isThere("Obsidian") && all.allSatisfy(library.has),
                        "the new app and all the files are there")
                    try check(try countInTrash() == trashed, "nothing came into the Trash")

                    try await WayIn.menuBar.open(hako)
                    try await SettingsWindow.show(.apps, in: hako)
                    try await wait(
                        for: "the settings say that it has its hotkey", in: hako,
                        seen: "\(SettingsWindow.apps(in: hako))"
                    ) {
                        SettingsWindow.hotkey(ofApp: "Obsidian", in: hako)
                            == Pressed.controlOptionK.name
                    }
                }
            }
        }

        @Test("without the permission it leads to where that is given, and asks for no more then")
        func leadsToThePermission() async throws {
            try FinderPermission.forget()
            try await withTestApps(TestApps.init) { apps in
                try apps.make("Obsidian")
                try await withHako(japanese, start: Self.start) { hako in
                    try await askForThePermission(hako)
                    try check(
                        PermissionsWindow.switches(of: hako) == [false], "it is not given yet")

                    try FinderPermission.give()
                    try await wait(
                        for: "the switch turns on", in: hako,
                        seen: "switches: \(PermissionsWindow.switches(of: hako))"
                    ) {
                        PermissionsWindow.switches(of: hako) == [true]
                    }
                    try await PermissionsWindow.press("閉じる", in: hako)
                    try await PermissionsWindow.waitClosed(hako, "its button closes it")

                    try await openActions(hako, of: "Obsidian") {
                        areActions($0, [setHotkey, uninstall])
                    }
                    try await Keyboard.press(.down, times: 2)
                    try await Keyboard.press(.enter)
                    try await wait(
                        for: "the launcher asks before it uninstalls", in: hako,
                        seen: "words: \(Accessibility.words(in: hako))"
                    ) {
                        Accessibility.words(in: hako).contains("Obsidian をアンインストールしますか？")
                    }
                    try await Keyboard.press(.escape)
                    try await waitView(hako, "Escape goes back to the text typed") {
                        $0.input == "obsidian"
                    }
                    try check(apps.isThere("Obsidian"), "nothing happened to the app")
                }
            }
        }

        @Test("the steps to the permission close once it is given, back to the window that asked")
        func stepsClose() async throws {
            try FinderPermission.deny()
            try await withTestApps(TestApps.init) { apps in
                try apps.make("Obsidian")
                try await withHako(japanese, start: Self.start) { hako in
                    try await askForThePermission(hako)

                    try await PermissionsWindow.pressSwitch(in: hako)
                    try await wait(
                        for: "the steps show beside System Settings", in: hako,
                        seen: Evidence.onScreenWindows()
                    ) {
                        StepsWindow.isShown(hako)
                            && Desktop.isInFront("System Settings")
                    }

                    try FinderPermission.give()
                    try await PermissionsWindow.waitInFront(
                        hako, "the window that asked comes forward")
                    try check(!StepsWindow.isShown(hako), "the steps are closed")
                    try await wait(
                        for: "the switch is on", in: hako,
                        seen: "switches: \(PermissionsWindow.switches(of: hako))"
                    ) {
                        PermissionsWindow.switches(of: hako) == [true]
                    }
                }
            }
        }
    }
}

/// Uninstalls Obsidian without the permission, which leads to where that is given.
private func askForThePermission(_ hako: Hako) async throws {
    _ = try await showAgain(hako)
    try await openActions(hako, of: "Obsidian") {
        $0.count == 3 && $0[2].hasPrefix(uninstall) && $0[2].hasSuffix("許可が必要")
    }
    try await Keyboard.press(.down, times: 2)
    try await Keyboard.press(.enter)
    try await Launcher.waitHidden(hako, "the launcher hides")
    try await PermissionsWindow.waitInFront(hako, "the permission shows")
}

/// Opens what goes with Obsidian, from its actions.
private func openFiles(_ hako: Hako) async throws {
    if Accessibility.view(of: hako)?.input.isEmpty == false {
        try await Keyboard.press(.k, .maskCommand)
        try await wait(for: "Command+K lists the actions", in: hako) {
            Accessibility.actions(in: hako) != nil
        }
    } else {
        try await openActions(hako, of: "Obsidian", ["終了", "強制終了", setHotkey, uninstall])
    }
    try await Keyboard.press(.down, times: 4)
    try await Keyboard.press(.enter)
    try await wait(
        for: "the launcher asks before it uninstalls", in: hako,
        seen: "words: \(Accessibility.words(in: hako))"
    ) {
        Accessibility.words(in: hako).contains("Obsidian を終了してアンインストールしますか？")
    }
    // The buttons are in the middle of the bottom, 52 high, which ends with the window.
    let button = { Accessibility.keys(in: hako).last }
    let window = { Launcher.window(of: hako)?.frame }
    try await wait(
        for: "no room is left below the buttons where the actions were", in: hako,
        seen: "\(button().map { "\($0)" } ?? "no button"), the window: \(window() ?? .null)"
    ) {
        guard let button = button(), let window = window() else { return false }
        return abs(window.maxY - button.frame.midY - 26) <= 1
    }
}

/// Gives an Obsidian that does not run a hotkey from the launcher, and hides that.
private func giveHotkey(_ hako: Hako) async throws {
    try await openActions(hako, of: "Obsidian", [setHotkey, uninstall])
    try await Keyboard.press(.down)
    try await Keyboard.press(.enter)
    try await waitChoice("Obsidian のホットキー\(waiting)", hako)
    try await Pressed.controlOptionK.press()
    try await waitChoice(nil, hako)
    try await Keyboard.press(.escape)
    try await Launcher.waitHidden(hako, "Escape hides the launcher")
}

/// Opens what goes with an Obsidian that does not run, and gives the words shown.
private func openFilesOfOneThatRests(
    _ hako: Hako, others: Int = 0, hotkey: String = setHotkey
) async throws -> [String] {
    try await openActions(hako, of: "Obsidian", others: others, [hotkey, uninstall])
    try await Keyboard.press(.down, times: 2)
    try await Keyboard.press(.enter)
    try await wait(
        for: "the launcher asks before it uninstalls", in: hako,
        seen: "words: \(Accessibility.words(in: hako))"
    ) {
        Accessibility.words(in: hako).contains("Obsidian をアンインストールしますか？")
    }
    return Accessibility.words(in: hako)
}

private func countInTrash() throws -> Int {
    let count = try osascript("tell application \"Finder\" to count (items of trash)")
    guard let count = Int(count) else { throw CheckFailure("the Trash has \(count) things") }
    return count
}

/// Files in the Library of the user, as apps leave them.
private final class TestLibrary {
    private let library: URL
    private var made: [URL] = []

    init() throws {
        try HakoApp.requireCI()
        library = FileManager.default.homeDirectoryForCurrentUser.appending(path: "Library")
    }

    /// Makes a file when the name is of a plist, or a folder with a file in it.
    func make(_ name: String) throws {
        let place = library.appending(path: name)
        let file = name.hasSuffix(".plist") ? place : place.appending(path: "file")
        try FileManager.default.createDirectory(
            at: file.deletingLastPathComponent(), withIntermediateDirectories: true)
        // macOS removes settings that it cannot read.
        let settings = try PropertyListEncoder().encode(["key": "value"])
        try (name.hasSuffix(".plist") ? settings : Data(repeating: 1, count: 4096)).write(to: file)
        made.append(place)
    }

    func has(_ name: String) -> Bool {
        FileManager.default.fileExists(atPath: library.appending(path: name).path)
    }

    func removeAll() {
        for place in made { try? FileManager.default.removeItem(at: place) }
    }
}
