import Foundation

/// A film of the main display: what a check keeps of each frame that changed.
/// What is kept, and how it is measured, is with the types it is made of:
/// `Frame`, `ShowLook` and `IconLook`.
public final class Film<Shot: Sendable>: @unchecked Sendable {
    private let lock = NSLock()
    private var taken: [Shot] = []
    private var ended = false

    private init() {}

    /// What was kept of each frame so far.
    public var shots: [Shot] { lock.withLock { taken } }

    /// Keeps none of the frames that come from now on, for a `body` that goes on
    /// to change what was filmed. Their times do not tell them apart: after some
    /// seconds without a change, macOS may say of the next frame that the screen
    /// showed it seconds before it did.
    public func end() {
        lock.withLock { ended = true }
    }

    /// Films while `body` runs, with a pixel to `scale` points of the display
    /// each way, and keeps what `keep` makes of each frame. It stops when `body`
    /// fails too: left running, it would measure every frame for the checks
    /// after this one.
    static func take<Outcome>(
        _ name: String, scale: Int, keep: @escaping @Sendable (ScreenFrame) -> Shot,
        while body: (Film) async throws -> Outcome
    ) async throws -> (shots: [Shot], outcome: Outcome) {
        let film = Film()
        let stream = try await ScreenStream.start(name, scale: scale) { frame in
            let shot = keep(frame)
            film.lock.withLock {
                if !film.ended { film.taken.append(shot) }
            }
        }
        let outcome: Outcome
        do {
            outcome = try await body(film)
        } catch {
            try? await stream.stop()
            throw error
        }
        try await stream.stop()
        return (film.shots, outcome)
    }
}
