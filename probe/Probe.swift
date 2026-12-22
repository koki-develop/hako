import Foundation
import HakoDriver
import Testing

private func mark(_ what: String) async throws {
  try await pause(.milliseconds(1500))
  say("\(Date().timeIntervalSince1970) >>> \(what)")
}

extension Checks {
  /// PROBE, not for merge.
  @Suite struct Probe {
    @Test("what VoiceOver says of the first letters typed", arguments: 1...4)
    func saysFirst(round: Int) async throws {
      try await withHako(japanese) { hako in
        _ = try await showAgain(hako)
        try await pause(.seconds(1))
        for opening in 1...2 {
          if round % 2 == 0 {
            try await mark("opening \(opening): type s")
            try await Keyboard.type("s")
            try await pause(.seconds(3))
          }
          try await mark("opening \(opening): type zz")
          try await Keyboard.type("zz")
          try await pause(.seconds(3))
          try await mark("escape")
          try await Keyboard.press(.escape)
          try await pause(.seconds(1))
          try await mark("option+space")
          try await Keyboard.optionSpace()
          try await pause(.seconds(2))
        }
        try await mark("end")
      }
    }
  }
}
