// PROBE, not for merge: how long an app takes to show its launcher, and the memory it and
// the processes of its pages have once it rests. usage: measure <rounds> <app>...
import CoreGraphics
import Darwin
import Foundation

func pids() -> [pid_t] {
    var all = [pid_t](repeating: 0, count: 8192)
    let count = proc_listallpids(&all, Int32(all.count * MemoryLayout<pid_t>.size))
    return Array(all.prefix(Int(count))).filter { $0 > 0 }
}

func path(_ pid: pid_t) -> String {
    var buffer = [CChar](repeating: 0, count: 4096)
    return proc_pidpath(pid, &buffer, 4096) > 0 ? String(cString: buffer) : ""
}

func footprint(_ pid: pid_t) -> Double {
    var usage = rusage_info_v4()
    let result = withUnsafeMutablePointer(to: &usage) {
        $0.withMemoryRebound(to: rusage_info_t?.self, capacity: 1) {
            proc_pid_rusage(pid, RUSAGE_INFO_V4, $0)
        }
    }
    return result == 0 ? Double(usage.ri_phys_footprint) / 1_048_576 : -1
}

func shows(_ pid: pid_t) -> Bool {
    let windows =
        CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
    return windows.contains {
        ($0[kCGWindowOwnerPID as String] as? NSNumber)?.int32Value == pid
            && ($0[kCGWindowLayer as String] as? NSNumber)?.intValue == 5
            && (($0[kCGWindowAlpha as String] as? NSNumber)?.doubleValue ?? 1) >= 0.99
    }
}

func median(_ values: [Double]) -> Double { values.sorted()[values.count / 2] }

setvbuf(stdout, nil, _IONBF, 0)
let rounds = Int(CommandLine.arguments[1])!
let apps = Array(CommandLine.arguments.dropFirst(2))
var starts: [String: [Double]] = [:]
var sums: [String: [Double]] = [:]
for round in 0...rounds {
    for app in apps {
        let before = Set(pids())
        let process = Process()
        process.executableURL = Bundle(path: app)!.executableURL!
        process.standardError = FileHandle.nullDevice
        let clock = ContinuousClock()
        let began = clock.now
        try process.run()
        while !shows(process.processIdentifier) && clock.now - began < .seconds(20) { usleep(3000) }
        let took = (clock.now - began) / .milliseconds(1)
        sleep(8)
        let mine = pids().filter { !before.contains($0) || $0 == process.processIdentifier }
        let parts = mine.map { (path($0).split(separator: "/").last ?? "", $0) }
            .filter { $0.0.contains("com.apple.WebKit") || $0.1 == process.processIdentifier }
            .map { ("\($0.0)", footprint($0.1)) }.sorted { $0.0 < $1.0 }
        let sum = parts.map(\.1).reduce(0, +)
        let said = parts.map { "\($0.0) \(String(format: "%.1f", $0.1))" }.joined(separator: ", ")
        let name = URL(fileURLWithPath: app).deletingLastPathComponent().lastPathComponent
        print("round \(round) \(name): \(Int(took)) ms, \(String(format: "%.1f", sum)) MB = \(said)")
        // The first of each is from a cold disk.
        if round > 0 {
            starts[name, default: []].append(took)
            sums[name, default: []].append(sum)
        }
        process.terminate()
        process.waitUntilExit()
        sleep(1)
    }
}
for name in starts.keys.sorted() {
    print(
        "RESULT \(name): start median \(Int(median(starts[name]!))) ms \(starts[name]!.map { Int($0) }),"
            + " memory median \(String(format: "%.1f", median(sums[name]!))) MB")
}
