import ApplicationServices
import Foundation

extension BotsWindow {
    /// What of these kinds is in the window, with its names and where it is.
    public static func parts(_ roles: [String], in hako: Hako) -> [(name: String, frame: CGRect)] {
        guard let window = window(of: hako) else { return [] }
        return roles.flatMap { all($0, in: window) }.map { element in
            let name = Accessibility.attribute(element, "AXDescription") as? String ?? ""
            let title = Accessibility.attribute(element, "AXTitle") as? String ?? ""
            return (name: name.isEmpty ? title : name, frame: Accessibility.frame(element))
        }
    }

    /// Prints a picture of the window to the log.
    public static func trialShot(_ name: String, in hako: Hako) throws {
        guard let window = windows(of: hako).first else {
            print("TRIAL no window for \(name)")
            return
        }
        let png = FileManager.default.temporaryDirectory.appending(path: "trial-\(name).png")
        let jpg = FileManager.default.temporaryDirectory.appending(path: "trial-\(name).jpg")
        try Screen.shoot(window: window.id, to: png)
        _ = try run(
            "/usr/bin/sips",
            ["-s", "format", "jpeg", "-s", "formatOptions", "80", png.path, "--out", jpg.path])
        let text = try Data(contentsOf: jpg).base64EncodedString()
        var at = text.startIndex
        var number = 0
        while at < text.endIndex {
            let end = text.index(at, offsetBy: 4000, limitedBy: text.endIndex) ?? text.endIndex
            print("SHOT \(name) \(number) \(text[at..<end])")
            at = end
            number += 1
        }
    }
}
