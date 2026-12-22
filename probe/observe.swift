// A probe, not for merge (DEV-411): what macOS says of the apps as it happens.
import AppKit

let out = FileHandle(forWritingAtPath: CommandLine.arguments[1])!
let lock = NSLock()
func say(_ s: String) {
    lock.lock()
    out.seekToEndOfFile()
    out.write(String(format: "%.3f %@\n", Date().timeIntervalSince1970, s).data(using: .utf8)!)
    lock.unlock()
}
let center = NSWorkspace.shared.notificationCenter
for name in [
    NSWorkspace.didActivateApplicationNotification, NSWorkspace.didDeactivateApplicationNotification,
    NSWorkspace.didHideApplicationNotification, NSWorkspace.didUnhideApplicationNotification,
    NSWorkspace.didLaunchApplicationNotification, NSWorkspace.didTerminateApplicationNotification,
] {
    center.addObserver(forName: name, object: nil, queue: nil) { note in
        let app = note.userInfo?[NSWorkspace.applicationUserInfoKey] as? NSRunningApplication
        let short = name.rawValue.replacingOccurrences(of: "NSWorkspace", with: "")
            .replacingOccurrences(of: "ApplicationNotification", with: "")
        say("  note \(short) \(app?.localizedName ?? "?")")
    }
}
// The order macOS brings apps forward in, whenever it changes.
Thread.detachNewThread {
    var last = ""
    while true {
        let process = Process()
        process.executableURL = URL(fileURLWithPath: "/usr/bin/lsappinfo")
        process.arguments = ["metainfo"]
        let pipe = Pipe()
        process.standardOutput = pipe
        try? process.run()
        let data = pipe.fileHandleForReading.readDataToEndOfFile()
        process.waitUntilExit()
        let text = String(decoding: data, as: UTF8.self)
        let order = text.split(separator: "\n").filter {
            $0.lowercased().contains("order") || $0.lowercased().contains("front")
        }.joined(separator: " | ")
        if order != last {
            last = order
            say("  order \(order)")
        }
        usleep(30_000)
    }
}
RunLoop.main.run()
