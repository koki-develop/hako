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
        @Test("what VoiceOver says")
        func says() async throws {
            try await withTestApps(TestApps.thirty) { _ in
                try await withHako(japanese) { hako in
                    try await mark("show")
                    _ = try await showAgain(hako)
                    try await pause(.seconds(2))
                    say(Accessibility.dump(hako))
                    try await mark("type hakocheck")
                    try await Keyboard.type("hakocheck")
                    try await pause(.seconds(2))
                    say(Accessibility.dump(hako))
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
                    say(Accessibility.dump(hako))
                    try await mark("type 2: the first app changes")
                    try await Keyboard.type("2")
                    try await mark("type zz: nothing is listed")
                    try await Keyboard.type("zz")
                    try await pause(.seconds(1))
                    say(Accessibility.dump(hako))
                    try await mark("escape")
                    try await Keyboard.press(.escape)
                    try await mark("option+space")
                    try await Keyboard.optionSpace()
                    try await mark("ctrl+n")
                    try await Keyboard.press(.n, .maskControl)
                    try await mark("end")
                }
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
                    say(Accessibility.dump(hako))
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
