import CoreGraphics
import Foundation
import HakoDriver

/// The contrast WCAG asks of text.
let textContrast = 4.5

/// A picture of the screen once a window of Hako, the launcher unless given,
/// has stopped changing: the glass and the page take a moment to follow a
/// change. Two pictures half a second apart agree on the window's mean
/// luminance to within 0.01.
func settledPicture(
    _ hako: Hako, of window: (Hako) throws -> CGRect = Launcher.frame
) async throws -> Picture {
    var last: Double?
    var picture: Picture?
    try await wait(for: "the window stops changing", in: hako, every: .milliseconds(500)) {
        let frame = try window(hako)
        let shot = try Picture.screen()
        let mean = try shot.meanLuminance(in: frame)
        defer { (last, picture) = (mean, shot) }
        return last.map { abs($0 - mean) < 0.01 } ?? false
    }
    try? FileManager.default.createDirectory(atPath: "/tmp/pics", withIntermediateDirectories: true)
    try? Screen.shootAll(
        to: URL(filePath: "/tmp/pics/\(Int(Date().timeIntervalSince1970))-settled.png"))
    return picture!
}

/// How text reads on what is behind it: the luminance of each and their
/// contrast.
struct Reading: CustomStringConvertible {
    let ink: Double
    let behind: Double
    var ratio: Double { contrast(ink, behind) }

    var description: String {
        "contrast: \(format(ratio)), letters: \(format(ink)), behind: \(format(behind))"
    }
}

/// How the text in `text` reads on the middle of `background`, taking the
/// pixel of the text farthest from the background, as WCAG measures the
/// letters and not their smoothed edges.
func textOn(_ picture: Picture, text: CGRect, background: CGRect) throws -> Reading {
    let behind = median(picture.luminances(in: background))
    let letters = picture.luminances(in: text)
    guard let ink = letters.max(by: { abs($0 - behind) < abs($1 - behind) }) else {
        throw CheckFailure("the picture of the screen has nothing at \(text)")
    }
    return Reading(ink: ink, behind: behind)
}

func format(_ value: Double) -> String {
    String(format: "%.2f", value)
}
