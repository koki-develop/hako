import Darwin
import Foundation

@_silgen_name("responsibility_get_pid_responsible_for_pid")
func responsible(_ pid: pid_t) -> pid_t

let hako = Process()
hako.executableURL = URL(fileURLWithPath: CommandLine.arguments[1])
hako.arguments = ["--login"]
try hako.run()
sleep(20)
let me = getpid()
let hakoPid = hako.processIdentifier
print("this one \(me), its responsible \(responsible(me)), parent \(getppid())")
print("hako \(hakoPid), its responsible \(responsible(hakoPid))")
let ps = Process()
let pipe = Pipe()
ps.executableURL = URL(fileURLWithPath: "/bin/ps")
ps.arguments = ["-axo", "pid=,ppid=,time=,comm="]
ps.standardOutput = pipe
try ps.run()
let text = String(decoding: pipe.fileHandleForReading.readDataToEndOfFile(), as: UTF8.self)
for line in text.split(separator: "\n") {
    let words = line.split(separator: " ", maxSplits: 3)
    guard words.count == 4, let pid = pid_t(words[0]) else { continue }
    if line.contains("WebKit") || line.lowercased().contains("hako") || line.contains("WindowServer") {
        print("\(line) responsible=\(responsible(pid))")
    }
}
hako.terminate()
