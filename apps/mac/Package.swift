// swift-tools-version: 6.2
import PackageDescription

let strict: [SwiftSetting] = [.treatAllWarnings(as: .error)]

let package = Package(
    name: "Fernback",
    platforms: [.macOS(.v26)],
    targets: [
        .target(name: "FernbackKit", swiftSettings: strict),
        .executableTarget(
            name: "Fernback",
            dependencies: ["FernbackKit"],
            swiftSettings: strict + [.defaultIsolation(MainActor.self)]
        ),
        .testTarget(name: "FernbackKitTests", dependencies: ["FernbackKit"], swiftSettings: strict),
        .testTarget(
            name: "FernbackTests",
            dependencies: ["Fernback", "FernbackKit"],
            swiftSettings: strict + [.defaultIsolation(MainActor.self)]
        ),
    ],
    swiftLanguageModes: [.v6]
)
