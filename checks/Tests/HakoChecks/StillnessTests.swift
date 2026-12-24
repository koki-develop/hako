import HakoDriver
import Testing

/// How far a part of the screen went from how it was, on frames written here. It
/// asks nothing of the screen, so it runs anywhere.
@Suite struct StillnessTests {
    /// Frames of two pixels, the second of them at these brightnesses, 0.05
    /// seconds from one to the next.
    static func of(_ brightnesses: [Int]) -> Stillness {
        Stillness(
            brightnesses.enumerated().map { at, brightness in
                (time: 100 + Double(at) * 0.05, pixels: [30_000, brightness * 1000])
            })
    }

    @Test("says which frame changed when the last one is as the first")
    func changedForAWhile() {
        let stillness = Self.of([20, 20, 200, 60, 20])
        #expect(stillness.farthest == 180)
        #expect(stillness.description == "180 in frame 3 of 5, 0.10 s in, and 0 in the last")
    }

    @Test("says that the last frame is still changed")
    func stayedChanged() {
        #expect(
            Self.of([20, 200, 120]).description
                == "180 in frame 2 of 3, 0.05 s in, and 100 in the last")
    }

    @Test("says how many frames it saw when none changed")
    func unchanged() {
        let stillness = Self.of([20, 20, 20])
        #expect(stillness.farthest == 0)
        #expect(stillness.description == "0 in each of 3 frames")
    }
}
