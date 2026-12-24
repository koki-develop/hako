import Foundation

setvbuf(stdout, nil, _IOLBF, 0)
let start = Date()
func say(_ s: String) { print(String(format: "%6.1f ", Date().timeIntervalSince(start)) + s) }

@discardableResult
func run(_ args: [String]) -> (Int32, String) {
    let p = Process(), pipe = Pipe()
    p.executableURL = URL(fileURLWithPath: "/usr/bin/env")
    p.arguments = args
    p.standardOutput = pipe
    p.standardError = pipe
    try! p.run()
    let data = pipe.fileHandleForReading.readDataToEndOfFile()
    p.waitUntilExit()
    return (p.terminationStatus, String(decoding: data, as: UTF8.self))
}

func bookmark(_ path: String) -> Data {
    try! URL(fileURLWithPath: path).bookmarkData(options: .withoutImplicitSecurityScope)
}
func resolve(_ data: Data) -> (String?, Bool) {
    var stale = false
    let url = try? URL(
        resolvingBookmarkData: data,
        options: [.withoutUI, .withoutMounting, .withoutImplicitStartAccessing],
        bookmarkDataIsStale: &stale)
    return (url?.path, stale)
}
func exists(_ path: String) -> Bool { var s = stat(); return lstat(path, &s) == 0 }

if CommandLine.arguments.count > 2, CommandLine.arguments[1] == "resolve" {
    let (path, stale) = resolve(Data(base64Encoded: CommandLine.arguments[2])!)
    print(path.map { "\($0) stale=\(stale) exists=\(exists($0))" } ?? "none", terminator: "")
    exit(0)
}
func fresh(_ data: Data) -> String { run([CommandLine.arguments[0], "resolve", data.base64EncodedString()]).1 }

let base = URL(fileURLWithPath: CommandLine.arguments[1]).resolvingSymlinksInPath().path
final class Disk {
    let name: String, folder: String
    var path: String { folder + "/usb" }
    var image: String { folder + "/usb.dmg" }
    init(_ name: String, _ fs: String = "ExFAT", copyOf other: Disk? = nil) {
        self.name = name
        folder = base + "/" + name
        try! FileManager.default.createDirectory(atPath: path, withIntermediateDirectories: true)
        if let other {
            try! FileManager.default.copyItem(atPath: other.image, toPath: image)
        } else {
            let made = run(["diskutil", "image", "create", "blank", "--fs", fs, "--size", "50m", image])
            if made.0 != 0 { say("create failed: \(made)") }
        }
    }
    func plugIn() {
        let r = run(["diskutil", "image", "attach", "--nobrowse", "--mountPoint", path, image])
        if r.0 != 0 { say("attach failed: \(r)") }
    }
    func pullOut() { run(["diskutil", "eject", path]) }
    func about(_ serial: Bool) -> String {
        var s = statfs()
        statfs(path, &s)
        let type = withUnsafePointer(to: &s.f_fstypename) { $0.withMemoryRebound(to: CChar.self, capacity: 16) { String(cString: $0) } }
        let from = withUnsafePointer(to: &s.f_mntfromname) { $0.withMemoryRebound(to: CChar.self, capacity: 1024) { String(cString: $0) } }
        let v = try! URL(fileURLWithPath: path).resourceValues(forKeys: [
            .volumeUUIDStringKey, .volumeCreationDateKey, .volumeSupportsPersistentIDsKey, .volumeNameKey,
        ])
        let raw = serial ? run(["sh", "-c", "sudo dd if=\(from.replacingOccurrences(of: "/dev/disk", with: "/dev/rdisk")) bs=512 count=1 2>/dev/null | xxd -s 100 -l 4 -p"]).1.trimmingCharacters(in: .newlines) : "-"
        return "\(name): \(type) \(from) serial=\(raw) uuid=\(v.volumeUUIDString ?? "nil") created=\(v.volumeCreationDate?.timeIntervalSince1970 ?? -1) persistentIDs=\(v.volumeSupportsPersistentIDs ?? false) name=\(v.volumeName ?? "nil")"
    }
    func uuid() -> String {
        (try? URL(fileURLWithPath: path).resourceValues(forKeys: [.volumeUUIDStringKey]).volumeUUIDString) ?? "nil"
    }
}
func write(_ path: String) { FileManager.default.createFile(atPath: path, contents: Data("before".utf8)) }

/// One disk keeps its a.txt, the other has its own renamed: where is it said to be?
func cross(_ kept: Disk, _ renamed: Disk) -> String {
    write(kept.path + "/a.txt")
    write(renamed.path + "/a.txt")
    let data = bookmark(renamed.path + "/a.txt")
    rename(renamed.path + "/a.txt", renamed.path + "/b.txt")
    let (path, stale) = resolve(data)
    let here: String
    switch path {
    case nil: here = "none"
    case let p? where p.hasPrefix(kept.folder): here = "OTHER DISK stale=\(stale) exists=\(exists(p))"
    case let p?: here = "SAME DISK \(p.suffix(5)) stale=\(stale) exists=\(exists(p))"
    }
    return "\(here) | fresh process: \(fresh(data).replacingOccurrences(of: base, with: ""))"
}
func together(_ jobs: [() -> Void]) { DispatchQueue.concurrentPerform(iterations: jobs.count) { jobs[$0]() } }

func pair(_ label: String, _ i: Int, apart: Bool) {
    var d: [Disk?] = [nil, nil]
    let lock = NSLock()
    func make(_ n: Int) {
        let disk = Disk("\(label)\(i)-\(n)")
        disk.plugIn()
        lock.lock(); d[n] = disk; lock.unlock()
    }
    if apart { make(0); make(1) } else { together([{ make(0) }, { make(1) }]) }
    let (a, b) = (d[0]!, d[1]!)
    if i == 0 { say(a.about(true)); say(b.about(true)) }
    let same = a.uuid() == b.uuid()
    say("\(label) \(i) same uuid=\(same) \(a.uuid().prefix(8)) \(b.uuid().prefix(8)) -> \(cross(a, b))")
    together([{ a.pullOut() }, { b.pullOut() }])
}

func alone(_ label: String, times: Int, freshTimes: Int, _ fs: String = "ExFAT") {
    let disk = Disk("alone-\(label)", fs)
    disk.plugIn()
    var counts: [String: Int] = [:]
    for i in 0..<(times + freshTimes) {
        let (a, b) = (disk.path + "/a.txt", disk.path + "/b.txt")
        write(a)
        let data = bookmark(a)
        rename(a, b)
        var result: String
        if i < times {
            let (p, stale) = resolve(data)
            result = "same process: " + (p.map { "\($0.suffix(5)) stale=\(stale) exists=\(exists($0))" } ?? "none")
        } else {
            result = "fresh process: " + fresh(data).replacingOccurrences(of: disk.path, with: "")
        }
        if exists(a) { result += " (a.txt still there!)" }
        counts[result, default: 0] += 1
        unlink(b)
    }
    say("alone \(label): \(counts)")
    disk.pullOut()
}

say("--- alone: is what is gone ever found?")
alone("quiet", times: 1000, freshTimes: 100)
say("--- a disk and its copy: the same uuid for sure")
do {
    let one = Disk("copied")
    let two = Disk("copy", copyOf: one)
    one.plugIn(); two.plugIn()
    say(one.about(true)); say(two.about(true))
    say("copy, first renamed: " + cross(two, one))
    run(["sh", "-c", "rm -f '\(one.path)'/*.txt '\(two.path)'/*.txt"])
    say("copy, second renamed: " + cross(one, two))
    one.pullOut(); two.pullOut()
}
say("--- two disks made at once, as two tests do")
for i in 0..<14 { pair("at-once", i, apart: false) }
say("--- two disks made one after the other")
for i in 0..<5 { pair("apart", i, apart: true) }
say("--- alone while the Mac is busy")
let busy = (0..<8).map { _ in let p = Process(); p.executableURL = URL(fileURLWithPath: "/usr/bin/yes"); p.standardOutput = FileHandle.nullDevice; try! p.run(); return p }
alone("busy", times: 1000, freshTimes: 60)
busy.forEach { $0.terminate() }
say("--- end")
