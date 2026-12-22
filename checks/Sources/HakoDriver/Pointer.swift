import CoreGraphics
import Foundation

/// Moves the pointer, clicks and turns the wheel, through the events macOS gets
/// from a mouse. Every event says that no modifier key is held: an event made
/// without a source takes the keys macOS last saw held, and ctrl+click opens the
/// page's menu.
public enum Pointer {
    /// Moves the pointer to the bottom left corner of the main display, away from
    /// the launcher, so that it is over nothing the checks look at.
    public static func park() async throws {
        let display = CGDisplayBounds(CGMainDisplayID())
        try await move(to: CGPoint(x: display.minX + 2, y: display.maxY - 2))
    }

    public static func click(at point: CGPoint) async throws {
        try await move(to: point)
        try await post(mouse(.leftMouseDown, point))
        try await post(mouse(.leftMouseUp, point))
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
    public static func move(to point: CGPoint) async throws {
        if ProcessInfo.processInfo.environment["PROBE_STEPS"] != nil,
            let from = CGEvent(source: nil)?.location
        {
            for step in 1..<8 {
                let part = CGFloat(step) / 8
                try await step1(
                    to: CGPoint(
                        x: from.x + (point.x - from.x) * part, y: from.y + (point.y - from.y) * part
                    ))
            }
        }
        try await step1(to: point)
    }

    private static func step1(to point: CGPoint) async throws {
        let event = mouse(.mouseMoved, point)
        if let event, let from = CGEvent(source: nil)?.location {
            event.setIntegerValueField(
                .mouseEventDeltaX, value: Int64((point.x - from.x).rounded()))
            event.setIntegerValueField(
                .mouseEventDeltaY, value: Int64((point.y - from.y).rounded()))
        }
        try await post(event)
    }

    private static func mouse(_ type: CGEventType, _ point: CGPoint) -> CGEvent? {
        CGEvent(
            mouseEventSource: nil, mouseType: type, mouseCursorPosition: point, mouseButton: .left)
    }

    private static func post(_ event: CGEvent?) async throws {
        event?.flags = []
        event?.post(tap: .cghidEventTap)
        try await pause(.milliseconds(40))
    }
}
