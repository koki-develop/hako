import Foundation
import HakoDriver

/// Fails when the window did not show whole from its first frame, and leaves the
/// frames as attachments: what each measured, and pictures of the first one that
/// is wrong and of the last.
func judge(_ verdict: FirstShowVerdict, of window: String) async throws {
    let problems = verdict.problems(of: window)
    if !problems.isEmpty {
        let folder = FileManager.default.temporaryDirectory
        let name = "first-show-\(window.filter(\.isLetter))"
        let frames = folder.appending(path: "\(name).txt")
        try (FirstShowVerdict.summary(verdict.looks) + "\n").write(
            to: frames, atomically: true, encoding: .utf8)
        await attach([frames])
        for (look, which) in [(verdict.partial.first, "wrong"), (verdict.looks.last, "settled")] {
            guard let picture = look?.picture else { continue }
            let file = folder.appending(path: "\(name)-\(which).png")
            try picture.write(to: file)
            await attach([file])
        }
    }
    try check(
        problems.isEmpty,
        problems.joined(separator: "; ") + " (frame by frame: "
            + FirstShowVerdict.summary(verdict.shown.prefix(12).map { $0 }) + ")")
    say(
        "ok: \(window) showed whole from its first frame"
            + " (\(verdict.shown.count) frames, first \(verdict.shown.first.map(\.description) ?? "none"),"
            + " settled \(verdict.looks.last.map(\.description) ?? "none"))"
    )
}
