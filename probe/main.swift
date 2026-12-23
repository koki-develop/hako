// A probe, not for merge (DEV-454): asks the Finder to throw away several files
// with one event, and says what it answers.
import AppKit

let paths = Array(CommandLine.arguments.dropFirst())
if paths.first == "ask" {  // whether it may, without asking the user
  let finder = NSAppleEventDescriptor(bundleIdentifier: "com.apple.finder")
  let start = Date()
  let status = AEDeterminePermissionToAutomateTarget(finder.aeDesc, typeWildCard, typeWildCard, false)
  print("  permission \(status) in \(Int(Date().timeIntervalSince(start) * 1000)) ms")
  exit(0)
}
let list = NSAppleEventDescriptor.list()
for path in paths { list.insert(NSAppleEventDescriptor(fileURL: URL(filePath: path)), at: 0) }
let event = NSAppleEventDescriptor(
  eventClass: AEEventClass(kAECoreSuite), eventID: AEEventID(kAEDelete),
  targetDescriptor: NSAppleEventDescriptor(bundleIdentifier: "com.apple.finder"),
  returnID: AEReturnID(kAutoGenerateReturnID), transactionID: AETransactionID(kAnyTransactionID))
event.setParam(list, forKeyword: AEKeyword(keyDirectObject))
let start = Date()
do {
  let reply = try event.sendEvent(options: [.waitForReply], timeout: 15)
  print("  answered in \(Int(Date().timeIntervalSince(start) * 1000)) ms: \(String("\(reply)".prefix(600)))")
} catch { print("  FAILED in \(Int(Date().timeIntervalSince(start) * 1000)) ms: \(error)") }
