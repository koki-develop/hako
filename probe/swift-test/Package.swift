// swift-tools-version: 6.0
// A probe, not for merge: whether a test run by `swift test` on the CI's Mac
// may press keys, read through accessibility and record the screen.
import PackageDescription

let package = Package(
    name: "Probe",
    platforms: [.macOS(.v14)],
    targets: [
        .testTarget(
            name: "ProbeTests",
            path: "Tests/ProbeTests",
            swiftSettings: [.swiftLanguageMode(.v5)]
        ),
    ]
)
