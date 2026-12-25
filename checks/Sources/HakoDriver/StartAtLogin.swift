import AppKit
import Foundation
import ServiceManagement

/// What has macOS start Hako at login: the login item Hako registers itself as,
/// which System Settings lists under Open at Login.
public enum StartAtLogin {
    /// Whether macOS starts the app under check at login. System Events lists
    /// what System Settings does.
    public static func isOn() throws -> Bool {
        let paths = try osascript(
            "set text item delimiters to linefeed\n"
                + "tell application \"System Events\" to get (path of every login item) as text")
        let app = try resolved(HakoApp.path())
        return paths.split(separator: "\n").contains { resolved(String($0)) == app }
    }

    /// Takes Hako off the list, as the button with the minus in System Settings
    /// does, and does away with the file of an older Hako.
    public static func remove() throws {
        try osascript(
            "tell application \"System Events\"\nrepeat while exists login item \"Hako\"\n"
                + "delete login item \"Hako\"\nend repeat\nend tell")
        try OldLoginItem.remove()
    }

    private static func resolved(_ path: String) -> String {
        URL(filePath: path).resolvingSymlinksInPath().path
    }

    /// Opens the app under check as macOS does at login: behind the others, and
    /// told so in the event it is opened with.
    static func open(_ arguments: [String]) throws {
        let event = NSAppleEventDescriptor(
            eventClass: AEEventClass(kCoreEventClass), eventID: AEEventID(kAEOpenApplication),
            targetDescriptor: nil, returnID: AEReturnID(kAutoGenerateReturnID),
            transactionID: AETransactionID(kAnyTransactionID))
        event.setParam(
            NSAppleEventDescriptor(enumCode: OSType(keyAELaunchedAsLogInItem)),
            forKeyword: AEKeyword(keyAEPropData))
        let configuration = NSWorkspace.OpenConfiguration()
        configuration.activates = false
        configuration.arguments = arguments
        configuration.appleEvent = event
        NSWorkspace.shared.openApplication(
            at: try HakoApp.bundle().bundleURL, configuration: configuration,
            completionHandler: nil)
    }
}

/// How Hako 0.3.0 and earlier had macOS start it at login: a file which launchd
/// reads at the next login. System Settings lists it by the name of who signed
/// Hako, or now and then by that of the program.
public enum OldLoginItem {
    private static let developer = "Koki Sato"
    private static let label = "Hako"
    private static let file = FileManager.default.homeDirectoryForCurrentUser
        .appending(path: "Library/LaunchAgents/Hako.plist")

    public static var isThere: Bool {
        FileManager.default.fileExists(atPath: file.path)
    }

    /// Writes the file, as the older Hako did when its switch was turned on, and
    /// has it switched on or off in System Settings. macOS remembers what it was
    /// when the file is gone, so each check says which it needs.
    public static func write(on: Bool) async throws {
        try FileManager.default.createDirectory(
            at: file.deletingLastPathComponent(), withIntermediateDirectories: true)
        try job(["--login"]).write(to: file)
        try await wait(for: "macOS notices the file of an older Hako") {
            [.enabled, .requiresApproval].contains(status)
        }
        let wanted: SMAppService.Status = on ? .enabled : .requiresApproval
        if status != wanted {
            let names = [developer, try HakoApp.executable().lastPathComponent]
            try await SystemSettings.setBackground(names, on) { status == wanted }
        }
        say("ok: macOS says the file of an older Hako is \(on ? "on" : "off")")
    }

    private static var status: SMAppService.Status {
        SMAppService.statusForLegacyPlist(at: file)
    }

    public static func remove() throws {
        if isThere {
            try FileManager.default.removeItem(at: file)
        }
    }

    /// Has launchd start the app under check as it does at login with the file.
    static func start(_ arguments: [String]) throws {
        let file = FileManager.default.temporaryDirectory
            .appending(path: "hako-login-\(UUID().uuidString).plist")
        try job(arguments).write(to: file)
        try run("/bin/launchctl", ["bootstrap", "gui/\(getuid())", file.path])
    }

    /// Has launchd forget the job, and stop what is left of it.
    public static func stop() {
        _ = try? run("/bin/launchctl", ["bootout", "gui/\(getuid())/\(label)"])
    }

    private static func job(_ arguments: [String]) throws -> Data {
        let job: [String: Any] = [
            "Label": label,
            "ProgramArguments": [try HakoApp.executable().path] + arguments,
            "RunAtLoad": true,
        ]
        return try PropertyListSerialization.data(fromPropertyList: job, format: .xml, options: 0)
    }
}
