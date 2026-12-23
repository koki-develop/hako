// A probe, not for merge: what AppKit says of the apps that run.
import AppKit

let args = Array(CommandLine.arguments.dropFirst())
setvbuf(stdout, nil, _IOLBF, 0)

func parent(_ pid: pid_t) -> pid_t {
  var info = kinfo_proc()
  var size = MemoryLayout<kinfo_proc>.stride
  var mib: [Int32] = [CTL_KERN, KERN_PROC, KERN_PROC_PID, pid]
  sysctl(&mib, 4, &info, &size, nil, 0)
  return info.kp_eproc.e_ppid
}

/// Those whose identifier or place has the word.
func matching(_ word: String) -> [NSRunningApplication] {
  NSWorkspace.shared.runningApplications.filter { app in
    let text = "\(app.bundleIdentifier ?? "") \(app.bundleURL?.path ?? "") \(app.localizedName ?? "")"
    return text.lowercased().contains(word.lowercased())
  }
}

func show(_ word: String) -> [String] {
  matching(word).map { app in
    "pid \(app.processIdentifier) ppid \(parent(app.processIdentifier)) id \(app.bundleIdentifier ?? "-") policy \(app.activationPolicy.rawValue) launched \(app.isFinishedLaunching) at \(app.bundleURL?.path ?? "-") runs \(app.executableURL?.path ?? "-")"
  }
}

switch args.first {
case "running":
  let lines = show(args[1])
  print(lines.isEmpty ? "  none" : lines.map { "  " + $0 }.joined(separator: "\n"))
case "watch":
  // Prints the apps with the word each time they change, for so many seconds.
  let end = Date().addingTimeInterval(Double(args[2])!)
  let start = Date()
  var last: [String]? = nil
  while Date() < end {
    RunLoop.main.run(until: Date().addingTimeInterval(0.25))
    let now = show(args[1])
    if now != last {
      print("  +\(String(format: "%.1f", Date().timeIntervalSince(start)))s")
      print(now.isEmpty ? "    none" : now.map { "    " + $0 }.joined(separator: "\n"))
      last = now
    }
  }
case "places":
  let urls = NSWorkspace.shared.urlsForApplications(withBundleIdentifier: args[1])
  print("  places of \(args[1]): \(urls.count)")
  urls.forEach { print("    \($0.path)") }
case "quit", "force":
  let end = Date().addingTimeInterval(20)
  let apps = NSRunningApplication.runningApplications(withBundleIdentifier: args[1])
  for app in apps {
    let took = args[0] == "quit" ? app.terminate() : app.forceTerminate()
    print("  \(args[0]) \(app.processIdentifier) \(app.bundleURL?.path ?? "-"): taken \(took)")
  }
  let start = Date()
  while Date() < end, apps.contains(where: { kill($0.processIdentifier, 0) == 0 }) {
    RunLoop.main.run(until: Date().addingTimeInterval(0.1))
  }
  let left = apps.filter { kill($0.processIdentifier, 0) == 0 }.map(\.processIdentifier)
  print("  left after \(String(format: "%.1f", Date().timeIntervalSince(start)))s: \(left)")
case "stay":
  // The app of the test: it runs until it is stopped.
  let app = NSApplication.shared
  app.setActivationPolicy(.regular)
  app.run()
default:
  // Opened as an app, without arguments.
  let app = NSApplication.shared
  app.setActivationPolicy(.regular)
  app.run()
}
