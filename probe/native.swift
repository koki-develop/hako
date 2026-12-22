// A probe, not for merge (DEV-344): what the settings windows of macOS look like.
import AppKit
import SwiftUI

struct Key: View {
    var body: some View { Button("⌥ Space") {} }
}
struct Grouped: View {
    @State var on = true
    @State var off = false
    var body: some View {
        Form {
            Section {
                LabeledContent("ランチャーを開く") { Key() }
                Toggle("ログイン時に起動", isOn: $on)
                Toggle("ログイン時に起動", isOn: $off)
            }
            Section("クリップボード履歴") {
                LabeledContent("開く") { Key() }
                Picker("保存する期間", selection: .constant(1)) { Text("30日").tag(1) }
            }
            Section { LabeledContent("バージョン", value: "0.2.0"); LabeledContent("GitHub") { Link("koki-develop/hako", destination: URL(string: "https://github.com")!) } }
        }
        .formStyle(.grouped)
    }
}
struct Classic: View {
    @State var on = true
    var body: some View {
        Form {
            LabeledContent("ランチャー:") { Key() }
            Toggle("ログイン時に起動", isOn: $on)
        }.formStyle(.columns).padding(20).frame(width: 480)
    }
}
struct Side: View {
    @State var picked: Int? = 0
    let names = ["一般", "クリップボード履歴", "ウインドウ操作"]
    let icons = ["gearshape", "doc.on.clipboard", "macwindow"]
    var body: some View {
        NavigationSplitView {
            List(0..<3, id: \.self, selection: $picked) { i in Label(names[i], systemImage: icons[i]) }
                .navigationSplitViewColumnWidth(200)
        } detail: { Grouped().navigationTitle("一般") }
    }
}

final class Delegate: NSObject, NSApplicationDelegate {
    var windows: [NSWindow] = []
    func window<V: View>(_ v: V, _ title: String, _ size: NSSize, resizable: Bool = false) -> NSWindow {
        let w = NSWindow(contentViewController: NSHostingController(rootView: v))
        w.title = title
        w.styleMask = resizable ? [.titled, .closable, .miniaturizable, .resizable, .fullSizeContentView] : [.titled, .closable]
        w.setContentSize(size)
        return w
    }
    func applicationDidFinishLaunching(_: Notification) {
        let kind = CommandLine.arguments[1]
        let w: NSWindow
        switch kind {
        case "grouped": w = window(Grouped(), "Hako の設定", NSSize(width: 480, height: 420))
        case "classic": w = window(Classic(), "Hako の設定", NSSize(width: 480, height: 110))
        case "side": w = window(Side(), "一般", NSSize(width: 700, height: 460), resizable: true)
        default:
            let tabs = NSTabViewController()
            tabs.tabStyle = .toolbar
            for (n, i) in [("一般", "gearshape"), ("クリップボード履歴", "doc.on.clipboard"), ("ウインドウ操作", "macwindow")] {
                let c = NSHostingController(rootView: Grouped().frame(width: 480, height: 380))
                c.title = n
                let item = NSTabViewItem(viewController: c)
                item.label = n
                item.image = NSImage(systemSymbolName: i, accessibilityDescription: nil)
                tabs.addTabViewItem(item)
            }
            w = NSWindow(contentViewController: tabs)
            w.styleMask = [.titled, .closable]
            w.toolbarStyle = .preference
        }
        windows = [w]
        w.setFrameTopLeftPoint(NSPoint(x: 100, y: NSScreen.main!.frame.height - 60))
        w.makeKeyAndOrderFront(nil)
        NSApp.activate(ignoringOtherApps: true)
        DispatchQueue.main.asyncAfter(deadline: .now() + 2.5) {
            let f = w.frame
            let top = NSScreen.main!.frame.height - f.maxY
            print("\(kind) frame \(f) content \(w.contentLayoutRect) scale \(w.backingScaleFactor)")
            if kind == "grouped" {
                NSApp.effectiveAppearance.performAsCurrentDrawingAppearance {
                    for (n, c) in [("windowBackground", NSColor.windowBackgroundColor), ("label", .labelColor), ("secondary", .secondaryLabelColor), ("tertiary", .tertiaryLabelColor), ("separator", .separatorColor), ("accent", .controlAccentColor), ("link", .linkColor), ("control", .controlColor), ("quaternaryFill", .quaternarySystemFill), ("tertiaryFill", .tertiarySystemFill), ("red", .systemRed)] {
                        let s = c.usingColorSpace(.sRGB)!
                        print(String(format: "color %@ %.0f %.0f %.0f %.3f", n, s.redComponent * 255, s.greenComponent * 255, s.blueComponent * 255, s.alphaComponent))
                    }
                }
            }
            let p = Process()
            p.executableURL = URL(fileURLWithPath: "/usr/sbin/screencapture")
            p.arguments = ["-x", "-R", "\(Int(f.minX) - 30),\(Int(top) - 20),\(Int(f.width) + 60),\(Int(f.height) + 60)", CommandLine.arguments[2]]
            try! p.run(); p.waitUntilExit()
            exit(0)
        }
    }
}
let app = NSApplication.shared
app.setActivationPolicy(.regular)
let delegate = Delegate()
app.delegate = delegate
app.run()
