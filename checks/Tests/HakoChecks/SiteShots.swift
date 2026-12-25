// For taking pictures on a branch of its own. Never merged.
import CoreGraphics
import Foundation
import HakoDriver
import Testing

extension Checks {
    /// Takes pictures of Hako for a web page. Never merged.
    @Suite struct SiteShots {
        @Test func probe() async throws {
            try await withTidyDesktop {
                say(try run("/usr/bin/sw_vers", []))
                let modes =
                    CGDisplayCopyAllDisplayModes(
                        CGMainDisplayID(),
                        [kCGDisplayShowDuplicateLowResolutionModes: true] as CFDictionary)
                    as? [CGDisplayMode] ?? []
                for mode in modes {
                    say("MODE \(mode.width)x\(mode.height) \(mode.pixelWidth)x\(mode.pixelHeight)")
                }
                for folder in ["/System/Applications", "/Applications"] {
                    say(try run("/bin/ls", [folder]).replacing("\n", with: ", "))
                }
                let display = try await SharpDisplay.start()
                defer { display.terminate() }
                let bounds = CGDisplayBounds(CGMainDisplayID())
                let mode = CGDisplayCopyDisplayMode(CGMainDisplayID())
                say("MAIN \(bounds) \(mode?.pixelWidth ?? 0)")
                try run("/usr/bin/open", ["/System/Applications"])
                try await pause(.seconds(4), while: "the Finder shows it")
                try shot("probe")
                for number in [
                    "002", "003", "005", "008", "009", "011", "012", "013", "016", "018",
                ] {
                    let file = try photo(number, width: 640)
                    try log("photo-\(number)", try Data(contentsOf: file))
                }
            }
        }
    }
}

/// A display of 1440 by 900 points with two pixels to each, in the place of that of the
/// runner, for as long as its process runs.
enum SharpDisplay {
    static func start() async throws -> Process {
        let folder = FileManager.default.temporaryDirectory
        let source = folder.appending(path: "display.m")
        try Data(code.utf8).write(to: source)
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
                d.maxPixelsHigh = 1800;
                d.sizeInMillimeters = CGSizeMake(330, 206);
                d.serialNum = 1;
                d.productID = 0x1234;
                d.vendorID = 0x3456;
                CGVirtualDisplay *v =
                    [[NSClassFromString(@"CGVirtualDisplay") alloc] initWithDescriptor:d];
                CGVirtualDisplaySettings *s = [NSClassFromString(@"CGVirtualDisplaySettings") new];
                s.hiDPI = 1;
                Class M = NSClassFromString(@"CGVirtualDisplayMode");
                s.modes = @[ [[M alloc] initWithWidth:1440 height:900 refreshRate:60] ];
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

/// Prints a picture of the screen to the log, or of a part of it in points.
func shot(_ name: String, _ part: CGRect? = nil, as type: String = "jpg") throws {
    let file = FileManager.default.temporaryDirectory.appending(path: "\(name).\(type)")
    let place = part.map {
        ["-R\(Int($0.minX)),\(Int($0.minY)),\(Int($0.width)),\(Int($0.height))"]
    }
    try run("/usr/sbin/screencapture", ["-x", "-t", type] + (place ?? []) + [file.path])
    try log(name, try Data(contentsOf: file))
}

/// A photo of Yosemite that its photographer gave to the public domain (CC0).
func photo(_ number: String, width: Int) throws -> URL {
    let file = FileManager.default.temporaryDirectory.appending(
        path: "photo-\(number)-\(width).jpg")
    let name = "Yosemite_National_Park_-_HCP_-_October_07,_2022_-_\(number).jpg"
    try run(
        "/usr/bin/curl",
        [
            "-sSfL", "--retry", "3", "-A", "web-page-pictures/1.0", "-o", file.path,
            "https://commons.wikimedia.org/wiki/Special:FilePath/\(name)?width=\(width)",
        ])
    return file
}

/// Prints a file to the log, in lines short enough for it.
func log(_ name: String, _ data: Data) throws {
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
