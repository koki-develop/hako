import HakoDriver
import Testing

/// The verdict on a recording of the launcher hidden and shown again, on frames
/// written here. It asks nothing of the screen, so it runs anywhere. But where a
/// test says otherwise, the check goes to hide the launcher at 9 seconds, has the
/// picture of the screen without it at 11, and goes to press Option+Space at 12.
@Suite struct ReopenVerdictTests {
    static let withText = (brightness: 224, edges: 300)
    /// The launcher with the text, fading in over the dark desktop.
    static let dimText = (brightness: 90, edges: 120)
    static let empty = (brightness: 226, edges: 0)
    static let desktop = (brightness: 0, edges: 0)

    /// The launcher with the text, the desktop once it is hidden, and the
    /// launcher shown again empty.
    static let shownAgainEmpty = [
        frame(8.5, withText), frame(9.9, withText), frame(10.1, desktop), frame(13.4, empty),
        frame(14.0, empty),
    ]

    /// The same with no frame of the desktop: the recording sends a frame only
    /// when the screen changes, and the one of the desktop can go missing.
    static let withoutTheDesktop = [
        frame(8.5, withText), frame(9.9, withText), frame(13.4, empty), frame(14.0, empty),
    ]

    static func frame(_ time: Double, _ look: (brightness: Int, edges: Int)) -> Frame {
        Frame(time: time, cameAt: time + 0.01, brightness: look.brightness, edges: look.edges)
    }

    static func verdict(
        _ frames: [Frame], whileHidden: (brightness: Int, edges: Int) = desktop
    ) -> [String] {
        whole(frames, whileHidden: whileHidden).problems(hiddenBy: "Escape")
    }

    static func whole(
        _ frames: [Frame], whileHidden: (brightness: Int, edges: Int) = desktop
    ) -> ReopenVerdict {
        ReopenVerdict(
            frames, hidingAt: 9, pictureAt: 11, pressedAt: 12,
            whileHidden: Look(brightness: whileHidden.brightness, edges: whileHidden.edges))
    }

    @Test("passes when the launcher shown again is empty")
    func shownEmpty() {
        #expect(Self.verdict(Self.shownAgainEmpty).isEmpty)
    }

    /// Two recordings made on a runner, in seconds from the time the check saw that
    /// macOS lists no launcher any more: the last frames with the text, the first
    /// without it, and the first of the launcher shown again. The last one with the
    /// text came 6 and 7 ms after that time.
    @Test(
        "passes when the screen shows the text for a moment after macOS lists no launcher",
        arguments: [
            // Hidden by Enter.
            (
                hidingAt: -1.5624, pressedAt: 1.0392,
                frames: [
                    frame(-0.1444, (248, 311)), frame(-0.0111, (249, 314)),
                    frame(0.0056, (249, 314)), frame(0.0222, (0, 0)), frame(2.0889, (251, 0)),
                ]
            ),
            // Hidden by another app.
            (
                hidingAt: -0.1587, pressedAt: 1.0757,
                frames: [
                    frame(-0.1101, (248, 311)), frame(-0.0101, (249, 314)),
                    frame(0.0066, (249, 314)), frame(0.0233, (0, 0)), frame(2.2066, (251, 0)),
                ]
            ),
        ])
    func textLeftOnTheScreen(
        _ recorded: (hidingAt: Double, pressedAt: Double, frames: [Frame])
    ) {
        let problems = ReopenVerdict(
            recorded.frames, hidingAt: recorded.hidingAt, pictureAt: 1,
            pressedAt: recorded.pressedAt, whileHidden: Look(brightness: 0, edges: 0)
        ).problems(hiddenBy: "Enter")
        #expect(problems.isEmpty)
    }

    @Test("passes when a frame before the launcher is hidden has no text")
    func noTextYet() {
        #expect(Self.verdict([Self.frame(8.0, Self.empty)] + Self.shownAgainEmpty).isEmpty)
    }

    @Test("passes without a frame of the desktop while the launcher is hidden")
    func noFrameOfTheDesktop() {
        #expect(Self.verdict(Self.withoutTheDesktop).isEmpty)
    }

    @Test(
        "fails when a frame of the launcher shown again has the text, bright or fading in",
        arguments: [shownAgainEmpty, withoutTheDesktop], [withText, dimText])
    func textShownAgain(_ frames: [Frame], _ text: (brightness: Int, edges: Int)) {
        let problems = Self.verdict(frames + [Self.frame(13.3, text)])
        #expect(problems.count == 1)
        #expect(
            problems.first?.contains(
                "had the text it was hidden with, in 1 frames, the first 1.30 s after") == true)
    }

    @Test("fails when a frame while the launcher is hidden has the text")
    func textWhileHidden() {
        let problems = Self.verdict(Self.shownAgainEmpty + [Self.frame(10.5, Self.withText)])
        #expect(problems.count == 1)
        #expect(
            problems.first?.contains(
                "had the text it was hidden with, in 1 frames, the first -1.50 s after") == true)
    }

    @Test("fails when a frame after the picture has the text, without a frame of the desktop")
    func textAfterThePicture() {
        let problems = Self.verdict(Self.withoutTheDesktop + [Self.frame(11.5, Self.withText)])
        #expect(problems.count == 1)
        #expect(problems.first?.contains("had the text it was hidden with, in 1 frames") == true)
    }

    @Test("fails when no frame before the launcher is hidden has the text")
    func noTextBefore() {
        let problems = Self.verdict(Array(Self.shownAgainEmpty.dropFirst(2)))
        #expect(problems.count == 1)
        #expect(problems.first?.contains("does not measure the launcher") == true)
    }

    @Test("fails when no frame after Option+Space has the launcher")
    func notShownAgain() {
        let problems = Self.verdict(Array(Self.shownAgainEmpty.prefix(3)))
        #expect(problems.count == 1)
        #expect(problems.first?.contains("did not see the launcher shown again") == true)
    }

    @Test("fails when the picture taken while it is hidden still has the launcher")
    func stillOnTheScreen() {
        let problems = Self.verdict(Self.shownAgainEmpty, whileHidden: Self.empty)
        #expect(problems.count == 1)
        #expect(problems.first?.contains("is still on the screen while it is hidden") == true)
    }

    @Test("says each look the recording had, from when, and what came last")
    func saysTheRecording() {
        #expect(
            Self.whole(Self.shownAgainEmpty).recording == """
                5 frames judged, the last: 14.000 (came 14.010) 226 0; the launcher hidden at \
                9.000, the picture 2.00 s after that, Option+Space 3.00 s after it; brightness and \
                edges, in seconds from then: -0.50 s (came -0.49 s) 224 300 x2, 1.10 s (came 1.11 s) \
                0 0 x1, 4.40 s (came 4.41 s) 226 0 x2
                """)
    }

    @Test("says the recording when something is wrong, and nothing when not")
    func saysWhatIsWrong() {
        let wrong = Self.whole(Array(Self.shownAgainEmpty.prefix(3)))
        #expect(
            wrong.failure(hiddenBy: "Escape")
                == "the recording did not see the launcher shown again after Escape"
                + " (\(wrong.recording))")
        #expect(Self.whole(Self.shownAgainEmpty).failure(hiddenBy: "Escape") == nil)
    }
}
