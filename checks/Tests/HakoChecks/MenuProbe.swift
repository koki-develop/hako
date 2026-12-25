import CoreGraphics
import Foundation
import HakoDriver
import Testing

extension Checks {
    /// A probe, not for merge.
    @Suite struct MenuProbe {
        /// In milliseconds how long Hako stands still as its icon is clicked.
        @Test(
            "the menu of a Hako that has just started", arguments: [0, 0, 0, 400, 600, 800, 1000])
        func fresh(_ still: Int) async throws {
            let load = (1...6).map { _ in
                let process = Process()
                process.executableURL = URL(fileURLWithPath: "/usr/bin/yes")
                process.standardOutput = FileHandle.nullDevice
                return process
            }
            for process in load { try process.run() }
            defer { for process in load { process.terminate() } }
            try await withHako(["--login"] + japanese) { hako in
                let icon = try await MenuBar.settledIconFrame(of: hako)
                let point = CGPoint(x: icon.midX, y: icon.midY)
                let pid = hako.pid
                try await Pointer.move(to: point)
                if still > 0 {
                    kill(pid, SIGSTOP)
                    DispatchQueue.global().asyncAfter(deadline: .now() + .milliseconds(still)) {
                        kill(pid, SIGCONT)
                    }
                }
                let start = Date.now
                func at() -> Int { Int(Date.now.timeIntervalSince(start) * 1000) }
                var seen = ""
                var last = ""
                func look() -> [MenuBar.Item] {
                    let open = MenuBar.isOpen(hako)
                    let items = MenuBar.items(of: hako)
                    let place = items.first.map { "\($0.title) \($0.frame)" } ?? "no items"
                    let icon = MenuBar.iconFrame(of: hako).map { "\($0.minX)" } ?? "none"
                    let now = "\(open ? "open" : "closed"), \(place), icon \(icon)"
                    if now != last {
                        seen += " | \(at()) ms: \(now)"
                        last = now
                    }
                    return items
                }
                try await Pointer.click(at: point)
                var opened: Int?
                while at() < 6000 {
                    let items = look()
                    if opened == nil, MenuBar.isOpen(hako) { opened = at() }
                    if let opened, at() - opened > 600, let item = items.first {
                        seen += " | \(at()) ms: click"
                        try await Pointer.click(
                            at: CGPoint(x: item.frame.midX, y: item.frame.midY))
                        break
                    }
                    try await pause(.milliseconds(20))
                }
                let clicked = Date.now
                while Date.now.timeIntervalSince(clicked) < 4, !SettingsWindow.isInFront(hako) {
                    _ = look()
                    try await pause(.milliseconds(20))
                }
                let done = SettingsWindow.isInFront(hako)
                say("probe still \(still) ms, \(done ? "opened" : "NOT OPENED"):\(seen)")
            }
        }
    }
}
