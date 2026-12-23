// A probe, not for merge (DEV-415): the windows of the security agent, or with
// `exclude <folder>`, leaves that folder out of the backups.
import CoreGraphics
import Foundation

if CommandLine.arguments.count == 3 {
  var url = URL(fileURLWithPath: CommandLine.arguments[2], isDirectory: true)
  var values = URLResourceValues()
  values.isExcludedFromBackup = true
  try url.setResourceValues(values)
  exit(0)
}

let windows = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
let owners = windows.compactMap { $0[kCGWindowOwnerName as String] as? String }
print(owners.contains("SecurityAgent") ? "SecurityAgent has a window" : "no window of SecurityAgent (\(Set(owners).sorted().joined(separator: ", ")))")
