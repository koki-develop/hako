// A probe, not for merge (DEV-419). One program with several parts to play,
// each started as an app of its own through `open`.
import AppKit

let args = CommandLine.arguments
let logPath = args[1], role = args[2], rest = Array(args.dropFirst(3))
let lock = NSLock()
func log(_ s: String) {
  lock.lock(); defer { lock.unlock() }
  let line = "\(role): \(s)\n"
  if let h = FileHandle(forWritingAtPath: logPath) { h.seekToEndOfFile(); h.write(line.data(using: .utf8)!); h.closeFile() } else { print(line) }
}
func timed<T>(_ f: () -> T) -> (T, String) {
  let t = DispatchTime.now(); let r = f()
  return (r, String(format: "%.1f ms", Double(DispatchTime.now().uptimeNanoseconds - t.uptimeNanoseconds) / 1e6))
}
func finish() -> Never { log("END"); exit(0) }

// What an app put there. Files and their names only; the rest as sizes.
func dump() {
  let p = NSPasteboard.general
  log("types of the board: \(p.types?.map(\.rawValue) ?? [])")
  for (k, i) in (p.pasteboardItems ?? []).enumerated() {
    log("item \(k): \(i.types.map { "\($0.rawValue)=\(i.data(forType: $0)?.count ?? -1)" })")
    if let s = i.string(forType: .fileURL) {
      let u = NSURL(string: s)
      let (path, t) = timed { u?.filePathURL?.absoluteString }
      log("item \(k) raw \(s) -> \(path ?? "nil") in \(t), is a reference: \(u?.isFileReferenceURL() ?? false)")
    }
    if let s = i.string(forType: .string) { log("item \(k) text \(s.debugDescription)") }
  }
  let urls = p.readObjects(forClasses: [NSURL.self], options: [.urlReadingFileURLsOnly: true]) as? [NSURL] ?? []
  log("as NSURL: \(urls.map { "\($0.absoluteString ?? "-") ref=\($0.isFileReferenceURL())" })")
  finish()
}

// One way of touching a file, over each path. A question of macOS holds the
// call up, so the script sees "start" without "done".
func touch() {
  let how = rest[0]
  for path in rest.dropFirst() {
    let url = URL(fileURLWithPath: path)
    log("start \(how) \(path)")
    let (r, t): (String, String) = timed {
      switch how {
      case "stat":
        var s = Darwin.stat(); let n = lstat(path, &s); let e = errno
        return "lstat \(n == 0 ? "ok" : "errno \(e)"), exists \(FileManager.default.fileExists(atPath: path))"
      case "values":
        do {
          let v = try url.resourceValues(forKeys: [.localizedNameKey, .isDirectoryKey, .contentTypeKey, .fileSizeKey, .isPackageKey])
          return "name \(v.localizedName ?? "-"), folder \(v.isDirectory ?? false), type \(v.contentType?.identifier ?? "-"), size \(v.fileSize ?? -1)"
        } catch { return "failed: \(error)" }
      case "reference":
        let ref = (url as NSURL).fileReferenceURL() as NSURL?
        return "\(ref?.absoluteString ?? "nil") -> \(ref?.filePathURL?.path ?? "nil")"
      case "bookmark":
        do {
          let d = try url.bookmarkData(); var stale = false
          let back = try URL(resolvingBookmarkData: d, options: [.withoutUI, .withoutMounting], bookmarkDataIsStale: &stale)
          return "\(d.count) bytes -> \(back.path)"
        } catch { return "failed: \(error)" }
      case "icon": return "icon \(NSWorkspace.shared.icon(forFile: path).size)"
      case "write":
        let p = NSPasteboard.general; p.clearContents()
        return "written \(p.writeObjects([url as NSURL]))"
      case "read":
        do { return "read \(try Data(contentsOf: url).count) bytes" } catch { return "failed: \(error)" }
      default: return "?"
      }
    }
    log("done \(how) in \(t): \(r)")
  }
  finish()
}

// Keeps the place of files in three ways, and finds them again later.
func keepPlaces() {
  var kept: [[String]] = []
  for path in rest.dropFirst() {
    let url = URL(fileURLWithPath: path)
    let (d, t) = timed { try? url.bookmarkData() }
    let ref = (url as NSURL).fileReferenceURL()?.absoluteString ?? "nil"
    kept.append([path, d?.base64EncodedString() ?? "", ref])
    log("kept \(path): bookmark \(d?.count ?? -1) bytes in \(t), \(ref)")
  }
  try! JSONEncoder().encode(kept).write(to: URL(fileURLWithPath: rest[0]))
  finish()
}
func findPlaces() {
  let kept = try! JSONDecoder().decode([[String]].self, from: Data(contentsOf: URL(fileURLWithPath: rest[0])))
  for k in kept {
    var stale = false; var said = ""
    let (path, t): (String?, String) = timed {
      do { return try URL(resolvingBookmarkData: Data(base64Encoded: k[1]) ?? Data(), options: [.withoutUI, .withoutMounting], bookmarkDataIsStale: &stale).path }
      catch { said = "\((error as NSError).domain) \((error as NSError).code)"; return nil }
    }
    let there = path.map { FileManager.default.fileExists(atPath: $0) } ?? false
    log("\((k[0] as NSString).lastPathComponent): by path \(FileManager.default.fileExists(atPath: k[0])); by bookmark \(path ?? "nil \(said)") there \(there) stale \(stale) in \(t); by reference \(NSURL(string: k[2])?.filePathURL?.path ?? "nil")")
  }
  finish()
}

// Puts files on the board as Hako would.
func put() {
  let p = NSPasteboard.general
  p.clearContents()
  let how = rest[0], paths = rest.dropFirst()
  let ok: Bool
  if how == "urls" { ok = p.writeObjects(paths.map { URL(fileURLWithPath: $0) as NSURL }) } else {
    ok = p.writeObjects(paths.map { let i = NSPasteboardItem(); i.setString(URL(fileURLWithPath: $0).absoluteString, forType: .fileURL); return i })
  }
  log("put \(paths.map { ($0 as NSString).lastPathComponent }) as \(how): \(ok), it reads back \(p.pasteboardItems?.map { $0.string(forType: .fileURL) ?? "-" } ?? [])")
  log("END")
  // Stays, as Hako does: what an app put may be asked for later.
  DispatchQueue.main.asyncAfter(deadline: .now() + 7) { exit(0) }
}

func windows() {
  let l = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
  log(l.map { "\($0["kCGWindowOwnerName"] ?? "?")@\($0["kCGWindowLayer"] ?? "?")" }.joined(separator: ", "))
  exit(0)
}

if role == "windows" { windows() }
let app = NSApplication.shared; app.setActivationPolicy(.accessory)
DispatchQueue.main.async {
  if role == "put" { put(); return }
  Thread.detachNewThread {
    autoreleasepool {
      switch role {
      case "dump": dump()
      case "touch": touch()
      case "keep": keepPlaces()
      case "find": findPlaces()
      default: exit(2)
      }
    }
  }
}
app.run()
