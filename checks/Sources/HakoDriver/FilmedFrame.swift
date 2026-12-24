/// What was measured in a frame of a film.
protocol FilmedFrame: CustomStringConvertible {
    /// When macOS says the screen showed it, and when it came: see `ScreenFrame`.
    /// Both are in what a check says of the frame: one that came long after its
    /// time may show what the check did after that time.
    var time: Double { get }
    var cameAt: Double { get }
}

extension Sequence where Element: FilmedFrame {
    /// How many frames there are, and the last one, by the time the screen showed
    /// it.
    var ending: String {
        let frames = sorted { ($0.time, $0.cameAt) < ($1.time, $1.cameAt) }
        guard let last = frames.last else { return "no frame judged" }
        return "\(frames.count) frames judged, the last: \(last)"
    }
}
