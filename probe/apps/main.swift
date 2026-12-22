// A probe, not for merge (DEV-416). One program with several parts to play,
// each started as an app of its own through `open`.
import AppKit

let args = CommandLine.arguments
let logPath = args.count > 1 ? args[1] : "/dev/stdout"
let role = args.count > 2 ? args[2] : ""
let rest = Array(args.dropFirst(3))
let lock = NSLock()
func log(_ s: String) {
  lock.lock(); defer { lock.unlock() }
  let line = String(format: "%.3f %@ %@\n", Date().timeIntervalSince1970, role, s)
  if let h = FileHandle(forWritingAtPath: logPath) { h.seekToEndOfFile(); h.write(line.data(using: .utf8)!); h.closeFile() }
}
func ms(_ from: DispatchTime) -> String { String(format: "%.1f ms", Double(DispatchTime.now().uptimeNanoseconds - from.uptimeNanoseconds) / 1e6) }
func timed<T>(_ f: () -> T) -> (T, String) { let t = DispatchTime.now(); let r = f(); return (r, ms(t)) }
func board(_ name: String) -> NSPasteboard { name == "general" ? .general : NSPasteboard(name: .init(name)) }
let custom = NSPasteboard.PasteboardType("me.koki.hako.probe")
let lazyTypes: [NSPasteboard.PasteboardType] = [.string, .rtf, .html]

final class Provider: NSObject, NSPasteboardItemDataProvider {
  let cost: Double
  init(cost: Double) { self.cost = cost }
  func pasteboard(_ p: NSPasteboard?, item: NSPasteboardItem, provideDataForType type: NSPasteboard.PasteboardType) {
    log("asked for \(type.rawValue), main thread: \(Thread.isMainThread)")
    Thread.sleep(forTimeInterval: cost)
    item.setData("lazy \(type.rawValue)".data(using: .utf8)!, forType: type)
  }
  func pasteboardFinishedWithDataProvider(_ p: NSPasteboard) { log("finished with the provider") }
}
final class Owner: NSObject {
  @objc func pasteboard(_ sender: NSPasteboard, provideDataForType type: NSPasteboard.PasteboardType) {
    log("owner asked for \(type.rawValue)")
    sender.setString("owner \(type.rawValue)", forType: type)
  }
}
var keep: [AnyObject] = []
var last = DispatchTime.now()
func heartbeat() {
  let t = Timer(timeInterval: 0.02, repeats: true) { _ in
    let gap = Double(DispatchTime.now().uptimeNanoseconds - last.uptimeNanoseconds) / 1e6
    if gap > 150 { log(String(format: "MAIN THREAD STOOD STILL %.0f ms", gap)) }
    last = .now()
  }
  RunLoop.main.add(t, forMode: .common)
}
func readAll(_ p: NSPasteboard, _ label: String) {
  let (n, t0) = timed { p.changeCount }
  let (types, t1) = timed { p.pasteboardItems?.map { $0.types.map(\.rawValue) } ?? [] }
  log("\(label): count \(n) (\(t0)), types \(types) (\(t1))")
  for type in lazyTypes {
    let (d, t) = timed { p.pasteboardItems?.first?.data(forType: type) }
    log("\(label): \(type.rawValue) = \(d.map { "\($0.count) bytes" } ?? "nil") in \(t)")
  }
}

func source() {
  // source <board> <how> <seconds>
  let p = board(rest[0]); let how = rest[1]; let s = Double(rest[2])!
  heartbeat()
  DispatchQueue.main.asyncAfter(deadline: .now() + 0.3) {
    last = .now()
    switch how {
    case "eager":
      p.clearContents(); p.setString("eager", forType: .string); p.setData(Data("{\\rtf1 eager}".utf8), forType: .rtf)
    case "lazy":  // each form costs s seconds to make
      let i = NSPasteboardItem(); let pr = Provider(cost: s); keep = [i, pr]
      i.setDataProvider(pr, forTypes: lazyTypes); p.clearContents(); p.writeObjects([i])
    case "stuck":  // promises, then does not answer for s seconds
      let i = NSPasteboardItem(); let pr = Provider(cost: 0); keep = [i, pr]
      i.setDataProvider(pr, forTypes: lazyTypes); p.clearContents(); p.writeObjects([i])
      log("copied"); Thread.sleep(forTimeInterval: s)
    case "owner-slow":  // the old way: says what it has, is busy, then writes it
      let o = Owner(); keep = [o]
      p.declareTypes(lazyTypes, owner: o); log("copied"); Thread.sleep(forTimeInterval: s)
      for type in lazyTypes { let (_, t) = timed { p.setString("late", forType: type) }; log("wrote \(type.rawValue) in \(t)") }
    case "slow":  // clears, is busy, then writes
      let n = p.clearContents(); log("cleared: \(n)"); Thread.sleep(forTimeInterval: s)
      p.setString("slow", forType: .string); log("wrote text: \(p.changeCount)")
      Thread.sleep(forTimeInterval: s)
      p.setData(Data("{\\rtf1 slow}".utf8), forType: .rtf); log("wrote rtf: \(p.changeCount)")
      return
    case "clear": p.clearContents()
    case "utf16": p.clearContents(); p.setData("utf16 だけ".data(using: .utf16LittleEndian)!, forType: .init("public.utf16-plain-text"))
    case "front":  // copies in front, then another app comes to the front at once
      NSApp.setActivationPolicy(.regular); NSApp.activate(ignoringOtherApps: true)
      for k in 0..<3 {
        DispatchQueue.main.asyncAfter(deadline: .now() + 1.5 + Double(k) * 2.37) {
          p.clearContents(); p.setString("front \(k)", forType: .string); log("copied, active: \(NSApp.isActive)")
          let other = NSRunningApplication.runningApplications(withBundleIdentifier: "com.apple.TextEdit").first
          DispatchQueue.main.asyncAfter(deadline: .now() + s) {
            if let other { NSApp.yieldActivation(to: other); log("the other app comes: \(other.activate(from: .current, options: []))") }
          }
          DispatchQueue.main.asyncAfter(deadline: .now() + 1.2) { NSApp.activate(ignoringOtherApps: true) }
        }
      }
      return
    default: break
    }
    log("done")
  }
}

func windows() -> String {
  let l = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
  return l.filter { ($0["kCGWindowLayer"] as? Int ?? 0) >= 0 }.map { "\($0["kCGWindowOwnerName"] ?? "?")@\($0["kCGWindowLayer"] ?? "?")" }.joined(separator: ", ")
}
func behaviour() -> String { ["default", "ask", "alwaysAllow", "alwaysDeny"][NSPasteboard.general.accessBehavior.rawValue] }

func reader() {
  let p = board(rest[0])
  switch rest[1] {
  case "once":  // reads on a thread, like a thread of Hako's own
    heartbeat()
    Thread.detachNewThread {
      autoreleasepool { log("behaviour \(behaviour()), front \(NSWorkspace.shared.frontmostApplication?.bundleIdentifier ?? "-")"); readAll(p, "thread"); log("behaviour \(behaviour())") }
      log("END"); exit(0)
    }
  case "main":
    heartbeat()
    DispatchQueue.main.asyncAfter(deadline: .now() + 0.2) {
      last = .now(); readAll(p, "main")
      DispatchQueue.main.asyncAfter(deadline: .now() + 0.2) { log("END"); exit(0) }
    }
  case "child":  // the same program again, as a process of its own
    let c = Process(); c.executableURL = Bundle.main.executableURL
    c.arguments = [logPath, "child", rest[0]]
    try! c.run(); log("child \(c.processIdentifier) started")
    let limit = Double(rest[2])!
    DispatchQueue.main.asyncAfter(deadline: .now() + limit) {
      if c.isRunning { log("child still reading after \(limit) s, windows: \(windows()); killing it"); c.terminate() }
      c.waitUntilExit(); log("child ended \(c.terminationStatus)"); log("END"); exit(0)
    }
  case "watch":  // what a watcher that looks every 100 ms sees
    Thread.detachNewThread {
      var seen = p.changeCount; let end = Date().addingTimeInterval(Double(rest[2])!)
      var types: [String] = []
      while Date() < end {
        autoreleasepool {
          let n = p.changeCount; let now = (p.pasteboardItems ?? []).flatMap { $0.types.map(\.rawValue) }
          if n != seen || now != types { log("count \(n), types \(now), front \(NSWorkspace.shared.frontmostApplication?.bundleIdentifier ?? "-")"); seen = n; types = now }
        }
        Thread.sleep(forTimeInterval: 0.1)
      }
      log("END"); exit(0)
    }
  default: break
  }
}

// The reader of the plan: waits until what was copied is all there, reads the
// forms it wants one by one, and hands each over as soon as it has it.
func settle() {
  let p = NSPasteboard.general; let first = Int(rest[0])!
  let wanted = ["public.utf8-plain-text", "public.rtf", "public.html"]
  func say(_ s: String) { FileHandle.standardOutput.write((s + "\n").data(using: .utf8)!) }
  var before: [[String]] = []; var got: Set<String> = []; var looks = 0
  while p.changeCount == first {
    looks += 1
    let types = autoreleasepool { (p.pasteboardItems ?? []).map { $0.types.map(\.rawValue) } }
    if types.isEmpty || types != before { before = types; Thread.sleep(forTimeInterval: 0.1); continue }
    var missing = false
    for (k, item) in (p.pasteboardItems ?? []).enumerated() { for t in wanted where types[k].contains(t) && !got.contains("\(k) \(t)") {
      if let d = item.data(forType: .init(t)) { got.insert("\(k) \(t)"); say("\(t)=\(d.count)") } else { missing = true } } }
    if missing { say("nil"); Thread.sleep(forTimeInterval: 0.1); continue }
    say("whole after \(looks) looks"); exit(0)
  }
  say("replaced"); exit(3)
}

// The watcher of the plan: looks at the count every 0.5 s on the main thread,
// and whenever another app comes to the front; a process of its own reads.
var seen = NSPasteboard.general.changeCount
var front = NSWorkspace.shared.frontmostApplication?.bundleIdentifier ?? "-"
var reading: Process?
func look(_ why: String) {
  let n = NSPasteboard.general.changeCount
  guard n != seen else { return }
  seen = n
  let now = NSWorkspace.shared.frontmostApplication?.bundleIdentifier ?? "-"
  log("count \(n) seen by \(why); in front by the notices: \(front), at this moment: \(now)")
  if let r = reading, r.isRunning { r.terminate(); log("stopped the one before") }
  let c = Process(); let out = Pipe(); reading = c
  c.executableURL = Bundle.main.executableURL; c.arguments = [logPath, "settle", String(n)]; c.standardOutput = out
  let t = DispatchTime.now(); try! c.run()
  DispatchQueue.main.asyncAfter(deadline: .now() + 5) { if c.isRunning { c.terminate(); log("\(n): stopped after 5 s") } }
  Thread.detachNewThread {
    let d = out.fileHandleForReading.readDataToEndOfFile(); c.waitUntilExit()
    log("\(n): [\(String(decoding: d, as: UTF8.self).split(separator: "\n").joined(separator: ", "))] in \(ms(t)), status \(c.terminationStatus)")
  }
}
func watcher() {
  heartbeat()
  let t = Timer(timeInterval: 0.5, repeats: true) { _ in look("the timer") }; t.tolerance = 0.05; RunLoop.main.add(t, forMode: .common)
  let o = NSWorkspace.shared.notificationCenter.addObserver(forName: NSWorkspace.didActivateApplicationNotification, object: nil, queue: .main) { n in
    look("an app coming to the front")
    front = (n.userInfo?[NSWorkspace.applicationUserInfoKey] as? NSRunningApplication)?.bundleIdentifier ?? "-"
  }
  keep.append(o as AnyObject)
}

func counts() {
  let p = NSPasteboard.withUniqueName()
  func at(_ w: String) { log("\(w): \(p.changeCount)") }
  at("new"); p.clearContents(); at("clearContents"); p.setString("a", forType: .string); at("setString")
  p.setData(Data([1]), forType: custom); at("setData of another type"); p.setString("b", forType: .string); at("setString over it")
  p.addTypes([.html], owner: nil); at("addTypes"); p.declareTypes([.string], owner: nil); at("declareTypes")
  p.clearContents(); at("clearContents"); let i = NSPasteboardItem(); i.setString("c", forType: .string); p.writeObjects([i]); at("writeObjects")
  let j = NSPasteboardItem(); j.setString("d", forType: .string); p.writeObjects([j]); at("writeObjects again")
  let g = NSPasteboard.general
  log("the general one is the same object each time: \(g === NSPasteboard.general), by its name: \(g === NSPasteboard(name: .general))")
  let (_, t) = timed { for _ in 0..<10000 { _ = g.changeCount } }; log("10000 times changeCount: \(t)")
  let (_, u) = timed { for _ in 0..<1000 { _ = NSWorkspace.shared.frontmostApplication?.bundleIdentifier } }; log("1000 times frontmostApplication: \(u)")
  log("END"); exit(0)
}

// What an app put there: every item, every form and its size. Lengths only.
func dump() {
  let p = NSPasteboard.general
  log("pasteboard types: \(p.types?.map(\.rawValue) ?? [])")
  for (k, i) in (p.pasteboardItems ?? []).enumerated() { for t in i.types {
    let (d, m) = timed { i.data(forType: t) }; log("item \(k) \(t.rawValue): \(d?.count ?? -1) bytes in \(m)") } }
  log("END"); exit(0)
}

switch role {
case "child":
  autoreleasepool { log("bundle \(Bundle.main.bundleIdentifier ?? "-"), behaviour \(behaviour())"); readAll(board(rest[0]), "child") }
  exit(0)
case "settle": settle()
case "started": print(Date().timeIntervalSince1970); exit(0)
case "windows": print(windows()); exit(0)
default:
  let app = NSApplication.shared; app.setActivationPolicy(.accessory)
  DispatchQueue.main.async {
    switch role {
    case "source": source()
    case "reader": reader()
    case "watcher": watcher()
    case "counts": counts()
    case "dump": dump()
    default: exit(2)
    }
  }
  app.run()
}
