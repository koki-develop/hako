// A probe, not for merge (DEV-406): what the settings of Hako show once macOS
// was told, in System Settings, not to start it.
import Foundation
import HakoDriver
import Testing

@Suite(.serialized, .timeLimit(.minutes(10)))
struct Probe {
  @Test func switchedOffInSystemSettings() async throws {
    let tools = ProcessInfo.processInfo.environment["PROBE"]!
    func shell(_ command: String) -> String {
      let said =
        (try? run("/bin/bash", ["-c", "cd '\(tools)'; \(command) 2>&1 || true"])) ?? "failed"
      say("RESULT \(command)\n\(said)")
      return said
    }
    let plist = "~/Library/LaunchAgents/Hako.plist"
    func look(_ when: String, _ hako: Hako) {
      say("RESULT ===== \(when)")
      say("RESULT Hako's switch is on: \(SettingsWindow.launchAtLogin(in: hako) as Any)")
      _ = shell("./state.sh \(plist)")
    }
    try await withHako(["--login"] + japanese) { hako in
      try await WayIn.menuBar.open(hako)
      look("before", hako)
      try await SettingsWindow.pressLaunchAtLogin(in: hako)
      try await pause(.seconds(3), while: "macOS takes note")
      look("switched on in Hako", hako)
      _ = shell("cat \(plist)")
      _ = shell("./ui open; ./ui dump; screencapture -x shots/hako-on.png")
      for name in ["Hako", "Koki Sato", "hako"] {
        let said = shell("./ui toggle '\(name)'")
        if said.contains("pressed") { break }
      }
      try await pause(.seconds(3), while: "macOS takes note")
      _ = shell(
        "screencapture -x shots/hako-off.png; ./ui dump | grep -n -i 'hako\\|koki\\|switch\\|check'"
      )
      look("switched off in System Settings, Hako's settings still open", hako)
      _ = shell("./ui quit")
      try SettingsWindow.close(hako)
      try await SettingsWindow.waitClosed(hako, "the settings close")
      try await WayIn.menuBar.open(hako)
      look("Hako's settings opened again", hako)
      _ = shell("screencapture -x shots/hako-settings.png")
      // What launchd says to the job at the next login.
      _ = shell(
        "launchctl bootstrap gui/$(id -u) \(plist); echo \"bootstrap: $?\"; launchctl print gui/$(id -u)/Hako | head -30; launchctl bootout gui/$(id -u)/Hako"
      )
      // Off and on again in Hako: does macOS start it then?
      try await SettingsWindow.pressLaunchAtLogin(in: hako)
      try await pause(.seconds(2), while: "macOS takes note")
      look("switched off in Hako", hako)
      try await SettingsWindow.pressLaunchAtLogin(in: hako)
      try await pause(.seconds(3), while: "macOS takes note")
      look("switched on again in Hako", hako)
      _ = shell("cp \(plist) kept.plist")
    }
  }
}
