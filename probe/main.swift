// A probe, not for merge (DEV-454): what an app may move to the Trash with each
// permission, and what quitting another app takes.
import AppKit
import Security

let args = Array(CommandLine.arguments.dropFirst())
setvbuf(stdout, nil, _IOLBF, 0)

func since(_ start: DispatchTime) -> String {
  String(format: "%.0f ms", Double(DispatchTime.now().uptimeNanoseconds - start.uptimeNanoseconds) / 1e6)
}
func short(_ error: Error?) -> String {
  guard let error = error as NSError? else { return "ok" }
  let under = (error.userInfo[NSUnderlyingErrorKey] as? NSError).map { " <- \($0.domain) \($0.code)" } ?? ""
  return "FAILED \(error.domain) \(error.code)\(under): \(error.localizedDescription)"
}
/// Runs the main loop until `done` says so.
func spin(_ seconds: Double, until done: () -> Bool) {
  let end = Date().addingTimeInterval(seconds)
  while !done() && Date() < end { RunLoop.main.run(until: Date().addingTimeInterval(0.02)) }
}
func size(_ path: String) -> String {
  var bytes = 0, files = 0, errors = 0
  let keys: Set<URLResourceKey> = [.totalFileAllocatedSizeKey]
  let all = FileManager.default.enumerator(
    at: URL(filePath: path), includingPropertiesForKeys: Array(keys), options: [],
    errorHandler: { _, _ in errors += 1; return true })
  while let url = all?.nextObject() as? URL {
    files += 1
    bytes += (try? url.resourceValues(forKeys: keys).totalFileAllocatedSize) ?? 0
  }
  return "\(files) files, \(bytes / 1000) KB, \(errors) not read"
}

let start = DispatchTime.now()
switch args.first {
case "trash":  // trash <item|recycle|finder|rename> <path>
  let path = args[2]
  let url = URL(filePath: path)
  var result = "no answer"
  switch args[1] {
  case "item":
    do {
      var to: NSURL?
      try FileManager.default.trashItem(at: url, resultingItemURL: &to)
      result = "ok \(to?.lastPathComponent ?? "?")"
    } catch { result = short(error) }
  case "recycle":
    var answered = false
    NSWorkspace.shared.recycle([url]) { new, error in
      result = "\(short(error)) \(new.values.map(\.lastPathComponent))"
      answered = true
    }
    spin(10) { answered }
  case "finder":
    var error: NSDictionary?
    let script = "tell application \"Finder\" to delete (POSIX file \"\(path)\" as alias)"
    _ = NSAppleScript(source: script)!.executeAndReturnError(&error)
    result = error.map { "FAILED \($0[NSAppleScript.errorNumber] ?? 0): \($0[NSAppleScript.errorMessage] ?? "")" } ?? "ok"
  default:
    let to = NSHomeDirectory() + "/.Trash/" + url.lastPathComponent
    result = rename(path, to) == 0 ? "ok" : "FAILED \(String(cString: strerror(errno)))"
  }
  print("\(result) (\(since(start)))")
case "read":
  for path in args.dropFirst() {
    let name = path.replacingOccurrences(of: NSHomeDirectory(), with: "~")
    do {
      let found = try FileManager.default.contentsOfDirectory(atPath: path)
      print("  \(name): \(found.count) in it; \(size(path))")
    } catch { print("  \(name): \(short(error))") }
  }
case "quit":  // quit <identifier> <terminate|force>
  for app in NSRunningApplication.runningApplications(withBundleIdentifier: args[1]) {
    let asked = args[2] == "force" ? app.forceTerminate() : app.terminate()
    spin(4) { app.isTerminated }
    print("  \(args[1]) \(args[2]): asked \(asked), ended \(app.isTerminated) (\(since(start)))")
  }
case "groups":  // what the signatures of all the apps say of their groups and teams
  let apps = (try? FileManager.default.contentsOfDirectory(atPath: "/Applications")) ?? []
  for name in apps where name.hasSuffix(".app") {
    var code: SecStaticCode?
    var info: CFDictionary?
    SecStaticCodeCreateWithPath(URL(filePath: "/Applications/\(name)") as CFURL, [], &code)
    guard let code else { continue }
    SecCodeCopySigningInformation(code, SecCSFlags(rawValue: kSecCSSigningInformation), &info)
    let signing = info as? [String: Any]
    let entitlements = signing?[kSecCodeInfoEntitlementsDict as String] as? [String: Any]
    let groups = entitlements?["com.apple.security.application-groups"] ?? "none"
    print("  \(name): team \(signing?[kSecCodeInfoTeamIdentifier as String] ?? "none"), groups \(groups)")
  }
  print("  all in \(since(start))")
case "victim":  // makes its containers and ends
  try? "x".write(toFile: NSHomeDirectory() + "/Documents/note.txt", atomically: true, encoding: .utf8)
  UserDefaults.standard.set(1, forKey: "used")
  let group = FileManager.default.containerURL(
    forSecurityApplicationGroupIdentifier: "group.com.example.victim")
  if let group { try? "x".write(to: group.appending(path: "shared.txt"), atomically: true, encoding: .utf8) }
  print("  home \(NSHomeDirectory()), group \(group?.path ?? "none")")
default:
  fatalError("no such case")
}
