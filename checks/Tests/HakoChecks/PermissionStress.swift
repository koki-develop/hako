import Foundation
import HakoDriver
import Testing

extension Checks {
    /// A probe, not for merge.
    @Suite struct PermissionStress {
        @Test("macOS counts the permissions again each time it stops")
        func changes() throws {
            try HakoApp.requireCI()
            let asking = Process()
            asking.executableURL = URL(fileURLWithPath: "/bin/sh")
            asking.arguments = [
                "-c",
                "end=$(($(date +%s) + 130)); for n in 1 2 3; do while [ $(date +%s) -lt $end ]; do osascript -l JavaScript -e \"ObjC.import('ApplicationServices'); $.AXIsProcessTrusted()\" >/dev/null 2>&1; done & done; wait",
            ]
            try asking.run()
            defer { asking.terminate() }
            let start = Date.now
            var rounds = 0
            while Date.now.timeIntervalSince(start) < 130 {
                try Permission.control.forget()
                try Permission.control.give()
                rounds += 1
            }
            try Permission.control.forget()
            say("\(rounds) rounds")
        }
    }
}
