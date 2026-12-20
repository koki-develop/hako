import HakoDriver
import Testing

/// The verdict on a film of the launcher shown for the first time, on frames
/// made up here. It asks nothing of the screen, so it runs anywhere.
@Suite struct FirstShowVerdictTests {
    typealias Kind = (top: Bool, bottom: Bool, edges: Int, grey: Int)
    static let desktop: Kind = (false, false, 0, 255)
    static let input: Kind = (true, false, 30, 200)
    static let empty: Kind = (true, true, 40, 25)
    static let whole: Kind = (true, true, 1000, 30)
    /// The whole launcher fading in over the white desktop: lighter all over,
    /// with its edges at less contrast.
    static let fadingIn: Kind = (true, true, 480, 125)
    /// The rows without their icons.
    static let noIcons: Kind = (true, true, 600, 28)

    static func look(_ time: Double, _ kind: Kind) -> ShowLook {
        ShowLook(time: time, top: kind.top, bottom: kind.bottom, edges: kind.edges, grey: kind.grey)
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
        let fewer: Kind = (true, true, 900, 30)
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

    @Test("passes when the whole launcher fades in")
    func fadesIn() {
        #expect(Self.problems([Self.look(2, Self.fadingIn), Self.look(3, Self.whole)]).isEmpty)
    }

    @Test("fails when an empty window fades in")
    func emptyFadesIn() {
        let emptyFading: Kind = (true, true, 20, 140)
        let problems = Self.problems([Self.look(2, emptyFading), Self.look(3, Self.whole)])
        #expect(problems.first?.contains("in 1 of 2 frames") == true)
    }

    @Test("fails when the rows first show without their icons")
    func iconsLater() {
        let problems = Self.problems([Self.look(2, Self.noIcons), Self.look(3, Self.whole)])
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
