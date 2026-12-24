import Foundation
import HakoDriver

/// Fails when the window did not show whole from its first frame, and leaves the
/// frames as attachments: what each measured, and pictures of the first one that
/// is wrong and of the last.
func judge(_ verdict: FirstShowVerdict, of window: String) async throws {
    if let failure = verdict.failure(of: window) {
        let folder = FileManager.default.temporaryDirectory
        let name = "first-show-\(window.filter(\.isLetter))"
        let frames = folder.appending(path: "\(name).txt")
        await attach([frames]) {
            try (FirstShowVerdict.summary(verdict.looks) + "\n").write(
                to: frames, atomically: true, encoding: .utf8)
        }
        for (look, which) in [(verdict.partial.first, "wrong"), (verdict.looks.last, "settled")] {
            guard let picture = look?.picture else { continue }
            let file = folder.appending(path: "\(name)-\(which).png")
            await attach([file]) { try picture.write(to: file) }
        }
        throw CheckFailure(failure)
    }
    say(
        "ok: \(window) showed whole from its first frame"
            + " (\(verdict.shown.count) frames, first \(verdict.shown.first.map(\.description) ?? "none"),"
            + " settled \(verdict.looks.last.map(\.description) ?? "none"))"
    )
}
