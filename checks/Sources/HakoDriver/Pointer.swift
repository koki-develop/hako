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

    /// Moves the pointer to the point, as over a row of the list.
    public static func move(to point: CGPoint) async throws {
        try await post(mouse(.mouseMoved, point))
    }

    private static func mouse(_ type: CGEventType, _ point: CGPoint) -> CGEvent? {
        CGEvent(
            mouseEventSource: nil, mouseType: type, mouseCursorPosition: point, mouseButton: .left)
    }

    private static func post(_ event: CGEvent?) async throws {
        event?.flags = []
        event?.post(tap: .cghidEventTap)
        try await pause(.milliseconds(150))
    }
}
