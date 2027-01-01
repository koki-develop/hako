import AppKit
import ApplicationServices

/// The other apps on the desktop, through the tools and AppleScript macOS has.
public enum Desktop {
    /// The name of the app in front, as System Events gives it. It names Hako
    /// ("hako") only while it has a Dock icon, as with the settings open: while
    /// the launcher shows, it is still the app the launcher was opened over. So
    /// it does not say who has the keyboard, and it tells that an app was opened
    /// only when another was in front before.
    public static func frontmostApp() throws -> String {
        try osascript(
            "tell application \"System Events\" to name of first application process"
                + " whose frontmost is true"
        )
    }

    /// Whether the app with the name is in front, as `frontmostApp` has it. While
    /// macOS puts another app there, there may be none to ask for.
    public static func isInFront(_ name: String) -> Bool {
        (try? frontmostApp()) == name
    }

    /// Whether macOS shows no window for itself. One that closes while it is read
    /// is still there.
    public static func hasNoAlerts() -> Bool {
        (try? alerts())?.isEmpty == true
    }

    /// Whether the process is the one in front, also one without a Dock icon, which
    /// System Events never names. macOS does not say it of Hako when it was opened
    /// and shows the launcher alone, though the launcher has the keyboard. AppKit tells this process only what it
    /// knew when its run loop last turned, so a new process asks.
    static func isInFront(_ pid: pid_t) throws -> Bool {
        let front = try run(
            "/usr/bin/osascript",
            [
                "-l", "JavaScript", "-e",
                "ObjC.import(\"AppKit\");"
                    + " $.NSWorkspace.sharedWorkspace.frontmostApplication.processIdentifier",
            ])
        return front == String(pid)
    }

    /// The app in front as Launch Services has it, for what a check says when it fails: it
    /// takes no time, so that what is looked at does not change meanwhile.
    static func inFrontByNow() -> String {
        let asked = try? run(
            "/bin/sh", ["-c", "lsappinfo info -only bundleID \"$(lsappinfo front)\""])
        return asked ?? "could not be read"
    }

    /// Gives the Finder the keyboard without opening a window. A click on the
    /// desktop would do the same, but macOS then moves windows aside to show it.
    public static func activateFinder() throws {
        try osascript("tell application \"Finder\" to activate")
    }

    /// What the menu bar and the Dock leave of the main display, in points from its
    /// top left. The Dock gets lower as apps join it, and AppKit goes on telling this
    /// process what there was at first, so a new process asks.
    public static func usableArea() throws -> CGRect {
        let read = try run(
            "/usr/bin/osascript",
            [
                "-l", "JavaScript", "-e",
                "ObjC.import(\"AppKit\");"
                    + " const screen = $.NSScreen.screens.objectAtIndex(0);"
                    + " const area = screen.visibleFrame;"
                    + " [area.origin.x,"
                    + " screen.frame.size.height - area.origin.y - area.size.height,"
                    + " area.size.width, area.size.height].join(\" \")",
            ])
        let numbers = read.split(separator: " ").compactMap { Double($0) }
        guard numbers.count == 4 else { throw CheckFailure("there is no display: \(read)") }
        return CGRect(x: numbers[0], y: numbers[1], width: numbers[2], height: numbers[3])
    }

    /// A point of the menu bar between the menus of the app in front and the
    /// icons, where there is nothing to press.
    public static func emptyMenuBar() -> CGPoint {
        let display = CGDisplayBounds(CGMainDisplayID())
        return CGPoint(x: display.minX + display.width * 0.65, y: display.minY + 10)
    }

    /// Chooses to quit the app with the name in the menu of its Dock icon. The menu also has
    /// what forces the app to quit, which shows while Option is held.
    /// It takes more than a second to show the first time on a Mac. One that ran from another
    /// folder before can have an icon of its own there, which does not run.
    public static func quitInTheDock(_ name: String) throws {
        let items = try osascript(
            """
            tell application "System Events" to tell process "Dock"
              set allOfThem to UI elements of list 1 whose name is "\(name)"
              set whichRun to {}
              repeat with one in allOfThem
                set end of whichRun to value of attribute "AXIsApplicationRunning" of one
              end repeat
              set icon to missing value
              repeat with nth from 1 to count of allOfThem
                if item nth of whichRun is true then set icon to item nth of allOfThem
              end repeat
              set AppleScript's text item delimiters to ", "
              if icon is missing value then error "none of its icons runs: " & (whichRun as text)
              perform action "AXShowMenu" of icon
              repeat 100 times
                if exists menu item "Quit" of menu 1 of icon then exit repeat
                delay 0.1
              end repeat
              set found to name of menu items of menu 1 of icon
              if found does not contain "Quit" then
                error "the menu had no Quit, only " & (found as text) & ¬
                  ", and its icons run: " & (whichRun as text)
              end if
              click menu item "Quit" of menu 1 of icon
              return found
            end tell
            """)
        say("the menu of \(name) in the Dock had: \(items)")
    }

    /// The middle of the Dock icon with the name, in points from the top left of
    /// the screens.
    public static func dockIcon(_ name: String) throws -> CGPoint {
        guard
            let dock = NSRunningApplication.runningApplications(
                withBundleIdentifier: "com.apple.dock"
            ).first,
            let list = Accessibility.find(
                "AXList", in: AXUIElementCreateApplication(dock.processIdentifier)),
            let icon = Accessibility.children(list).first(where: {
                Accessibility.attribute($0, "AXTitle") as? String == name
            })
        else { throw CheckFailure("the Dock has no icon of \(name)") }
        let frame = Accessibility.frame(icon)
        return CGPoint(x: frame.midX, y: frame.midY)
    }

    /// How many windows of folders the Finder shows. The desktop is a window of
    /// the Finder too, on a layer below those of apps.
    public static func finderWindows() -> Int {
        ScreenWindow.onScreen().filter { $0.owner == "Finder" && $0.layer == 0 }.count
    }

    public static func closeFinderWindows() throws {
        try osascript("tell application \"Finder\" to close every window")
    }

    /// Quits the app with the bundle identifier when it runs, and waits until it
    /// is gone: asked to open something while it quits, an app takes it along.
    /// An AppleScript that quits the app if it is running starts one that is not.
    static func quit(_ identifier: String) throws {
        let running = try processes(of: identifier)
        guard !running.isEmpty else { return }
        try osascript("tell application id \"\(identifier)\" to quit")
        let end = Date().addingTimeInterval(10)
        while running.contains(where: isAlive) {
            try check(Date() < end, "\(identifier) did not quit")
            Thread.sleep(forTimeInterval: 0.1)
        }
    }

    /// The processes of the app with the bundle identifier.
    static func processes(of identifier: String) throws -> [pid_t] {
        guard
            let app = NSWorkspace.shared.urlForApplication(withBundleIdentifier: identifier),
            let program = Bundle(url: app)?.executableURL?.lastPathComponent
        else { throw CheckFailure("macOS has no app \(identifier)") }
        // From the name of the app on: macOS may run it from another path than it says.
        let path = NSRegularExpression.escapedPattern(
            for: "/\(app.lastPathComponent)/Contents/MacOS/\(program)")
        return try HakoDriver.processes(matching: "\(path)( |$)").map(\.pid)
    }

    /// Waits until no app has a window on the screen. One left there by the check
    /// before is behind those of Hako, in its films and in the list of windows, and
    /// looks like a fault of Hako.
    public static func waitBare() async throws {
        func left() -> [ScreenWindow] {
            ScreenWindow.onScreen().filter { $0.layer == 0 && $0.alpha > 0 }
        }
        try await wait(
            for: "no window is left on the desktop", timeout: .seconds(10),
            seen: left().map { "\($0.owner) has \"\($0.title)\" at \($0.frame)" }
                .joined(separator: ", ")
        ) { left().isEmpty }
    }

    /// Whether the process is there. To `kill`, a number below 1 stands for many
    /// processes and not for one.
    static func isAlive(_ pid: pid_t) -> Bool {
        pid > 0 && kill(pid, 0) == 0
    }

    /// What the windows macOS shows for itself say, such as an alert that an app
    /// could not be opened: the texts and buttons of each, one window to a line.
    public static func alerts() throws -> String {
        try osascript(
            """
            set found to {}
            tell application "System Events"
                repeat with agent in {"CoreServicesUIAgent", "UserNotificationCenter"}
                    if exists process agent then
                        repeat with shown in windows of process agent
                            set texts to value of static texts of shown
                            set names to name of buttons of shown
                            set entry to (agent as text) & ": " & (texts as text)
                            set end of found to entry & " [" & (names as text) & "]"
                        end repeat
                    end if
                end repeat
            end tell
            set AppleScript's text item delimiters to linefeed
            found as text
            """)
    }

    /// Presses the button of an alert an app without a window of its own shows
    /// through macOS (`CFUserNotification`).
    public static func press(_ button: String) throws {
        try osascript(
            """
            tell application "System Events" to tell process "UserNotificationCenter"
                click button "\(button)" of window 1
            end tell
            """)
    }

    /// Closes the dialogs `press` presses the buttons of. They outlive the app
    /// that had macOS show them.
    public static func closeDialogs() {
        // It fails when there are none.
        _ = try? run("/usr/bin/pkill", ["UserNotificationCenter"])
    }

    /// Whether anything is selected in the Finder.
    public static func hasSelectionInFinder() throws -> Bool {
        try osascript("tell application \"Finder\" to (count of (selection as list)) > 0")
            == "true"
    }

    /// The files selected in the Finder.
    public static func selectedInFinder() throws -> [URL] {
        try osascript(
            """
            set found to {}
            tell application "Finder" to set chosen to selection as alias list
            repeat with entry in chosen
                set end of found to POSIX path of entry
            end repeat
            set AppleScript's text item delimiters to linefeed
            found as text
            """
        ).split(separator: "\n").map { URL(filePath: String($0)) }
    }

    /// Presses OK on the alerts macOS shows for itself, such as the one that says
    /// an app opened as it was removed cannot be found, and returns how many it
    /// closed. An alert has the keyboard while it shows, and one left on the
    /// screen would be in front of the launcher of the next check.
    @discardableResult
    public static func closeAlerts() throws -> Int {
        let pressed = try osascript(
            """
            set okPressed to 0
            tell application "System Events"
                if exists process "CoreServicesUIAgent" then
                    repeat with shown in windows of process "CoreServicesUIAgent"
                        if exists button "OK" of shown then
                            click button "OK" of shown
                            set okPressed to okPressed + 1
                        end if
                    end repeat
                end if
            end tell
            okPressed as text
            """)
        return Int(pressed) ?? 0
    }
}
