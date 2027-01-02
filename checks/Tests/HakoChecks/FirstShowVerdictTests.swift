import CoreGraphics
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

    static let place = CGRect(x: 585, y: 200, width: 750, height: 474)

    /// A frame that came as soon as the screen showed it, but where a test says
    /// otherwise.
    static func look(_ time: Double, _ kind: Kind, cameAt: Double? = nil) -> ShowLook {
        ShowLook(
            time: time, cameAt: cameAt ?? time, place: place, top: kind.top, bottom: kind.bottom,
            edges: kind.edges, grey: kind.grey,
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

    /// Some frames of a film of the welcome a Mac of CI made: macOS said the
    /// screen showed the last one, which came after Hako had stopped, 2 seconds
    /// before that.
    @Test("says what the last frame is and when it came")
    func saysTheLast() {
        let welcome: Kind = (true, true, 1936, 61)
        let failure = FirstShowVerdict([
            Self.look(456, Self.desktop), Self.look(457.017, welcome),
            Self.look(457.034, welcome), Self.look(458.601, Self.desktop, cameAt: 460.709),
        ]).failure(of: "the welcome")
        #expect(
            failure == """
                the last frame of the film is not the welcome with what it shows, so the film does \
                not measure it (4 frames judged, the last: 458.601 (came 460.709) top false bottom \
                false edges 0 grey 255; 2 with the welcome: 457.017 (came 457.017) top true bottom \
                true edges 1936 grey 61
                457.034 (came 457.034) top true bottom true edges 1936 grey 61)
                """)
    }

    /// Where the check looked tells a window that never came from one that was
    /// somewhere else.
    @Test("says where it looked when no frame has the window")
    func saysWhereItLooked() {
        let failure = FirstShowVerdict([Self.look(1, Self.desktop)]).failure()
        #expect(
            failure?.contains("1 frames judged, the last: 1.000 (came 1.000) top false") == true)
        #expect(
            failure?.hasSuffix("; none with the launcher, looked for at \(Self.place))") == true)
    }

    @Test("says that no frame came")
    func saysNoFrame() {
        let failure = FirstShowVerdict([]).failure()
        #expect(failure?.contains("does not measure it (no frame judged)") == true)
    }

    @Test("says the last frame too when an earlier one is wrong")
    func saysTheWrongAndTheLast() {
        let failure = FirstShowVerdict([Self.look(2, Self.empty), Self.look(3, Self.whole)])
            .failure()
        #expect(
            failure?.contains("first at 2.000 (came 2.000) top true bottom true edges 40") == true)
        #expect(
            failure?.contains(
                "the last: 3.000 (came 3.000) top true bottom true edges 1000 grey 30") == true)
    }

    @Test("says how many frames have the window when it leaves some of them out")
    func saysHowMany() {
        let looks = (1...13).map { Self.look(Double($0), Self.whole) }
        let failure = FirstShowVerdict(looks + [Self.look(14, Self.desktop)]).failure()
        #expect(failure?.contains("; 13 with the launcher, the first 12: 1.000 ") == true)
        #expect(failure?.contains("\n12.000 ") == true)
        #expect(failure?.contains("\n13.000 ") == false)
    }

    /// What the welcome had on a Mac of CI as macOS opened it with motion: the window from a
    /// smaller picture of it, and then in full.
    static let small: Kind = (true, false, 1541, 61)
    static let grown: Kind = (true, true, 1865, 61)
    static let bare: Kind = (true, true, 17, 50)

    static func problemsWithMotion(_ kinds: [Kind]) -> [String] {
        let looks = kinds.enumerated().map { look(Double($0.offset + 1), $0.element) }
        return FirstShowVerdict(looks, motion: true).problems(of: "the welcome")
    }

    @Test("passes when macOS opens the window with motion")
    func opensWithMotion() {
        #expect(
            Self.problemsWithMotion([Self.desktop, Self.small, Self.grown, Self.grown]).isEmpty)
        #expect(
            Self.problems([Self.look(1, Self.small), Self.look(2, Self.grown)]).first?
                .contains("in 1 of 2 frames") == true)
    }

    @Test("fails when what the window shows is gone for a moment")
    func goneForAMoment() {
        let problems = Self.problemsWithMotion([Self.small, Self.grown, Self.bare, Self.grown])
        #expect(problems.first?.contains("in 1 of 4 frames, first at 3.000") == true)
    }

    @Test("fails when what the window shows is gone for good")
    func goneForGood() {
        let problems = Self.problemsWithMotion([Self.small, Self.grown, Self.bare])
        #expect(problems.first?.contains("in 1 of 3 frames, first at 3.000") == true)
    }

    @Test("fails when the window opens with motion and nothing on it")
    func opensBare() {
        let bareSmall: Kind = (true, false, 12, 50)
        let problems = Self.problemsWithMotion([bareSmall, Self.bare, Self.grown])
        #expect(problems.first?.contains("in 2 of 3 frames, first at 1.000") == true)
    }

    @Test("fails when nothing comes on the window")
    func neverWhole() {
        let empty: Kind = (true, true, 0, 50)
        #expect(
            Self.problemsWithMotion([Self.desktop, empty]).first?.contains("does not measure it")
                == true)
    }

    /// The files with the pictures are not at hand to all who read the log.
    @Test("draws the first wrong frame and the last in letters")
    func sketches() {
        func look(_ time: Double, dark rows: Int) -> ShowLook {
            let pixels = (0..<32).flatMap { row in
                [UInt8](repeating: row < rows ? 0 : 255, count: 60)
            }
            return ShowLook(
                time: time, cameAt: time, place: Self.place, top: true, bottom: rows == 32,
                edges: 10, grey: 30, picture: GreyPicture(width: 60, height: 32, pixels: pixels))
        }
        let (dark, light) = (String(repeating: "@", count: 60), String(repeating: " ", count: 60))
        let half = [String](repeating: dark, count: 8) + [String](repeating: light, count: 8)
        let whole = [String](repeating: dark, count: 16)
        let failure = FirstShowVerdict([look(2, dark: 16), look(3, dark: 32)]).failure()
        #expect(
            failure?.hasSuffix(
                "\nthe first wrong one:\n" + half.joined(separator: "\n")
                    + "\nthe last:\n" + whole.joined(separator: "\n")) == true)
    }

    /// The frame, when the film was asked for the window, and when it is looked at.
    @Test(
        "has come to the window once a frame like it is new, or was the last for a second",
        arguments: [
            (nil, false), (look(9, desktop), false), (look(12, desktop), false),
            // Not whole yet, however long no other comes.
            (look(8, empty), false), (look(8, input), false), (look(12, empty), false),
            // The first frame of the window, and more may be on their way.
            (look(9, whole, cameAt: 11.5), false),
            // One of a window that is still says a time that is too early.
            (look(9, whole, cameAt: 11), true), (look(8, whole), true),
            // One of a caret that blinks.
            (look(10.4, whole, cameAt: 11.9), true),
        ] as [(ShowLook?, Bool)])
    func catchesUp(_ last: ShowLook?, _ has: Bool) {
        let settled = Self.look(10, Self.whole)
        #expect(ShowLook.hasCaughtUp(last, with: settled, since: 10, now: 12) == has)
    }

    @Test("says nothing of a film with nothing wrong")
    func saysNothing() {
        #expect(FirstShowVerdict([Self.look(3, Self.whole)]).failure() == nil)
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
            time: time, cameAt: time, place: place, top: true, bottom: true, edges: edges,
            grey: keyboard ? 48 : 43,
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
