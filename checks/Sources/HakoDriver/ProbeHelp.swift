import AppKit
import ApplicationServices

public enum ProbeHelp {
    public static func input(_ hako: Hako) -> String {
        let app = AXUIElementCreateApplication(hako.pid)
        for role in ["AXComboBox", "AXTextField", "AXTextArea"] {
            if let found = Accessibility.find(role, in: app) {
                return "\(role) \(Accessibility.attribute(found, "AXValue") as? String ?? "nil")"
            }
        }
        return "none"
    }

    public static func front() -> String {
        let asn = (try? run("/usr/bin/lsappinfo", ["front"])) ?? "?"
        let info = (try? run("/usr/bin/lsappinfo", ["info", "-only", "pid,name", asn])) ?? "?"
        let workspace =
            (try? run(
                "/usr/bin/osascript",
                [
                    "-l", "JavaScript", "-e",
                    "ObjC.import('AppKit'); const a=$.NSWorkspace.sharedWorkspace.frontmostApplication; a.localizedName.js+' '+a.processIdentifier",
                ])) ?? "?"
        return
            "lsappinfo [\(asn) \(info.replacingOccurrences(of: "\n", with: " "))] NSWorkspace [\(workspace)]"
    }
}
