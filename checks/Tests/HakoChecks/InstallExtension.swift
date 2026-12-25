import AppKit
import HakoDriver
import Testing

extension Checks {
    /// Opening the file of an extension, which Hako asks about before it installs it.
    @Suite struct InstallExtension {
        private static let install = "「\(TestExtension.title)」をインストールしますか？"
        private static let replace = "「\(TestExtension.title)」を置き換えますか？"

        @Test("a file opened while Hako runs is asked about, installed, and takes the place of one")
        func whileItRuns() async throws {
            try await withPackage { made, file in
                try await withHakoOverTextEdit(japanese) { hako in
                    try hako.open(file)
                    try await InstallWindow.waitAsks(Self.install, hako)
                    try await Keyboard.press(.escape)
                    try await InstallWindow.waitClosed(hako, "Escape closes the window")
                    try check(!made.isThere(), "nothing was installed")
                    try await typeInTextEdit("2", hako)
                    try await TextEdit.wait(
                        toHold: "12", in: hako, "TextEdit has the keyboard back")

                    try hako.open(file)
                    try await InstallWindow.waitAsks(Self.install, hako)
                    try await Keyboard.press(.enter)
                    try await InstallWindow.waitClosed(hako, "Enter installs it")
                    try check(made.isThere(), "the extension is where Hako reads it from")
                    try await Record.wait(
                        for: "the record says so", in: hako,
                        lines: "installed the extension \(TestExtension.name)")
                    try check(!made.hasRun(), "nothing in it was run")
                    try await checkWorks(hako)
                    try check(made.hasRun(), "its script was, once it was searched with")

                    let trashed = try countInTrash()
                    try hako.open(file)
                    try await InstallWindow.waitAsks(Self.replace, hako)
                    try await InstallWindow.press("置き換え リターン", in: hako)
                    try await InstallWindow.waitClosed(hako, "the button replaces it")
                    try await wait(
                        for: "the one before is in the Trash, which had \(trashed) things",
                        in: hako, seen: "\((try? countInTrash()) ?? -1) things"
                    ) {
                        try countInTrash() == trashed + 1
                    }
                    try check(made.isThere(), "there is an extension in its place")
                }
            }
        }

        @Test("a file that starts Hako is asked about in the place of the launcher")
        func startsHako() async throws {
            try await withPackage { made, file in
                try await withHako(japanese, start: .file(file)) { hako in
                    try await InstallWindow.waitAsks(Self.install, hako)
                    try check(Launcher.windows(of: hako).isEmpty, "the launcher does not show")
                    try await Keyboard.press(.enter)
                    try await InstallWindow.waitClosed(hako, "Enter installs it")
                    try check(made.isThere(), "the extension is where Hako reads it from")
                    try await waitStaysHidden(hako)
                }
            }
        }

        @Test("a file that starts Hako for the first time is asked about after the welcome")
        func afterTheWelcome() async throws {
            try await withPackage { _, file in
                try await withHako(japanese, first: true, start: .file(file)) { hako in
                    try await WelcomeWindow.waitInFront(hako, "the welcome shows first")
                    try check(
                        InstallWindow.windows(of: hako).isEmpty, "nothing else is asked meanwhile")
                    try WelcomeWindow.close(hako)
                    try await InstallWindow.waitAsks(Self.install, hako)
                    try await Keyboard.press(.escape)
                    try await InstallWindow.waitClosed(hako, "Escape closes the window")
                }
            }
        }

        @Test("files are asked about one after the other, and one that is no extension is told of")
        func severalFiles() async throws {
            try await withPackage { _, file in
                let broken = FileManager.default.temporaryDirectory.appending(path: "hako.hakoext")
                try Data("no zip".utf8).write(to: broken)
                defer { try? FileManager.default.removeItem(at: broken) }
                try await withHakoOverTextEdit(japanese) { hako in
                    hako.expectedErrors.append("a file cannot be installed")
                    try hako.open(broken, file)
                    try await InstallWindow.waitAsks(
                        "hako.hakoext をインストールできませんでした", hako)
                    try await Keyboard.press(.enter)
                    try await InstallWindow.waitAsks(Self.install, hako)
                    try await Keyboard.press(.escape)
                    try await InstallWindow.waitClosed(hako, "Escape closes the window")
                }
            }
        }

        @Test("macOS opens the files of extensions with Hako")
        func isTheOneToOpenThem() async throws {
            try await withPackage { _, file in
                try run(
                    "/System/Library/Frameworks/CoreServices.framework/Frameworks/"
                        + "LaunchServices.framework/Support/lsregister",
                    ["-f", try HakoApp.path()])
                let opener = { NSWorkspace.shared.urlForApplication(toOpen: file) }
                try await wait(
                    for: "macOS knows that Hako opens it", seen: opener()?.path ?? "no app does"
                ) {
                    try opener().flatMap(Bundle.init(url:))?.bundleIdentifier
                        == HakoApp.identifier()
                }
            }
        }
    }
}

/// Runs the check with an extension that is in a file alone.
private func withPackage(_ body: (TestExtension, URL) async throws -> Void) async throws {
    let made = try TestExtension()
    defer { made.remove() }
    try await body(made, try made.pack())
}

/// Finds the extension in the launcher and searches with it, which runs its script.
private func checkWorks(_ hako: Hako) async throws {
    try await Keyboard.optionSpace()
    try await Launcher.waitShown(hako, "Option+Space shows the launcher")
    try await Keyboard.type("hakocheckext")
    try await waitView(hako, "the extension is found") {
        $0.input == "hakocheckext" && $0.selected == TestExtension.title
    }
    try await Keyboard.press(.enter)
    try await waitView(hako, "its screen shows") { $0.placeholder == TestExtension.title }
    try await Keyboard.type("zod")
    try await waitView(hako, "its script runs") { $0.selected.hasPrefix("zod one") }
    for what in ["its screen", "the launcher"] {
        try await Keyboard.press(.escape)
        try await pause(.milliseconds(300), while: "Escape leaves \(what)")
    }
    try await Launcher.waitHidden(hako, "Escape hides the launcher")
}
