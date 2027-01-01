import AppKit
import Foundation
import HakoDriver
import Testing

/// Throwaway, never merged: what other processes see of a style whose text comes later.
extension Checks {
    @Suite struct Probe {
        @Test(arguments: ["here", "sleep", "loop", "item"], ["rtf", "html", "own"])
        func alone(_ way: String, _ form: String) async throws {
            let tool = try lookingTool()
            let watch = Process()
            watch.executableURL = tool
            watch.arguments = ["watch", "4"]
            let pipe = Pipe()
            watch.standardOutput = pipe
            try watch.run()
            try await Task.sleep(for: .seconds(1))
            if way == "here" {
                let board = NSPasteboard.general
                board.clearContents()
                board.setData(Data(contents(form).utf8), forType: type(form))
                try await Task.sleep(for: .seconds(1.5))
                board.setString("added", forType: .string)
            } else {
                try run(tool.path, [way, form])
            }
            let seen = String(
                decoding: pipe.fileHandleForReading.readDataToEndOfFile(), as: UTF8.self)
            print("PROBE \(way) \(form)")
            for line in seen.split(separator: "\n") { print("PROBE   \(line)") }
        }
    }
}

private func contents(_ form: String) -> String {
    form == "rtf" ? #"{\rtf1\ansi {\b styled}}"# : form == "html" ? "<b>styled</b>" : "styled"
}

private func type(_ form: String) -> NSPasteboard.PasteboardType {
    form == "rtf" ? .rtf : form == "html" ? .html : .init("me.koki.hako.checks")
}

private func lookingTool() throws -> URL {
    let folder = FileManager.default.temporaryDirectory
    let tool = folder.appending(path: "hako-probe-tool")
    if FileManager.default.fileExists(atPath: tool.path) { return tool }
    let source = folder.appending(path: "hako-probe-tool.swift")
    try Data(toolSource.utf8).write(to: source)
    try run(
        "/usr/bin/xcrun", ["swiftc", "-swift-version", "5", "-O", source.path, "-o", tool.path])
    return tool
}

private let toolSource = #"""
    import AppKit
    let board = NSPasteboard.general
    let arguments = CommandLine.arguments
    if arguments[1] == "watch" {
        let start = Date()
        var last = ""
        while Date().timeIntervalSince(start) < Double(arguments[2])! {
            autoreleasepool {
                let forms = (board.pasteboardItems ?? []).map { item in
                    item.types.map { $0.rawValue }.joined(separator: "+")
                        + " text=" + (item.string(forType: .string) ?? "none")
                }
                let state = "\(board.changeCount) [" + forms.joined(separator: "|") + "]"
                if state != last {
                    print("\(Int(Date().timeIntervalSince(start) * 1000)) ms \(state)")
                    last = state
                }
            }
            usleep(5000)
        }
    } else {
        let form = arguments[2]
        let type: NSPasteboard.PasteboardType =
            form == "rtf" ? .rtf : form == "html" ? .html : .init("me.koki.hako.checks")
        let contents =
            form == "rtf"
            ? "{\\rtf1\\ansi {\\b styled}}" : form == "html" ? "<b>styled</b>" : "styled"
        board.clearContents()
        if arguments[1] == "item" {
            let item = NSPasteboardItem()
            item.setData(Data(contents.utf8), forType: type)
            board.writeObjects([item])
        } else {
            board.setData(Data(contents.utf8), forType: type)
        }
        if arguments[1] == "loop" {
            RunLoop.main.run(until: Date().addingTimeInterval(1.5))
        } else {
            Thread.sleep(forTimeInterval: 1.5)
        }
        board.setString("added", forType: .string)
        Thread.sleep(forTimeInterval: 0.2)
    }
    """#
