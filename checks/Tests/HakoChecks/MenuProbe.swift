import CoreGraphics
import Foundation
import HakoDriver
import Testing

extension Checks {
    /// A probe, not for merge.
    @Suite struct MenuProbe {
        @Test("the menu of a Hako that is busy as its icon is clicked")
        func busy() async throws {
            try await withHako(["--login"] + japanese) { hako in
                let icon = try await MenuBar.settledIconFrame(of: hako)
                let point = CGPoint(x: icon.midX, y: icon.midY)
                for round in 1...3 {
                    for busy in [0, 200, 400, 600, 800, 1200] {
                        try await Pointer.move(to: point)
                        let pid = hako.pid
                        if busy > 0 {
                            kill(pid, SIGSTOP)
                            DispatchQueue.global().asyncAfter(
                                deadline: .now() + .milliseconds(busy)
                            ) { kill(pid, SIGCONT) }
                        }
                        let start = Date.now
                        try await Pointer.click(at: point)
                        var seen = ""
                        var last = ""
                        while Date.now.timeIntervalSince(start) < 3 {
                            let open = MenuBar.isOpen(hako)
                            let first = MenuBar.items(of: hako).first
                            let now =
                                "\(open ? "open" : "closed") \(first.map { "\($0.frame)" } ?? "-")"
                            if now != last {
                                let at = Int(Date.now.timeIntervalSince(start) * 1000)
                                seen += " | \(at) ms: \(now)"
                                last = now
                            }
                            try await pause(.milliseconds(20))
                        }
                        say("probe \(round), busy \(busy) ms:\(seen)")
                        try await Keyboard.press(.escape)
                        try await pause(.milliseconds(500))
                    }
                }
            }
        }
    }
}
