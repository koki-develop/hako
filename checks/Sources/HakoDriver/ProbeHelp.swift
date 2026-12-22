import AppKit

public enum ProbeHelp {
    @MainActor public static func cursor() -> String {
        func text(_ cursor: NSCursor?) -> String {
            guard let cursor else { return "nil" }
            let bytes = cursor.image.tiffRepresentation?.hashValue ?? 0
            return "\(cursor.image.size) \(cursor.hotSpot) \(bytes)"
        }
        return
            "now \(text(NSCursor.currentSystemCursor)) iBeam \(text(.iBeam)) arrow \(text(.arrow))"
    }

    public static func picture(around point: CGPoint) -> String {
        let file = "/tmp/cursor-\(UUID().uuidString).png"
        _ = try? run(
            "/usr/sbin/screencapture",
            ["-x", "-C", "-R", "\(Int(point.x) - 60),\(Int(point.y) - 30),120,60", file])
        return (try? Data(contentsOf: URL(fileURLWithPath: file)))?.base64EncodedString() ?? "none"
    }
}
