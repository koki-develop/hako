import CoreGraphics
import HakoDriver

/// Checks that a right click there opens no menu, and that a ctrl+click, which
/// macOS takes for one, does not press what is there either.
func checkRightClicks(
    on name: String, at point: CGPoint, _ hako: Hako, _ unchanged: () throws -> Bool
) async throws {
    func nothing(_ click: String) async throws {
        try await holds("\(click) on \(name) does nothing", in: hako, for: .seconds(2)) {
            try !Menu.isOpen(in: hako) && unchanged()
        }
    }
    try await Pointer.rightClick(at: point)
    try await nothing("a right click")
    try await Pointer.click(at: point, .maskControl)
    try await nothing("a ctrl+click")
}
