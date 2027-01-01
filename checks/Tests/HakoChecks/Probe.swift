import Foundation
import HakoDriver
import Testing

/// PROBE, not for merge: which app is in front, and when that changes, as Hako starts.
extension Checks {
    @Suite struct Probe {
        @Test("who is in front as Hako starts", arguments: 1...8)
        func front(_ round: Int) async throws {
            try await withHako(["--login"] + japanese) { hako in
                try await TextEdit.typeInEmptyDocument("1")
                try await MenuBar.choose("設定…", in: hako)
                try await SettingsWindow.waitInFront(hako, "the settings open")
            }
            let file = "/tmp/hako-front-\(round).txt"
            let poll = Process()
            poll.executableURL = URL(fileURLWithPath: "/bin/sh")
            poll.arguments = [
                "-c",
                """
                last=""
                while :; do
                  now="$(lsappinfo info -only bundleID "$(lsappinfo front)" | tr '\\n' ' ')"
                  if [ "$now" != "$last" ]; then
                    echo "$(perl -MTime::HiRes=time -e 'printf "%.2f", time') $now" >>\(file)
                    last="$now"
                  fi
                  sleep 0.05
                done
                """,
            ]
            try poll.run()
            defer { poll.terminate() }
            try await withHako(["--login"] + japanese) { hako in
                let started = Date().timeIntervalSince1970
                try await pause(.seconds(round % 2 == 0 ? 14 : 3))
                let opened = Date().timeIntervalSince1970
                _ = try await MenuBar.open(hako)
                try await pause(.seconds(5))
                let text = (try? String(contentsOfFile: file, encoding: .utf8)) ?? ""
                let all = text.split(separator: "\n").map { line in
                    let parts = line.split(separator: " ", maxSplits: 1)
                    let at = (Double(parts[0]) ?? 0) - started
                    return "\(String(format: "%.2f", at)) \(parts.last ?? "")"
                }
                say(
                    "PROBE front \(round): menu asked for at"
                        + " \(String(format: "%.2f", opened - started)),"
                        + " still open: \(MenuBar.isOpen(hako)); \(all.joined(separator: " | "))")
                try await Keyboard.press(.escape)
            }
        }
    }
}
