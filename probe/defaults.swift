// A probe: whether a setting that is set just before the end of a process is kept.
import Foundation
let arguments = CommandLine.arguments
let defaults = UserDefaults.standard
switch arguments[1] {
case "read": print(defaults.string(forKey: "value") ?? "none")
case "exit": defaults.set(arguments[2], forKey: "value"); exit(0)
default: defaults.set(arguments[2], forKey: "value"); _exit(0)
}
