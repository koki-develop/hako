// Pictures of the windows, on a branch of its own. Never merged.
import Foundation
import HakoDriver
import Testing

extension Checks {
    @Suite struct AiShots {
        @Test func light() async throws { try await take(.light) }
        @Test func dark() async throws { try await take(.dark) }
    }
}

private func take(_ mode: MacLook.Mode) async throws {
    try speakJapanese()
    let display = try await SharpDisplay.start()
    defer { display.terminate() }
    let server = try ModelServer(
        saying: "はい",
        uses: [
            .init(
                when: "make a file", tool: "Bash",
                input: #"{"command":"touch /tmp/never","description":"Make a file"}"#)
        ])
    try await server.start()
    defer { server.stop() }
    var talked: TalkedBefore?
    defer { try? talked?.restore() }
    let start: () async throws -> Void = {
        talked = try TalkedBefore(["Said before."], did: [], server: server)
    }
    func around(_ frame: CGRect, _ name: String) async throws {
        try await pause(.seconds(1))
        try shot("\(name)-\(mode.rawValue)", frame.insetBy(dx: -48, dy: -48), as: "png")
    }
    try await withHako(
        japanese + ["--login"], look: MacLook(mode, mode == .light ? .white : .black),
        before: start
    ) { hako in
        try await Record.wait(
            for: "Hako listens for Option+Space", in: hako, lines: "registered the global hotkeys")
        try await Keyboard.optionSpace()
        try await Launcher.waitShown(hako, "Option+Space shows the launcher")
        try await Keyboard.type("bots")
        try await pause(.seconds(1))
        try await around(try Launcher.frame(of: hako), "launcher")
        try await Keyboard.press(.enter)
        try await AiWindow.waitAsks(hako)
        try await around(try AiWindow.frame(of: hako), "confirm")
        try await Keyboard.press(.escape)
        try await AiWindow.waitClosed(hako, "Escape closes the window")
        try await MenuBar.choose("設定…", in: hako)
        try await SettingsWindow.waitInFront(hako, "the settings show")
        try await Pointer.park()
        try await around(try SettingsWindow.frame(of: hako), "settings-off")
        try await SettingsWindow.pressAiFeatures(in: hako)
        try await AiWindow.waitAsks(hako)
        try await Keyboard.press(.enter)
        try await SettingsWindow.waitInFront(hako, "the settings are in front again")
        try await waitSwitch(on: true, hako)
        try await around(try SettingsWindow.frame(of: hako), "settings-on")
        try await openBots(hako)
        try await Keyboard.type("make a file")
        try await Keyboard.press(.enter)
        try await waitText(
            "このコマンドの実行を許可しますか？", hako, "the Bot asks", timeout: .seconds(100))
        try BotsWindow.close(hako)
        try await SettingsWindow.waitInFront(hako, "the settings are in front")
        try await SettingsWindow.pressAiFeatures(in: hako)
        try await around(try SettingsWindow.frame(of: hako), "settings-stop")
    }
}

private enum SharpDisplay {
    static func start(width: Int = 1440, height: Int = 1010) async throws -> Process {
        let folder = FileManager.default.temporaryDirectory
        let source = folder.appending(path: "display.m")
        let sized = code.replacing("1440", with: "\(width)").replacing("1010", with: "\(height)")
            .replacing("2880", with: "\(width * 2)").replacing("2020", with: "\(height * 2)")
        try Data(sized.utf8).write(to: source)
        let tool = folder.appending(path: "display")
        try run(
            "/usr/bin/clang",
            [
                "-fobjc-arc", "-framework", "Foundation", "-framework", "CoreGraphics",
                source.path, "-o", tool.path,
            ])
        let process = Process()
        process.executableURL = tool
        try process.run()
        try await pause(.seconds(6), while: "the display comes")
        return process
    }

    private static let code = """
        #import <Foundation/Foundation.h>
        #import <CoreGraphics/CoreGraphics.h>
        @interface CGVirtualDisplayMode : NSObject
        - (instancetype)initWithWidth:(unsigned)w height:(unsigned)h refreshRate:(double)r;
        @end
        @interface CGVirtualDisplaySettings : NSObject
        @property(retain) NSArray *modes;
        @property unsigned hiDPI;
        @end
        @interface CGVirtualDisplayDescriptor : NSObject
        @property(retain) dispatch_queue_t queue;
        @property(retain) NSString *name;
        @property unsigned maxPixelsWide, maxPixelsHigh, serialNum, productID, vendorID;
        @property CGSize sizeInMillimeters;
        @end
        @interface CGVirtualDisplay : NSObject
        - (instancetype)initWithDescriptor:(CGVirtualDisplayDescriptor *)d;
        - (BOOL)applySettings:(CGVirtualDisplaySettings *)s;
        @property(readonly) unsigned displayID;
        @end
        int main(void) {
            @autoreleasepool {
                CGDirectDisplayID old = CGMainDisplayID();
                Class D = NSClassFromString(@"CGVirtualDisplayDescriptor");
                CGVirtualDisplayDescriptor *d = [D new];
                d.queue = dispatch_get_main_queue();
                d.name = @"Sharp";
                d.maxPixelsWide = 2880;
                d.maxPixelsHigh = 2020;
                d.sizeInMillimeters = CGSizeMake(330, 231);
                d.serialNum = 1;
                d.productID = 0x1234;
                d.vendorID = 0x3456;
                CGVirtualDisplay *v =
                    [[NSClassFromString(@"CGVirtualDisplay") alloc] initWithDescriptor:d];
                CGVirtualDisplaySettings *s = [NSClassFromString(@"CGVirtualDisplaySettings") new];
                s.hiDPI = 1;
                Class M = NSClassFromString(@"CGVirtualDisplayMode");
                s.modes = @[ [[M alloc] initWithWidth:1440 height:1010 refreshRate:60] ];
                BOOL ok = [v applySettings:s];
                CGDirectDisplayID now = v.displayID;
                printf("applied %d, display %u, before %u\\n", ok, now, old);
                sleep(1);
                NSArray *modes = CFBridgingRelease(CGDisplayCopyAllDisplayModes(now,
                    (__bridge CFDictionaryRef)@{(__bridge id)
                        kCGDisplayShowDuplicateLowResolutionModes: @YES}));
                CGDisplayConfigRef c;
                CGBeginDisplayConfiguration(&c);
                for (id one in modes) {
                    CGDisplayModeRef m = (__bridge CGDisplayModeRef)one;
                    printf("has %zu %zu %zu\\n", CGDisplayModeGetWidth(m),
                           CGDisplayModeGetHeight(m), CGDisplayModeGetPixelWidth(m));
                    if (CGDisplayModeGetWidth(m) == 1440 && CGDisplayModeGetPixelWidth(m) == 2880)
                        CGConfigureDisplayWithDisplayMode(c, now, m, NULL);
                }
                CGConfigureDisplayOrigin(c, now, 0, 0);
                CGConfigureDisplayOrigin(c, old, 1440, 0);
                printf("configured %d\\n", CGCompleteDisplayConfiguration(c, kCGConfigureForSession));
                fflush(stdout);
                dispatch_main();
            }
        }
        """
}

private func speakJapanese() throws {
    for setting in [
        ["-g", "AppleLanguages", "-array", "ja", "en"], ["-g", "AppleLocale", "ja_JP"],
        ["-g", "AppleShowScrollBars", "WhenScrolling"],
    ] {
        try run("/usr/bin/defaults", ["write"] + setting)
    }
    _ = try? run("/usr/bin/sudo", ["/usr/sbin/systemsetup", "-settimezone", "Asia/Tokyo"])
    for app in ["Dock", "Finder", "ControlCenter", "SystemUIServer"] {
        _ = try? run("/usr/bin/killall", [app])
    }
    Thread.sleep(forTimeInterval: 3)
    try osascript(
        "tell application \"System Events\" to set autohide of dock preferences to true")
}

private func shot(_ name: String, _ part: CGRect? = nil, as type: String = "jpg") throws {
    let file = FileManager.default.temporaryDirectory.appending(path: "\(name).\(type)")
    let place = part.map {
        ["-R\(Int($0.minX)),\(Int($0.minY)),\(Int($0.width)),\(Int($0.height))"]
    }
    try run("/usr/sbin/screencapture", ["-x", "-t", type] + (place ?? []) + [file.path])
    try log(name, try Data(contentsOf: file))
}

private func log(_ name: String, _ data: Data) throws {
    let text = data.base64EncodedString()
    var at = text.startIndex
    var number = 0
    while at < text.endIndex {
        let end = text.index(at, offsetBy: 30_000, limitedBy: text.endIndex) ?? text.endIndex
        say("SHOT \(name) \(number) \(text[at..<end])")
        at = end
        number += 1
    }
}
