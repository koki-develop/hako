// A probe, not for merge: what takes long when macOS makes the icons of apps.
import AppKit
import CryptoKit

setvbuf(stdout, nil, _IOLBF, 0)
let args = Array(CommandLine.arguments.dropFirst())

func now() -> Double { Double(DispatchTime.now().uptimeNanoseconds) / 1e6 }
func cpuOfThread() -> Double { Double(clock_gettime_nsec_np(CLOCK_THREAD_CPUTIME_ID)) / 1e6 }
func cpuOfProcess() -> Double { Double(clock_gettime_nsec_np(CLOCK_PROCESS_CPUTIME_ID)) / 1e6 }
func ms(_ value: Double) -> String { String(format: "%.1f", value) }

struct Made {
  var path = ""
  var find = 0.0
  var draw = 0.0
  var png = 0.0
  var cpu = 0.0
  var data = Data()
  var all: Double { find + draw + png }
}

/// As Hako does (support/icon/platform.rs).
func make(_ path: String, side: Int, dark: Bool) -> Made {
  autoreleasepool {
    var made = Made(path: path)
    let cpu = cpuOfThread()
    let t0 = now()
    let image = NSWorkspace.shared.icon(forFile: path)
    let t1 = now()
    let bitmap = NSBitmapImageRep(
      bitmapDataPlanes: nil, pixelsWide: side, pixelsHigh: side, bitsPerSample: 8,
      samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB,
      bytesPerRow: 0, bitsPerPixel: 0)!
    let context = NSGraphicsContext(bitmapImageRep: bitmap)!
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = context
    context.imageInterpolation = .high
    NSAppearance(named: dark ? .darkAqua : .aqua)!.performAsCurrentDrawingAppearance {
      image.draw(
        in: NSRect(x: 0, y: 0, width: side, height: side), from: .zero, operation: .copy,
        fraction: 1)
    }
    context.flushGraphics()
    NSGraphicsContext.restoreGraphicsState()
    let t2 = now()
    made.data = bitmap.representation(using: .png, properties: [:])!
    (made.find, made.draw, made.png) = (t1 - t0, t2 - t1, now() - t2)
    made.cpu = cpuOfThread() - cpu
    return made
  }
}

func apps() -> [String] {
  var found: [String] = []
  for folder in [
    "/System/Applications", "/System/Applications/Utilities", "/Applications",
    "/System/Library/CoreServices/Applications", "/System/Library/ExtensionKit/Extensions",
  ] {
    for name in (try? FileManager.default.contentsOfDirectory(atPath: folder)) ?? []
    where name.hasSuffix(".app") || name.hasSuffix(".appex") {
      found.append("\(folder)/\(name)")
    }
  }
  // The same order each time, and not by folder.
  return found.sorted {
    SHA256.hash(data: Data($0.utf8)).description < SHA256.hash(data: Data($1.utf8)).description
  }
}

func quantile(_ values: [Double], _ at: Double) -> Double {
  let sorted = values.sorted()
  return sorted.isEmpty ? 0 : sorted[min(sorted.count - 1, Int(Double(sorted.count) * at))]
}

final class Queue<T> {
  private var items: [T]
  private let lock = NSLock()
  init(_ items: [T]) { self.items = items }
  func next() -> T? {
    lock.lock()
    defer { lock.unlock() }
    return items.isEmpty ? nil : items.removeFirst()
  }
  func add(_ more: [T]) {
    lock.lock()
    items += more
    lock.unlock()
  }
}

func digest(_ all: [Made]) -> String {
  var hash = SHA256()
  for made in all.sorted(by: { $0.path < $1.path }) { hash.update(data: made.data) }
  return String(hash.finalize().description.suffix(8))
}

switch args.first {
case "all":  // all <threads> <side> <how many>
  let threads = Int(args[1])!
  let side = Int(args[2])!
  let count = Int(args[3])!
  let queue = Queue(Array(apps().prefix(count)))
  var made: [Made] = []
  let lock = NSLock()
  let group = DispatchGroup()
  let start = now()
  for _ in 0..<threads {
    group.enter()
    Thread.detachNewThread {
      while let path = queue.next() {
        let one = make(path, side: side, dark: false)
        lock.lock()
        made.append(one)
        lock.unlock()
      }
      group.leave()
    }
  }
  group.wait()
  let took = now() - start
  let sum = { (of: (Made) -> Double) in ms(made.map(of).reduce(0, +)) }
  print(
    "all threads=\(threads) side=\(side) n=\(made.count) wall=\(ms(took)) own-cpu=\(ms(cpuOfProcess()))"
      + " median=\(ms(quantile(made.map(\.all), 0.5))) p90=\(ms(quantile(made.map(\.all), 0.9))) max=\(ms(quantile(made.map(\.all), 1)))"
      + " sum-find=\(sum(\.find)) sum-draw=\(sum(\.draw)) sum-png=\(sum(\.png)) sum-thread-cpu=\(sum(\.cpu)) pictures=\(digest(made))"
  )
  print(
    "   slowest: "
      + made.sorted { $0.all > $1.all }.prefix(4).map {
        "\(($0.path as NSString).lastPathComponent) \(ms($0.all)) (cpu \(ms($0.cpu)))"
      }.joined(separator: ", "))
case "ask":  // ask <threads for what is asked, 0 for the one there is> <wait: whether the rest pauses> <rounds>
  // One thread makes all ahead. Each second the page asks for the 8 icons of a list.
  let threads = Int(args[1])!
  let pauses = args[2] == "pause"
  let rounds = Int(args[3])!
  let list = apps()
  let asked = Array(list.suffix(8 * rounds))
  let ahead = Queue(Array(list.dropLast(8 * rounds)))
  let asks = Queue<(String, Int, Double)>([])
  let there = DispatchSemaphore(value: 0)
  var waited = [[Double]](repeating: [], count: rounds)
  let lock = NSLock()
  var open = 0
  let done = DispatchGroup()
  func answer(_ ask: (String, Int, Double)) {
    _ = make(ask.0, side: 56, dark: false)
    lock.lock()
    waited[ask.1].append(now() - ask.2)
    open -= 1
    lock.unlock()
    done.leave()
  }
  for _ in 0..<threads {
    Thread.detachNewThread {
      while true {
        there.wait()
        if let ask = asks.next() { answer(ask) }
      }
    }
  }
  var over = false
  var aheadMade = 0
  Thread.detachNewThread {
    while !over {
      if threads == 0, let ask = asks.next() {
        answer(ask)
        continue
      }
      lock.lock()
      let isOpen = open > 0
      lock.unlock()
      if pauses && isOpen {
        usleep(500)
        continue
      }
      guard let path = ahead.next() else {
        usleep(500)
        continue
      }
      _ = make(path, side: 56, dark: false)
      aheadMade += 1
    }
  }
  usleep(700_000)
  for round in 0..<rounds {
    let at = now()
    let these = asked[(8 * round)..<(8 * round + 8)].map { ($0, round, at) }
    for _ in these { done.enter() }
    lock.lock()
    open += 8
    lock.unlock()
    asks.add(these)
    for _ in these { there.signal() }
    done.wait()
    usleep(300_000)
  }
  over = true
  print(
    "ask threads=\(threads) \(pauses ? "pause" : "go on") ahead=\(aheadMade) own-cpu=\(ms(cpuOfProcess())) first/last of 8: "
      + waited.map { "\(ms($0.min()!))/\(ms($0.max()!))" }.joined(separator: " "))
case "beside":  // beside <whether the one that takes long has a thread of its own> <that one> <its app>
  let heavy = args[2]
  let others = apps().filter { $0.hasPrefix("/System/Applications/") && $0 != heavy }.prefix(8)
  // So that it is not the start of the agent that takes long.
  _ = make("/System/Applications/Chess.app", side: 56, dark: false)
  let start = now()
  let long = DispatchGroup()
  var longTook = 0.0
  let makeLong = {
    _ = make(heavy, side: 56, dark: false)
    longTook = now() - start
  }
  if args[1] == "1" {
    long.enter()
    Thread.detachNewThread {
      makeLong()
      long.leave()
    }
    usleep(20_000)
  } else {
    makeLong()
  }
  var at: [String] = []
  for other in others {
    _ = make(other, side: 56, dark: false)
    at.append(ms(now() - start))
  }
  long.wait()
  print(
    "beside own-thread=\(args[1]) \((heavy as NSString).lastPathComponent) long=\(ms(longTook)) others done at: \(at.joined(separator: " "))"
  )
default:
  fatalError("no such case")
}
