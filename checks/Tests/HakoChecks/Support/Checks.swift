import Foundation
import HakoDriver
import Testing

/// Every check of the built app. They run one at a time, whether or not
/// `swift test` is told to: they share one screen, one keyboard and one pointer.
@Suite(.serialized, .timeLimit(.minutes(3)))
struct Checks {}

/// Starts Hako from nothing on a tidy desktop, runs the check, then checks the
/// record, stops Hako and tidies up, whether the check failed or not. A check
/// that failed, or never got to start Hako, leaves what the screen and Hako
/// looked like as attachments.
///
/// With `look`, the Mac looks like that while Hako runs, and as it did before
/// once the check is done (see `Appearance`). `before` runs once the record is
/// cleared and before Hako starts, the way `start` says, with `environment` too. With
/// `remembering`, Hako starts with what it remembered when it last stopped,
/// such as the apps opened from it; otherwise it starts remembering nothing, and
/// with `first`, not even that it was started before, as on a Mac new to it.
func withHako(
    _ arguments: [String] = [],
    remembering: Bool = false,
    first: Bool = false,
    look: MacLook? = nil,
    start: Start = .executable,
    environment: [String: String] = [:],
    before: () async throws -> Void = {},
    record: RecordSource = .file,
    _ body: (Hako) async throws -> Void
) async throws {
    try HakoApp.requireCI()
    try Record.clear()
    var started: Hako?
    var failure: (any Error)?
    do {
        try await Appearance.restore()
        try await InputSource.restore()
        try await KeyRepeat.restore()
        tidyDesktop()
        try await Desktop.waitBare()
        if !remembering {
            try Remembered.clear()
            if !first {
                try Remembered.startBefore()
            }
        }
        if let look {
            say("--- the Mac is \(look)")
            try await Appearance.set(look)
        }
        try await before()
        try await Pointer.park()
        say("--- starting Hako \(arguments.joined(separator: " "))")
        let hako = try await Hako.start(arguments, start, environment: environment)
        started = hako
        try await body(hako)
        try hako.checkRecord(from: record)
    } catch {
        failure = error
        say("FAILED: \(error)")
        await attach(Evidence.collect(started))
    }
    if let started {
        started.printRecord(from: record)
        say("--- stopping Hako")
        started.stop()
    }
    say("--- tidying the desktop")
    tidyDesktop()
    do {
        try await Appearance.restore()
        try await KeyRepeat.restore()
    } catch {
        say("could not put the Mac back as it was: \(error)")
        failure = failure ?? error
    }
    say("--- done")
    if let failure {
        throw failure
    }
}

/// Runs the check with the apps made beforehand, and removes them afterwards. On
/// CI alone: one of them may be Hako, which a person has installed.
func withTestApps(_ make: () throws -> TestApps, _ body: (TestApps) async throws -> Void)
    async throws
{
    try HakoApp.requireCI()
    let apps = try make()
    defer { apps.removeAll() }
    try await body(apps)
}

/// Runs a check of what Hako does without its windows, on a desktop that is tidy
/// before and after. A check that failed leaves what the screen looked like.
func withTidyDesktop(_ body: () async throws -> Void) async throws {
    try HakoApp.requireCI()
    tidyDesktop()
    defer { tidyDesktop() }
    do {
        try await Desktop.waitBare()
        try await body()
    } catch {
        say("FAILED: \(error)")
        await attach(Evidence.collect(nil))
        throw error
    }
}

/// Attaches files to the check that is running, once `write` has made them. What
/// goes wrong with them is said and no more: the check goes on to say its own
/// failure.
func attach(_ files: [URL], writing write: () throws -> Void = {}) async {
    do {
        try write()
    } catch {
        say("could not write what to attach: \(error)")
        return
    }
    for file in files {
        do {
            Attachment.record(try await Attachment(contentsOf: file))
        } catch {
            say("could not attach \(file.path): \(error)")
        }
    }
}

/// Closes what a check may have opened, so that the next check starts with the
/// dark desktop, and leaves nothing for macOS to start at login.
func tidyDesktop() {
    let steps: [() throws -> Void] = [
        { try Desktop.closeAlerts() }, Desktop.closeDialogs, Desktop.closeFinderWindows,
        TextEdit.quit, SystemSettings.quit, Browser.quit, StartAtLogin.remove,
    ]
    for step in steps {
        do {
            try step()
        } catch {
            say("could not tidy the desktop: \(error)")
        }
    }
}

/// Starts Hako as at login, without the launcher, and once it listens for
/// Option+Space, opens a document in TextEdit that holds "1".
func withHakoOverTextEdit(
    _ arguments: [String] = [], _ body: (Hako) async throws -> Void
) async throws {
    try await withHako(["--login"] + arguments) { hako in
        try await Record.wait(
            for: "Hako listens for Option+Space", in: hako, lines: "registered the global hotkeys")
        try await TextEdit.typeInEmptyDocument("1")
        try await body(hako)
    }
}

/// Hides the launcher Hako showed at its start and shows it again, as a person
/// does before typing, and returns where it is. It shows every app, as nothing
/// is typed. The launcher Hako shows when the checks start it does not always
/// have the keyboard: macOS may leave it with the app that was in front.
/// Option+Space gives it the keyboard.
func showAgain(_ hako: Hako) async throws -> Placement {
    try await Launcher.waitShown(hako, "starting Hako shows the launcher")
    try await Keyboard.optionSpace()
    try await Launcher.waitHidden(hako, "Option+Space hides the launcher")
    try await Keyboard.optionSpace()
    try await Launcher.waitShown(hako, "Option+Space shows the launcher again")
    return try Launcher.placement(of: hako)
}

/// Checks that the launcher does not come back by itself, which a check that
/// presses its next key at once would not see.
func waitStaysHidden(_ hako: Hako) async throws {
    try await holds("the launcher stays hidden", in: hako, for: .seconds(1)) {
        Launcher.windows(of: hako).isEmpty
    }
}

/// Starts Hako in Japanese, as the apps are listed by their Japanese names.
let japanese = ["-AppleLanguages", "(ja)"]
