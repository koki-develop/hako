// swift-tools-version: 6.2
// The checks of the built app on a Mac: they start Hako and drive it the way a
// person would. See AGENTS.md beside this file.
import PackageDescription

let settings: [SwiftSetting] = [.treatAllWarnings(as: .error)]

let package = Package(
    name: "HakoChecks",
    platforms: [.macOS(.v15)],
    targets: [
        .target(name: "HakoDriver", swiftSettings: settings),
        .testTarget(name: "HakoChecks", dependencies: ["HakoDriver"], swiftSettings: settings),
    ]
)
