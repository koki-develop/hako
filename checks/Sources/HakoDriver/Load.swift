import Darwin
import Foundation

/// What Hako takes of the Mac it runs on, which `measure-load.sh` compares between two
/// versions. Each number goes to the log in a line of its own: "load", the scene, the
/// part of Hako, what was measured and how much.
public enum Load {
    /// What works for Hako, in processes of its own. They are apart, so that one that
    /// takes little is not lost beside one that takes much.
    public enum Part: String, CaseIterable, Sendable {
        /// Hako itself, and what it starts to help it.
        case hako
        /// Its pages, in the processes of WebKit.
        case pages
        /// Hako Bots, which the Bots work in.
        case bots
        case claude
        /// WindowServer, which puts on the screen what every app draws. On a Mac where
        /// nothing else moves, what it takes changes with Hako.
        case screen
    }

    /// What a process took since it started, and has now.
    private struct Taken {
        let part: Part
        /// Seconds on the processor.
        var time: Double
        var wakeups: Double
        /// Bytes, as Activity Monitor counts them.
        var memory: Double
    }

    /// What each part took of the processor since Hako started, in milliseconds.
    public static func sayStart(_ scene: String, _ hako: Hako) throws {
        let now = try processes(of: hako)
        for part in Part.allCases where part != .screen {
            let time = now.values.filter { $0.part == part }.reduce(0) { $0 + $1.time }
            say(scene, part, "start", time * 1000)
        }
    }

    /// What each part takes for as long as that: of the processor, in percent of one core,
    /// how often it wakes that up, a second, and the memory it has at the end, in megabytes.
    /// `withClaude` is whether a Bot has to be there to be measured too.
    public static func measure(
        _ scene: String, _ hako: Hako, withClaude: Bool = false, for duration: Duration
    ) async throws {
        let (taken, seconds) = try await take(hako, withClaude: withClaude) {
            try await pause(duration, while: "what \(scene) takes")
        }
        for part in Part.allCases {
            say(scene, part, "cpu", taken[part]!.time / seconds * 100)
            // macOS tells them of the processes of the same user alone.
            if part == .screen { continue }
            say(scene, part, "wakeups", taken[part]!.wakeups / seconds)
            say(scene, part, "memory", taken[part]!.memory / 1_000_000)
        }
    }

    /// What each part takes of the processor each time `body` is done, in milliseconds,
    /// and the memory it has after all of them.
    public static func measure(
        _ scene: String, _ hako: Hako, times: Int, _ body: () async throws -> Void
    ) async throws {
        let (taken, _) = try await take(hako) {
            for _ in 0..<times { try await body() }
        }
        for part in Part.allCases {
            say(scene, part, "each", taken[part]!.time * 1000 / Double(times))
            if part == .screen { continue }
            say(scene, part, "memory", taken[part]!.memory / 1_000_000)
        }
    }

    private static func say(_ scene: String, _ part: Part, _ what: String, _ value: Double) {
        HakoDriver.say("load \(scene) \(part.rawValue) \(what) \(String(format: "%.3f", value))")
    }

    /// What each part took while `body` went on, and how many seconds that was. A process
    /// that started meanwhile counts from its start, and one that ended does not count.
    private static func take(
        _ hako: Hako, withClaude: Bool = false, _ body: () async throws -> Void
    ) async throws -> ([Part: Taken], Double) {
        let clock = ContinuousClock()
        let before = try processes(of: hako, withClaude: withClaude)
        let start = clock.now
        try await body()
        let seconds = (clock.now - start) / .seconds(1)
        try check(hako.isRunning, "Hako is no longer running")
        var all = Dictionary(
            uniqueKeysWithValues: Part.allCases.map {
                ($0, Taken(part: $0, time: 0, wakeups: 0, memory: 0))
            })
        for (pid, now) in try processes(of: hako, withClaude: withClaude) {
            let then = before[pid]
            all[now.part]!.time += now.time - (then?.time ?? 0)
            all[now.part]!.wakeups += now.wakeups - (then?.wakeups ?? 0)
            all[now.part]!.memory += now.memory
        }
        return (all, seconds)
    }

    /// The processes that work for Hako now. The time is the one ps gives, which can ask
    /// for that of WindowServer too: what `proc_pid_rusage` gives is in another unit on
    /// each kind of processor.
    private static func processes(
        of hako: Hako, withClaude: Bool = false
    ) throws -> [pid_t: Taken] {
        let lines = try run("/bin/ps", ["-axo", "pid=,ppid=,time=,comm="]).split(separator: "\n")
            .map { $0.split(separator: " ", maxSplits: 3) }
        var parents: [pid_t: pid_t] = [:]
        for words in lines where words.count == 4 {
            if let pid = pid_t(words[0]) { parents[pid] = pid_t(words[1]) }
        }
        var found: [pid_t: Taken] = [:]
        for words in lines {
            guard words.count == 4, let pid = pid_t(words[0]),
                let part = part(
                    pid, words[3].split(separator: "/").last ?? "", of: hako, parents)
            else { continue }
            let time = words[2].split(separator: ":").reduce(0) { $0 * 60 + (Double($1) ?? 0) }
            var taken = Taken(part: part, time: time, wakeups: 0, memory: 0)
            if part != .screen {
                var usage = rusage_info_v4()
                let failed = withUnsafeMutablePointer(to: &usage) {
                    $0.withMemoryRebound(to: rusage_info_t?.self, capacity: 1) {
                        proc_pid_rusage(pid, RUSAGE_INFO_V4, $0)
                    }
                }
                // It has just ended.
                if failed != 0 { continue }
                taken.wakeups = Double(usage.ri_interrupt_wkups)
                taken.memory = Double(usage.ri_phys_footprint)
            }
            found[pid] = taken
        }
        for part in [Part.hako, .pages, .screen] + (withClaude ? [.bots, .claude] : []) {
            try check(
                found.values.contains { $0.part == part },
                "there is no process of the part \(part) to measure")
        }
        return found
    }

    private static func part(
        _ pid: pid_t, _ name: Substring, of hako: Hako, _ parents: [pid_t: pid_t]
    ) -> Part? {
        switch name {
        case "WindowServer": return .screen
        case "hako-bots": return .bots
        case "claude": return .claude
        case _ where name.hasPrefix("com.apple.WebKit."):
            // The checks start Hako by its executable, so macOS holds the one that
            // started the checks responsible for Hako, and for its pages too.
            return [hako.pid, responsible(hako.pid)].contains(responsible(pid)) ? .pages : nil
        default:
            var ancestor: pid_t? = pid
            while let one = ancestor, one > 1 {
                if one == hako.pid { return .hako }
                ancestor = parents[one]
            }
            return nil
        }
    }
}

/// The process that macOS holds responsible for another, which is the app for the pages of
/// WebKit: launchd starts those, and Safari has some of the same name. It is not public,
/// and Activity Monitor goes by it too.
@_silgen_name("responsibility_get_pid_responsible_for_pid")
private func responsible(_ pid: pid_t) -> pid_t
