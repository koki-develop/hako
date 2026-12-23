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
    @Test("what VoiceOver says when nothing is found", arguments: 1...3)
    func saysNothingFound(round: Int) async throws {
      try await withHako(japanese) { hako in
        _ = try await showAgain(hako)
        try await pause(.seconds(1))
        for opening in 1...2 {
          for letter in ["s", "z", "z", "z"] {
            try await mark("opening \(opening): type \(letter)")
            try await Keyboard.type(letter)
            try await pause(.seconds(3))
          }
          for left in ["szz", "sz", "s"] {
            try await mark("delete: \(left) is left")
            try await Keyboard.press(.delete)
            try await pause(.seconds(3))
          }
          try await mark("type zzz")
          try await Keyboard.type("zzz")
          try await pause(.seconds(3))
          try await mark("escape")
          try await Keyboard.press(.escape)
          try await pause(.seconds(2))
          try await mark("option+space")
          try await Keyboard.optionSpace()
          try await pause(.seconds(3))
        }
        try await mark("end")
      }
    }
  }
}
