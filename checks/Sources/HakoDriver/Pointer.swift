import CoreGraphics
import Foundation

/// Moves the pointer, clicks and turns the wheel, through the events macOS gets
/// from a mouse. Every event says which modifier keys are held, none unless
/// given: an event made without a source takes the keys macOS last saw held, and
/// macOS takes a ctrl+click for a right click.
public enum Pointer {
    /// Moves the pointer to the bottom left corner of the main display, away from
    /// the launcher, so that it is over nothing the checks look at.
    public static func park() async throws {
        let display = CGDisplayBounds(CGMainDisplayID())
        try await move(to: CGPoint(x: display.minX + 2, y: display.maxY - 2))
    }

    /// Clicks, and returns when it let go of the button, in the seconds frames
    /// are timed by: what letting go does, such as choosing in a menu, comes after
    /// that.
    @discardableResult
    public static func click(at point: CGPoint, _ flags: CGEventFlags = []) async throws
        -> Double
    {
        try await move(to: point)
        try await post(mouse(.leftMouseDown, point), flags)
        let released = ScreenStream.now()
        try await post(mouse(.leftMouseUp, point), flags)
        return released
    }

    /// Holds the button down at the point while the body runs, without the pointer
    /// moving there first, which takes time. Returns when the button went down, in the
    /// seconds frames are timed by.
    @discardableResult
    public static func hold(
        at point: CGPoint, _ flags: CGEventFlags = [], while body: () async throws -> Void
    ) async throws -> Double {
        let pressed = ScreenStream.now()
        let result: Result<Void, any Error>
        do {
            try await post(mouse(.leftMouseDown, point), flags)
            result = .success(try await body())
        } catch {
            result = .failure(error)
        }
        try await post(mouse(.leftMouseUp, point), flags)
        try result.get()
        return pressed
    }

    /// Presses at one point and lets go at the other, as to select what is between.
    public static func drag(from: CGPoint, to: CGPoint) async throws {
        try await move(to: from)
        try await post(mouse(.leftMouseDown, from))
        for part in [0.25, 0.5, 0.75, 1] {
            let point = CGPoint(
                x: from.x + (to.x - from.x) * part, y: from.y + (to.y - from.y) * part)
            try await post(mouse(.leftMouseDragged, point))
        }
        try await post(mouse(.leftMouseUp, to))
    }

    /// Clicks twice, and says of the second click that it is one, as macOS does
    /// for a mouse.
    public static func doubleClick(at point: CGPoint) async throws {
        try await move(to: point)
        for click in 1...2 {
            for type in [CGEventType.leftMouseDown, .leftMouseUp] {
                let event = mouse(type, point)
                event?.setIntegerValueField(.mouseEventClickState, value: Int64(click))
                try await post(event)
            }
        }
    }

    public static func rightClick(at point: CGPoint) async throws {
        try await move(to: point)
        try await post(mouse(.rightMouseDown, point, .right))
        try await post(mouse(.rightMouseUp, point, .right))
    }

    /// Turns the wheel by as many pixels at the point.
    public static func wheel(at point: CGPoint, pixels: Int32) async throws {
        try await move(to: point)
        try await post(
            CGEvent(
                scrollWheelEvent2Source: nil, units: .pixel, wheelCount: 1, wheel1: pixels,
                wheel2: 0, wheel3: 0))
    }

    /// Moves the pointer to the point, as over a row of the list. The move says
    /// how far the pointer went, as a mouse's does: the page lights the row under
    /// the pointer only on a move that went somewhere.
    ///
    /// The pointer arrives in two moves, the first a point short. While Hako is
    /// not the app in front, WebKit says of the first move over the page that it
    /// went nowhere, however far it came, and a mouse never crosses the screen in
    /// one move.
    public static func move(to point: CGPoint) async throws {
        try await step(to: CGPoint(x: point.x - 1, y: point.y))
        try await step(to: point)
    }

    private static func step(to point: CGPoint) async throws {
        let event = mouse(.mouseMoved, point)
        if let event, let from = CGEvent(source: nil)?.location {
            event.setIntegerValueField(
                .mouseEventDeltaX, value: Int64((point.x - from.x).rounded()))
            event.setIntegerValueField(
                .mouseEventDeltaY, value: Int64((point.y - from.y).rounded()))
        }
        try await post(event)
    }

    private static func mouse(
        _ type: CGEventType, _ point: CGPoint, _ button: CGMouseButton = .left
    ) -> CGEvent? {
        CGEvent(
            mouseEventSource: nil, mouseType: type, mouseCursorPosition: point, mouseButton: button)
    }

    private static func post(_ event: CGEvent?, _ flags: CGEventFlags = []) async throws {
        event?.flags = flags
        event?.post(tap: .cghidEventTap)
        try await pause(.milliseconds(150))
    }
}
