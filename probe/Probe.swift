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
    @Test("what VoiceOver says", arguments: 1...1)
    func says(round: Int) async throws {
      try await withTestApps(TestApps.thirty) { _ in
        try await withHako(japanese) { hako in
          try await mark("show")
          _ = try await showAgain(hako)
          try await pause(.seconds(2))

          try await mark("type hakocheck")
          try await Keyboard.type("hakocheck")
          try await pause(.seconds(2))

          for _ in 1...3 {
            try await mark("ctrl+n")
            try await Keyboard.press(.n, .maskControl)
          }
          try await mark("down")
          try await Keyboard.press(.down)
          try await mark("up")
          try await Keyboard.press(.up)
          try await mark("ctrl+p")
          try await Keyboard.press(.p, .maskControl)
          try await pause(.seconds(1))

          try await mark("type 2: the first app changes")
          try await Keyboard.type("2")
          try await mark("type zz: nothing is listed")
          try await Keyboard.type("zz")
          try await pause(.seconds(1))

          try await mark("delete, delete: apps are listed again")
          try await Keyboard.press(.delete, times: 2)
          try await mark("escape")
          try await Keyboard.press(.escape)
          try await mark("option+space")
          try await Keyboard.optionSpace()
          try await mark("ctrl+n")
          try await Keyboard.press(.n, .maskControl)
          try await mark("paste hakocheck29: a row that was not drawn")
          try await Keyboard.paste("hakocheck29", into: hako)
          try await pause(.seconds(1))
          try await mark("escape")
          try await Keyboard.press(.escape)
          try await mark("option+space")
          try await Keyboard.optionSpace()
          try await mark("type hakocheck, enter")
          try await Keyboard.type("hakocheck")
          try await Keyboard.press(.enter)
          try await pause(.seconds(2))
          try await mark("end")
        }
      }
    }

    @Test("what VoiceOver says as it opens again")
    func saysOpeningAgain() async throws {
      try await withHako(japanese) { hako in
        _ = try await showAgain(hako)
        for text in ["term", "", "calc", "", "text", "s", "", "term"] {
          try await mark("type '\(text)'")
          if !text.isEmpty { try await Keyboard.type(text) }
          try await pause(.seconds(1))
          try await mark("escape again")
          try await Keyboard.press(.escape)
          try await mark("option+space again")
          try await Keyboard.optionSpace()
          try await pause(.seconds(1))
        }
        try await mark("end")
      }
    }

    @Test("what VoiceOver says when it closes with nothing listed", arguments: 1...2)
    func saysClosedEmpty(round: Int) async throws {
      try await withHako(japanese) { hako in
        _ = try await showAgain(hako)
        try await mark("type zzzzzz")
        try await Keyboard.type("zzzzzz")
        try await pause(.seconds(2))
        try await mark("escape with nothing listed")
        try await Keyboard.press(.escape)
        try await pause(.seconds(3))
        try await mark("option+space")
        try await Keyboard.optionSpace()
        try await pause(.seconds(2))
        try await mark("end")
      }
    }

    @Test("what VoiceOver says once an app opens", arguments: 1...2)
    func saysOnceOpen(round: Int) async throws {
      try await withHako(japanese) { hako in
        _ = try await showAgain(hako)
        for name in ["textedit", "calculator"] {
          try await mark("type \(name), enter")
          try await Keyboard.type(name)
          try await pause(.seconds(1))
          try await Keyboard.press(.enter)
          try await pause(.seconds(5))
          try await mark("escape-free: option+space over it")
          try await Keyboard.optionSpace()
          try await pause(.seconds(2))
        }
        try await mark("escape")
        try await Keyboard.press(.escape)
        try await pause(.seconds(2))
        try await mark("end")
      }
    }
  }
}
