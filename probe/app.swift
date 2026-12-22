// A probe, not for merge (DEV-406): an app that registers itself as macOS
// asks apps to (SMAppService.mainApp), and says what macOS says of it.
import AppKit
import ServiceManagement

func name(_ status: SMAppService.Status) -> String {
  switch status {
  case .notRegistered: "notRegistered"
  case .enabled: "enabled"
  case .requiresApproval: "requiresApproval"
  case .notFound: "notFound"
  @unknown default: "unknown \(status.rawValue)"
  }
}
func attempt(_ what: String, _ body: () throws -> Void) {
  do {
    try body()
    print("\(what): ok, then \(name(SMAppService.mainApp.status))")
  } catch {
    let e = error as NSError
    print(
      "\(what): \(e.domain) \(e.code) \(e.localizedDescription), then \(name(SMAppService.mainApp.status))"
    )
  }
}
let arguments = CommandLine.arguments
switch arguments.dropFirst().first {
case "status": print("mainApp: \(name(SMAppService.mainApp.status))")
case "register": attempt("register") { try SMAppService.mainApp.register() }
case "unregister": attempt("unregister") { try SMAppService.mainApp.unregister() }
case "legacy":
  let file = URL(filePath: arguments[2])
  print(
    "legacy plist: \(name(SMAppService.statusForLegacyPlist(at: file)))"
      + ", the file is there: \(FileManager.default.fileExists(atPath: file.path))")
case "settings": SMAppService.openSystemSettingsLoginItems()
case "open-as-login":
  // Opens another app with the event macOS sends at login.
  let configuration = NSWorkspace.OpenConfiguration()
  configuration.activates = false
  configuration.createsNewApplicationInstance = true
  let event = NSAppleEventDescriptor(
    eventClass: AEEventClass(kCoreEventClass), eventID: AEEventID(kAEOpenApplication),
    targetDescriptor: nil, returnID: AEReturnID(kAutoGenerateReturnID),
    transactionID: AETransactionID(kAnyTransactionID))
  event.setParam(
    NSAppleEventDescriptor(enumCode: OSType(keyAELaunchedAsLogInItem)),
    forKeyword: AEKeyword(keyAEPropData))
  configuration.appleEvent = event
  let done = DispatchSemaphore(value: 0)
  NSWorkspace.shared.openApplication(at: URL(filePath: arguments[2]), configuration: configuration)
  {
    app, error in
    print("opened as at login: \(app?.processIdentifier ?? 0) \(error.map { "\($0)" } ?? "")")
    done.signal()
  }
  done.wait()
default:
  final class Delegate: NSObject, NSApplicationDelegate {
    func applicationDidFinishLaunching(_: Notification) {
      let event = NSAppleEventManager.shared().currentAppleEvent
      let data = event?.paramDescriptor(forKeyword: AEKeyword(keyAEPropData))
      let atLogin =
        event?.eventID == AEEventID(kAEOpenApplication)
        && data?.enumCodeValue == OSType(keyAELaunchedAsLogInItem)
      let line =
        "started: event \(event.map { "\($0)" } ?? "none"), at login: \(atLogin)"
        + ", arguments \(CommandLine.arguments.dropFirst())\n"
      let file = "/tmp/probe-started.txt"
      let before = (try? String(contentsOfFile: file, encoding: .utf8)) ?? ""
      try? (before + line).write(toFile: file, atomically: true, encoding: .utf8)
      DispatchQueue.main.asyncAfter(deadline: .now() + 2) { NSApp.terminate(nil) }
    }
  }
  let delegate = Delegate()
  NSApplication.shared.delegate = delegate
  NSApplication.shared.setActivationPolicy(.accessory)
  NSApplication.shared.run()
}
