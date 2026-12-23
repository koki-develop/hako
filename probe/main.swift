// A probe, not for merge (DEV-416): whether `waitUntilExit` returns on another
// thread than the one that started the process.
import Foundation

setvbuf(stdout, nil, _IOLBF, 0)

/// Runs the body on a new thread, and says whether it ended in time.
func onThread(_ seconds: Double, _ body: @escaping () -> Void) -> Bool {
  let done = DispatchSemaphore(value: 0)
  Thread.detachNewThread {
    body()
    done.signal()
  }
  return done.wait(timeout: .now() + seconds) == .success
}

for (name, elsewhere) in [("the same thread", false), ("another thread", true)] {
  var hung = 0
  for _ in 0..<20 {
    let process = Process()
    process.executableURL = URL(fileURLWithPath: "/bin/sleep")
    process.arguments = ["100"]
    let end = {
      usleep(200_000)
      kill(process.processIdentifier, SIGKILL)
      process.waitUntilExit()
    }
    let ended: Bool
    if elsewhere {
      _ = onThread(5) { try! process.run() }
      ended = onThread(3, end)
    } else {
      ended = onThread(3) {
        try! process.run()
        end()
      }
    }
    if !ended { hung += 1 }
  }
  print("waitUntilExit on \(name): \(hung) of 20 did not return in 3 s")
}
exit(0)
