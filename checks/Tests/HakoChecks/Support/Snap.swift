import Foundation
import HakoDriver

/// Prints a picture of the screen to the log.
func snap(_ name: String) {
    let file = FileManager.default.temporaryDirectory.appending(path: "snap-\(name).png")
    let small = FileManager.default.temporaryDirectory.appending(path: "snap-\(name).jpg")
    do {
        try Screen.shootAll(to: file)
        try run(
            "/usr/bin/sips",
            ["-s", "format", "jpeg", "-Z", "1280", file.path, "--out", small.path])
        let text = try Data(contentsOf: small).base64EncodedString()
        var rest = Substring(text)
        while !rest.isEmpty {
            say("SNAP \(name) \(rest.prefix(3000))")
            rest = rest.dropFirst(3000)
        }
        say("SNAPEND \(name)")
    } catch {
        say("no picture: \(error)")
    }
}
