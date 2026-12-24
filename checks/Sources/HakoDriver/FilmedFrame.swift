import Foundation

/// What was measured in a frame of a film.
protocol FilmedFrame: CustomStringConvertible {
    /// When macOS says the screen showed it, and when it came: see `ScreenFrame`.
    var time: Double { get }
    var cameAt: Double { get }
}

extension Sequence where Element: FilmedFrame {
    /// How many frames there are, and the last one, by the time the screen showed
    /// it. When it came is there too: a last frame that came long after its time
    /// may show what the check did after that time.
    var ending: String {
        let frames = sorted { ($0.time, $0.cameAt) < ($1.time, $1.cameAt) }
        guard let last = frames.last else { return "no frame judged" }
        return "\(frames.count) frames judged, the last: \(last), came at "
            + String(format: "%.3f", last.cameAt)
    }
}
