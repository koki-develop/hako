// Prints what macOS lists of an app and the helpers inside it, asks each to quit by its
// process, and says how long each took to be gone.
import AppKit

let app = URL(filePath: CommandLine.arguments[1]).resolvingSymlinksInPath().path
let inside = NSWorkspace.shared.runningApplications.filter {
    guard let place = $0.bundleURL?.resolvingSymlinksInPath().path else { return false }
    return place == app || place.hasPrefix(app + "/")
}
print("\(app): macOS lists \(inside.count)")
for one in inside {
    print("  \(one.processIdentifier) \(one.bundleIdentifier ?? "-") \(one.bundleURL!.lastPathComponent)")
}
let ps = Process()
ps.executableURL = URL(filePath: "/bin/ps")
ps.arguments = ["-axo", "pid=,comm="]
let pipe = Pipe()
ps.standardOutput = pipe
try! ps.run()
let all = String(decoding: pipe.fileHandleForReading.readDataToEndOfFile(), as: UTF8.self)
let own = all.split(separator: "\n").filter { $0.contains(app + "/") }
print("  ps lists \(own.count)")

let start = Date()
for one in inside { print("  asked \(one.processIdentifier): \(one.terminate())") }
var left = Set(inside.map(\.processIdentifier))
while !left.isEmpty, Date().timeIntervalSince(start) < 15 {
    for id in left where kill(id, 0) != 0 && errno == ESRCH {
        print("  \(id) gone after \(String(format: "%.1f", Date().timeIntervalSince(start))) s")
        left.remove(id)
    }
    usleep(100_000)
}
print("  still there after 15 s: \(left)")
