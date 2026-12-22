import AppKit
import ApplicationServices
import IOKit.hid
// What an app without any permission learns of the last input.
let any = CGEventType(rawValue: ~0)!
let out = URL(fileURLWithPath: CommandLine.arguments[1])
let app = NSApplication.shared
app.setActivationPolicy(.accessory)
Thread {
    var last = Date()
    while true {
        let now = Date()
        let session = CGSessionCopyCurrentDictionary() as? [String: Any]
        let line = String(
            format: "tick %.2f session %.1f hid %.1f asleep %d locked %@ listen %d ax %d\n",
            now.timeIntervalSince(last),
            CGEventSource.secondsSinceLastEventType(.combinedSessionState, eventType: any),
            CGEventSource.secondsSinceLastEventType(.hidSystemState, eventType: any),
            CGDisplayIsAsleep(CGMainDisplayID()),
            "\(session?["CGSSessionScreenIsLocked"] ?? "-")",
            CGPreflightListenEventAccess() ? 1 : 0, AXIsProcessTrusted() ? 1 : 0)
        last = now
        if let file = try? FileHandle(forWritingTo: out) {
            file.seekToEndOfFile(); file.write(Data(line.utf8)); try? file.close()
        }
        Thread.sleep(forTimeInterval: 5)
    }
}.start()
app.run()
