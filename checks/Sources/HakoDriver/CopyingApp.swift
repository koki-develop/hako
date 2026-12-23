import Foundation

/// An app that copies in a way that is hard to read, while it runs.
public final class CopyingApp {
    public enum Way {
        /// Clears the clipboard, and has the text there only after a while.
        case late(seconds: Double)
        /// Promises the text and its HTML, and makes each once it is asked for,
        /// which takes a while.
        case slow(seconds: Double)
        /// Copies the text and promises its HTML, which it takes minutes to make.
        case hanging
    }

    private let process = Process()

    /// Starts it, and it copies at once.
    public init(_ way: Way, _ text: String) throws {
        let copying: String
        switch way {
        case .late(let seconds):
            copying = """
                clipboard.clearContents;
                delay(\(seconds));
                clipboard.setStringForType("\(text)", "public.utf8-plain-text");
                """
        case .slow(let seconds):
            copying = """
                const item = $.NSPasteboardItem.alloc.init;
                promise(item, ["public.utf8-plain-text", "public.html"], \(seconds));
                clipboard.clearContents;
                clipboard.writeObjects($([item]));
                """
        case .hanging:
            copying = """
                const item = $.NSPasteboardItem.alloc.init;
                item.setStringForType("\(text)", "public.utf8-plain-text");
                promise(item, ["public.html"], 300);
                clipboard.clearContents;
                clipboard.writeObjects($([item]));
                """
        }
        process.executableURL = URL(fileURLWithPath: "/usr/bin/osascript")
        process.arguments = [
            "-l", "JavaScript", "-e",
            """
            ObjC.import("AppKit");
            const app = $.NSApplication.sharedApplication;
            app.setActivationPolicy($.NSApplicationActivationPolicyAccessory);
            const clipboard = $.NSPasteboard.generalPasteboard;
            let seconds = 0;
            ObjC.registerSubclass({
                name: "Promises",
                protocols: ["NSPasteboardItemDataProvider"],
                methods: {
                    "pasteboard:item:provideDataForType:": {
                        types: ["void", ["id", "id", "id"]],
                        implementation: (_, item, type) => {
                            $.NSThread.sleepForTimeInterval(seconds);
                            item.setStringForType("\(text)", type);
                        },
                    },
                },
            });
            const promises = $.Promises.alloc.init;
            function promise(item, forms, each) {
                seconds = each;
                item.setDataProviderForTypes(promises, $(forms));
            }
            \(copying)
            app.run;
            """,
        ]
        try process.run()
    }

    public func quit() {
        // One that hangs does not end when it is asked to. Nothing waits for it
        // to be gone: `waitUntilExit` can miss that on another thread than the
        // one that started it, and a check goes from thread to thread.
        kill(process.processIdentifier, SIGKILL)
    }
}
