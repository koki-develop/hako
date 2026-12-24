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
        ShowLook(
            time: time, top: kind.top, bottom: kind.bottom, edges: kind.edges, grey: kind.grey,
            picture: GreyPicture(width: 0, height: 0, pixels: []))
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

    /// What the launcher measured on the Macs of CI, in its first frame and once
    /// settled.
    @Test("tells the launcher without its icons from the whole one, as measured on CI")
    func measured() {
        func problems(_ first: Int, _ settled: Int) -> [String] {
            Self.problems([
                Self.look(2, (true, true, first, 30)), Self.look(3, (true, true, settled, 31)),
            ])
        }
        for (first, settled) in [(1046, 1355), (1046, 1290), (1101, 1339)] {
            #expect(!problems(first, settled).isEmpty)
        }
        #expect(problems(1339, 1355).isEmpty)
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

    /// The settings, drawn small: the buttons of the window, a side that gets
    /// lighter once they have the keyboard, the version on it, and the hotkey.
    static func settings(
        _ time: Double, version: Bool = true, hotkey: Bool = true, keyboard: Bool = true
    ) -> ShowLook {
        let (width, height) = (200, 100)
        var pixels = [UInt8](repeating: 30, count: width * height)
        func fill(_ columns: Range<Int>, _ rows: Range<Int>, _ grey: UInt8) {
            for y in rows { for x in columns { pixels[y * width + x] = grey } }
        }
        fill(0..<80, 0..<height, keyboard ? 65 : 50)
        fill(8..<14, 8..<14, keyboard ? 120 : 80)
        fill(0..<width, 0..<1, keyboard ? 90 : 60)
        if version { fill(20..<30, 90..<94, 200) }
        if hotkey { fill(160..<190, 40..<50, 200) }
        // Each lacks so little that the edges alone do not tell.
        let edges = 1000 - (version ? 0 : 50) - (hotkey ? 0 : 100)
        return ShowLook(
            time: time, top: true, bottom: true, edges: edges, grey: keyboard ? 48 : 43,
            picture: GreyPicture(width: width, height: height, pixels: pixels))
    }

    static func problemsOfSettings(_ first: ShowLook) -> [String] {
        FirstShowVerdict([first, settings(3)], still: true).problems(of: "the settings")
    }

    @Test("passes when a window that does not change is the same from its first frame")
    func sameFromTheStart() {
        #expect(Self.problemsOfSettings(Self.settings(2)).isEmpty)
    }

    @Test("passes when macOS draws the window anew as it gets the keyboard")
    func beforeTheKeyboard() {
        #expect(Self.problemsOfSettings(Self.settings(2, keyboard: false)).isEmpty)
    }

    @Test("fails when a small part of a window that does not change comes later")
    func partLater() {
        let firsts = [
            Self.settings(2, version: false), Self.settings(2, hotkey: false),
            Self.settings(2, version: false, keyboard: false),
            Self.settings(2, version: false, hotkey: false, keyboard: false),
        ]
        for first in firsts {
            #expect(Self.problemsOfSettings(first).first?.contains("in 1 of 2 frames") == true)
        }
    }

    @Test("passes when a small part of the launcher comes later")
    func partOfTheLauncherLater() {
        let looks = [Self.settings(2, version: false), Self.settings(3)]
        #expect(FirstShowVerdict(looks).problems().isEmpty)
    }
}
