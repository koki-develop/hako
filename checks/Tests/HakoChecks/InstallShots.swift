import Foundation
import HakoDriver
import Testing

extension Checks {
    @Suite struct InstallShots {
        @Test("shoots the window", arguments: [MacLook(.light, .white), MacLook(.dark, .black)])
        func shoots(_ look: MacLook) async throws {
            let made = try TestExtension()
            defer { made.remove() }
            let file = try made.pack()
            let broken = FileManager.default.temporaryDirectory.appending(path: "broken.hakoext")
            try Data("no zip".utf8).write(to: broken)
            defer { try? FileManager.default.removeItem(at: broken) }
            let name = look.mode.rawValue
            try await withHako(["--login"] + japanese, look: look) { hako in
                hako.expectedErrors.append("a file cannot be installed")
                try await Record.wait(
                    for: "Hako listens", in: hako, lines: "registered the global hotkeys")
                for (shot, opened) in [("install", file), ("replace", file), ("failed", broken)] {
                    try hako.open(opened)
                    try await InstallWindow.waitInFront(hako, "it shows")
                    try await pause(.seconds(1), while: "it settles")
                    var files: [URL] = []
                    for window in InstallWindow.windows(of: hako) {
                        let one = FileManager.default.temporaryDirectory
                            .appending(path: "shot-\(shot)-\(name).png")
                        try Screen.shoot(window: window.id, to: one)
                        files.append(one)
                    }
                    let all = FileManager.default.temporaryDirectory
                        .appending(path: "shot-\(shot)-\(name)-screen.png")
                    try Screen.shootAll(to: all)
                    for file in files + [all] {
                        let small = file.deletingPathExtension().appendingPathExtension("jpg")
                        try run(
                            "/usr/bin/sips",
                            [
                                "-s", "format", "jpeg", "-s", "formatOptions", "85", file.path,
                                "--out", small.path,
                            ])
                        let text = try Data(contentsOf: small).base64EncodedString()
                        print("SHOT \(small.lastPathComponent) \(text)")
                    }
                    try await Keyboard.press(.enter)
                    try await InstallWindow.waitClosed(hako, "it closes")
                }
            }
            throw CheckFailure("only to keep the pictures")
        }
    }
}
