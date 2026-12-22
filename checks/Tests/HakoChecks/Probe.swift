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
        @Test("what VoiceOver says once an app opens", arguments: 1...3)
        func says(round: Int) async throws {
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

        @Test("a scroll by hand", arguments: ["hakocheck", "hakocheck "])
        func scroll(text: String) async throws {
            try await withTestApps(TestApps.thirty) { _ in
                try await withHako(japanese) { hako in
                    _ = try await showAgain(hako)
                    try await mark("type '\(text)'")
                    try await Keyboard.type(text)
                    try await mark("ctrl+n")
                    try await Keyboard.press(.n, .maskControl)
                    try await pause(.seconds(1))
                    try await mark("wheel")
                    let row = try point(
                        Accessibility.middle(ofRow: "HakoCheck03", in: hako), "HakoCheck03")
                    try await Pointer.wheel(at: row, pixels: -2000)
                    try await pause(.seconds(1))
                    say(Accessibility.view(of: hako).map { "\($0)" } ?? "none")

                    try await mark("ctrl+n")
                    try await Keyboard.press(.n, .maskControl)
                    try await pause(.seconds(1))
                    say(Accessibility.view(of: hako).map { "\($0)" } ?? "none")
                    try await mark("end")
                }
            }
        }

        @Test("VO keys")
        func keys() async throws {
            try await withTestApps(TestApps.thirty) { _ in
                try await withHako(japanese) { hako in
                    hako.opensAnAppThatFails = true
                    _ = try await showAgain(hako)
                    try await Keyboard.type("hakocheck")
                    try await Keyboard.press(.n, .maskControl)
                    for _ in 1...3 {
                        try await mark("VO+right")
                        try await Keyboard.press(.right, [.maskControl, .maskAlternate])
                    }
                    try await mark("VO+shift+down")
                    try await Keyboard.press(.down, [.maskControl, .maskAlternate, .maskShift])
                    try await mark("VO+right")
                    try await Keyboard.press(.right, [.maskControl, .maskAlternate])
                    try await mark("VO+space")
                    try await Keyboard.press(.space, [.maskControl, .maskAlternate])
                    try await mark("end")
                    say("launchers: \(Launcher.windows(of: hako).count)")
                }
            }
        }
    }
}
