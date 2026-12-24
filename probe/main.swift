// A probe, not for merge: how a Carbon hot key and an event tap tell of the same key,
// one after the other, and what a tap opened at the press hears of that press.
import AppKit
import Carbon
import CoreGraphics
import Foundation

setvbuf(stdout, nil, _IOLBF, 0)

func now() -> UInt64 { clock_gettime_nsec_np(CLOCK_UPTIME_RAW) }
func ms(_ from: UInt64, _ to: UInt64) -> String {
    String(format: "%.2f", (Double(to) - Double(from)) / 1e6)
}

struct TapHeard {
    var at: UInt64
    var stamp: UInt64
    var kind: String
    var code: Int64
    var repeats: Int64
}

struct Trial {
    var posted: UInt64 = 0
    /// When the handler ran, the time of the event in seconds, pressed or released.
    var carbon: [(UInt64, Double, Bool)] = []
    var taps: [TapHeard] = []
    var tapAsked: UInt64 = 0
    var tapReady: UInt64 = 0
}

let lock = NSLock()
var trial = Trial()
var opensTapAtPress = false
var tap: Tap?

func tapped(
    _: CGEventTapProxy, kind: CGEventType, event: CGEvent, _: UnsafeMutableRawPointer?
) -> Unmanaged<CGEvent>? {
    let at = now()
    let name: String
    switch kind {
    case .keyDown: name = "down"
    case .keyUp: name = "up"
    case .flagsChanged: name = "flags"
    default: name = "other \(kind.rawValue)"
    }
    let heard = TapHeard(
        at: at, stamp: event.timestamp, kind: name,
        code: event.getIntegerValueField(.keyboardEventKeycode),
        repeats: event.getIntegerValueField(.keyboardEventAutorepeat))
    lock.lock()
    trial.taps.append(heard)
    lock.unlock()
    return Unmanaged.passUnretained(event)
}

/// A tap that only listens, on a thread of its own, as Hako opens it.
final class Tap {
    private var loop: CFRunLoop?
    private var port: CFMachPort?

    init?() {
        let ready = DispatchSemaphore(value: 0)
        let thread = Thread { [self] in
            let mask =
                CGEventMask(1 << CGEventType.keyDown.rawValue)
                | CGEventMask(1 << CGEventType.keyUp.rawValue)
                | CGEventMask(1 << CGEventType.flagsChanged.rawValue)
            port = CGEvent.tapCreate(
                tap: .cgSessionEventTap, place: .tailAppendEventTap, options: .listenOnly,
                eventsOfInterest: mask, callback: tapped, userInfo: nil)
            guard let port else {
                ready.signal()
                return
            }
            let source = CFMachPortCreateRunLoopSource(nil, port, 0)
            loop = CFRunLoopGetCurrent()
            CFRunLoopAddSource(loop, source, .defaultMode)
            ready.signal()
            CFRunLoopRun()
            CFMachPortInvalidate(port)
        }
        thread.start()
        ready.wait()
        if port == nil { return nil }
    }

    func close() {
        if let loop { CFRunLoopStop(loop) }
    }
}

func onHotKey(_: EventHandlerCallRef?, event: EventRef?, _: UnsafeMutableRawPointer?) -> OSStatus {
    let at = now()
    let pressed = GetEventKind(event) == UInt32(kEventHotKeyPressed)
    let time = GetEventTime(event)
    lock.lock()
    trial.carbon.append((at, time, pressed))
    let opens = opensTapAtPress && pressed && tap == nil
    lock.unlock()
    if opens {
        let asked = now()
        let opened = Tap()
        let ready = now()
        lock.lock()
        tap = opened
        trial.tapAsked = asked
        trial.tapReady = ready
        lock.unlock()
    }
    return noErr
}

func post(_ code: CGKeyCode, _ flags: CGEventFlags, down: Bool) {
    let source = CGEventSource(stateID: .hidSystemState)
    let event = CGEvent(keyboardEventSource: source, virtualKey: code, keyDown: down)
    event?.flags = flags
    event?.post(tap: .cghidEventTap)
}

func sleepMs(_ ms: UInt32) { usleep(ms * 1000) }

let tab: CGKeyCode = 48
let option: CGKeyCode = 58

func isDown() -> Bool { CGEventSource.keyState(.combinedSessionState, key: tab) }

/// Presses Option+Tab once as the checks do, and gives what was heard of it.
func pressOnce(holdTab: UInt32 = 30, after: UInt32 = 300) -> (Trial, [Bool]) {
    lock.lock()
    trial = Trial()
    lock.unlock()
    post(option, .maskAlternate, down: true)
    sleepMs(150)
    let posted = now()
    post(tab, .maskAlternate, down: true)
    sleepMs(holdTab)
    post(tab, .maskAlternate, down: false)
    var down = [isDown()]
    sleepMs(5)
    down.append(isDown())
    sleepMs(after)
    down.append(isDown())
    post(option, [], down: false)
    sleepMs(100)
    lock.lock()
    var heard = trial
    lock.unlock()
    heard.posted = posted
    return (heard, down)
}

func burners() -> [Process] {
    (0..<ProcessInfo.processInfo.activeProcessorCount * 2).compactMap { _ in
        let burner = Process()
        burner.executableURL = URL(fileURLWithPath: "/usr/bin/yes")
        burner.standardOutput = FileHandle(forWritingAtPath: "/dev/null")
        return (try? burner.run()) == nil ? nil : burner
    }
}

/// The tap opens at the press, as for the first Option+Tab: does it hear that press?
func first(_ times: Int, _ label: String) {
    var leaks = 0
    var worst = 0.0
    for round in 1...times {
        lock.lock()
        opensTapAtPress = true
        lock.unlock()
        let (heard, _) = pressOnce()
        lock.lock()
        opensTapAtPress = false
        let opened = tap
        tap = nil
        lock.unlock()
        opened?.close()
        sleepMs(50)
        let downs = heard.taps.filter { $0.kind == "down" && $0.code == Int64(tab) }
        let presses = heard.carbon.filter { $0.2 }
        let toCarbon = presses.first.map { (Double($0.0) - Double(heard.posted)) / 1e6 } ?? -1
        worst = max(worst, toCarbon)
        if !downs.isEmpty || presses.count != 1 {
            leaks += 1
            let said: [String] = [
            "first \(label) \(round): carbon presses \(presses.count), post->carbon \(toCarbon) ms, ",
            "tap asked \(ms(heard.posted, heard.tapAsked)) ready \(ms(heard.posted, heard.tapReady)), ",
            "tab downs heard by the new tap: ",
            downs.map { "at \(ms(heard.posted, $0.at)) stamp \(ms(heard.posted, $0.stamp)) repeat \($0.repeats)" }
                    .joined(separator: "; "),
        ]
        print(said.joined())
        }
        if round <= 3 {
            let said: [String] = [
            "first \(label) \(round) sample: post->carbon \(toCarbon) ms, tap ready ",
            "\(ms(heard.posted, heard.tapReady)), heard \(heard.taps.map { "\($0.kind) \($0.code) at \(ms(heard.posted, $0.at))" })",
        ]
        print(said.joined())
        }
    }
    print("first \(label): \(leaks) of \(times) rounds heard the press twice, post->carbon at most \(worst) ms")
}

/// The tap is open before the press, as for a second Tab: which comes first, how far apart?
func second(_ times: Int, _ label: String) {
    guard let opened = Tap() else {
        print("second \(label): no tap")
        return
    }
    sleepMs(100)
    var gaps: [Double] = []
    var odd = 0
    var stale = 0
    for round in 1...times {
        let (heard, down) = pressOnce()
        let downs = heard.taps.filter { $0.kind == "down" && $0.code == Int64(tab) }
        let presses = heard.carbon.filter { $0.2 }
        if down.contains(true) { stale += 1 }
        guard downs.count == 1, presses.count == 1 else {
            odd += 1
            print("second \(label) \(round): tap downs \(downs.count), carbon presses \(presses.count), still down \(down)")
            continue
        }
        // Positive when the tap told later than the hot key.
        let gap = (Double(downs[0].at) - Double(presses[0].0)) / 1e6
        gaps.append(gap)
        if round <= 3 || abs(gap) > 20 {
            let said: [String] = [
            "second \(label) \(round): tap after carbon by \(gap) ms; post->tap \(ms(heard.posted, downs[0].at)), ",
            "post->carbon \(ms(heard.posted, presses[0].0)); stamp of the tap \(downs[0].stamp) ns, ",
            "time of the hot key \(UInt64(presses[0].1 * 1e9)) ns, still down \(down)",
        ]
        print(said.joined())
        }
    }
    opened.close()
    let sorted = gaps.sorted()
    let over = gaps.filter { $0 > 30 }.count
    let said: [String] = [
            "second \(label): \(gaps.count) pairs, tap after carbon min \(sorted.first ?? 0) median ",
            "\(sorted.isEmpty ? 0 : sorted[sorted.count / 2]) max \(sorted.last ?? 0) ms, over 30 ms: \(over), ",
            "odd rounds \(odd), rounds with Tab still down after it was let go: \(stale)",
        ]
        print(said.joined())
}

/// Tab is held for a while: is anything told again?
func held() {
    guard let opened = Tap() else { return }
    sleepMs(100)
    let (heard, down) = pressOnce(holdTab: 1500)
    opened.close()
    let downs = heard.taps.filter { $0.kind == "down" && $0.code == Int64(tab) }
    let said: [String] = [
            "held 1.5 s: carbon presses \(heard.carbon.filter { $0.2 }.count), releases ",
            "\(heard.carbon.filter { !$0.2 }.count), tap downs \(downs.count) ",
            "(repeats \(downs.filter { $0.repeats != 0 }.count)), still down after \(down)",
        ]
        print(said.joined())
}

let app = NSApplication.shared
app.setActivationPolicy(.accessory)

var hotKey: EventHotKeyRef?
let registered = RegisterEventHotKey(
    UInt32(kVK_Tab), UInt32(optionKey), EventHotKeyID(signature: 0x7072_6f62, id: 1),
    GetApplicationEventTarget(), 0, &hotKey)
var kinds = [
    EventTypeSpec(eventClass: OSType(kEventClassKeyboard), eventKind: UInt32(kEventHotKeyPressed)),
    EventTypeSpec(eventClass: OSType(kEventClassKeyboard), eventKind: UInt32(kEventHotKeyReleased)),
]
let installed = InstallEventHandler(GetApplicationEventTarget(), onHotKey, 2, &kinds, nil, nil)
print("registered \(registered), installed \(installed), key repeat delay \(NSEvent.keyRepeatDelay) s, every \(NSEvent.keyRepeatInterval) s, cores \(ProcessInfo.processInfo.activeProcessorCount)")

/// A panel as Hako makes them. With `honoursAlpha`, it takes no keyboard while it is clear.
final class KeyPanel: NSPanel {
    var honoursAlpha = false
    override var canBecomeKey: Bool { !honoursAlpha || alphaValue > 0 }
    override var canBecomeMain: Bool { false }
}

func panel(above: Int) -> KeyPanel {
    let panel = KeyPanel(
        contentRect: NSRect(x: 100, y: 100, width: 300, height: 200),
        styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: false)
    panel.isReleasedWhenClosed = false
    panel.level = NSWindow.Level(rawValue: NSWindow.Level.floating.rawValue + above)
    panel.collectionBehavior = .canJoinAllSpaces
    panel.hidesOnDeactivate = false
    panel.animationBehavior = .none
    return panel
}

/// The launcher is on the screen, clear, as while its page draws for the first time,
/// and the list shows over it and hides: who has the keyboard then?
func panels(honoursAlpha: Bool) {
    let launcher = panel(above: 2)
    launcher.honoursAlpha = honoursAlpha
    let list = panel(above: 3)
    launcher.alphaValue = 0
    launcher.ignoresMouseEvents = true
    launcher.orderFrontRegardless()
    list.makeKeyAndOrderFront(nil)
    print("panels, honours alpha \(honoursAlpha): the list is key \(list.isKeyWindow), the launcher \(launcher.isKeyWindow)")
    list.orderOut(nil)
    print("  after the list hid: the launcher is key \(launcher.isKeyWindow), a window is key \(NSApp.keyWindow != nil)")
    launcher.alphaValue = 1
    launcher.makeKeyAndOrderFront(nil)
    print("  shown: the launcher is key \(launcher.isKeyWindow)")
    launcher.orderOut(nil)
}

DispatchQueue.main.asyncAfter(deadline: .now() + 0.5) {
    panels(honoursAlpha: false)
    panels(honoursAlpha: true)
    Thread {
        sleepMs(500)
        held()
        first(40, "idle")
        second(60, "idle")
        let burning = burners()
        sleepMs(500)
        first(40, "busy")
        second(60, "busy")
        for burner in burning { burner.terminate() }
        print("--- end")
        exit(0)
    }.start()
}
app.run()
