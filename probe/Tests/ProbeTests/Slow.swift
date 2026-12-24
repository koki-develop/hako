import Foundation
import Testing

func say(_ line: String) { FileHandle.standardError.write(Data((line + "\n").utf8)) }

@Suite(.serialized) struct Slow {
    @Test func one() async throws {
        say("ok: said in one")
        try await Task.sleep(for: .seconds(2))
    }
    @Test func two() async throws {
        say("ok: said in two")
        try await Task.sleep(for: .seconds(2))
        say("ok: said at the end of two")
        if ProcessInfo.processInfo.environment["HANG"] != nil {
            try await Task.sleep(for: .seconds(600))
        }
    }
}
