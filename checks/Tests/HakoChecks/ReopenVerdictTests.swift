import HakoDriver
import Testing

/// The verdict on a recording of the launcher hidden and shown again, on frames
/// made up here: the launcher hidden at 10 seconds, Option+Space pressed at 12.
/// It asks nothing of the screen, so it runs anywhere.
@Suite struct ReopenVerdictTests {
    static let withText = (brightness: 224, edges: 300)
    static let empty = (brightness: 226, edges: 0)
    static let desktop = (brightness: 0, edges: 0)

    /// The launcher with the text, then shown again empty, with no frame of the
    /// dark desktop between them: the recording sends a frame only when the
    /// screen changes, and the one of the desktop can go missing.
    static let shownAgainEmpty = [
        frame(9.0, withText), frame(9.5, empty), frame(12.4, empty), frame(13.0, empty),
    ]

    static func frame(_ time: Double, _ look: (brightness: Int, edges: Int)) -> Frame {
        Frame(time: time, brightness: look.brightness, edges: look.edges)
    }

    static func verdict(
        _ frames: [Frame], whileHidden: (brightness: Int, edges: Int) = desktop
    ) -> [String] {
        ReopenVerdict(
            frames, hiddenAt: 10, pressedAt: 12,
            whileHidden: Look(brightness: whileHidden.brightness, edges: whileHidden.edges)
        ).problems(hiddenBy: "Escape")
    }

    @Test("passes without a frame of the desktop while the launcher is hidden")
    func noFrameOfTheDesktop() {
        #expect(Self.verdict(Self.shownAgainEmpty).isEmpty)
    }

    @Test("fails when a frame of the launcher shown again has the text")
    func textShownAgain() {
        let problems = Self.verdict(Self.shownAgainEmpty + [Self.frame(13.5, Self.withText)])
        #expect(problems.count == 1)
        #expect(problems.first?.contains("had the text it was hidden with, in 1 frames") == true)
    }

    @Test("fails when a frame while the launcher is hidden has the text")
    func textWhileHidden() {
        let problems = Self.verdict(Self.shownAgainEmpty + [Self.frame(11.0, Self.withText)])
        #expect(problems.count == 1)
        #expect(problems.first?.contains("had the text it was hidden with, in 1 frames") == true)
    }

    @Test("fails when no frame before the launcher is hidden has the text")
    func noTextBefore() {
        let problems = Self.verdict(Array(Self.shownAgainEmpty.dropFirst()))
        #expect(problems.count == 1)
        #expect(problems.first?.contains("does not measure the launcher") == true)
    }

    @Test("fails when no frame after Option+Space has the launcher")
    func notShownAgain() {
        let problems = Self.verdict(Array(Self.shownAgainEmpty.prefix(2)))
        #expect(problems.count == 1)
        #expect(problems.first?.contains("did not see the launcher shown again") == true)
    }

    @Test("fails when the picture taken while it is hidden still has the launcher")
    func stillOnTheScreen() {
        let problems = Self.verdict(Self.shownAgainEmpty, whileHidden: Self.empty)
        #expect(problems.count == 1)
        #expect(problems.first?.contains("is still on the screen while it is hidden") == true)
    }
}
