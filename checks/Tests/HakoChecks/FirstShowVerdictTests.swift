import HakoDriver
import Testing

/// The verdict on a film of the launcher shown for the first time, on frames
/// made up here. It asks nothing of the screen, so it runs anywhere.
@Suite struct FirstShowVerdictTests {
    static let desktop = (top: false, bottom: false, edges: 0)
    static let input = (top: true, bottom: false, edges: 30)
    static let empty = (top: true, bottom: true, edges: 40)
    static let whole = (top: true, bottom: true, edges: 1000)

    static func look(_ time: Double, _ look: (top: Bool, bottom: Bool, edges: Int)) -> ShowLook {
        ShowLook(time: time, top: look.top, bottom: look.bottom, edges: look.edges)
    }

    static func problems(_ looks: [ShowLook]) -> [String] {
        FirstShowVerdict(looks).problems()
    }

    @Test("passes when the launcher is whole from its first frame")
    func wholeFromTheStart() {
        #expect(
            Self.problems([
                Self.look(1, Self.desktop), Self.look(2, Self.whole), Self.look(3, Self.whole),
            ]).isEmpty)
    }

    @Test("passes when an icon of another app comes later")
    func iconComesLater() {
        let fewer = (top: true, bottom: true, edges: 900)
        #expect(Self.problems([Self.look(2, fewer), Self.look(3, Self.whole)]).isEmpty)
    }

    @Test("fails when the launcher first shows its input alone")
    func inputAlone() {
        let problems = Self.problems([
            Self.look(1, Self.input), Self.look(2, Self.empty), Self.look(3, Self.whole),
        ])
        #expect(problems.count == 1)
        #expect(problems.first?.contains("in 2 of 3 frames") == true)
    }

    @Test("fails when the launcher first shows as tall as it gets, empty")
    func emptyFirst() {
        let problems = Self.problems([Self.look(2, Self.empty), Self.look(3, Self.whole)])
        #expect(problems.count == 1)
        #expect(problems.first?.contains("in 1 of 2 frames") == true)
    }

    @Test("fails when the film does not end on the launcher with its list")
    func notMeasured() {
        let problems = Self.problems([Self.look(1, Self.whole), Self.look(2, Self.desktop)])
        #expect(problems.first?.contains("does not measure it") == true)
    }

    @Test("measures the frames in the order the screen showed them")
    func inOrder() {
        #expect(
            Self.problems([Self.look(3, Self.whole), Self.look(1, Self.desktop)]).isEmpty)
    }
}
