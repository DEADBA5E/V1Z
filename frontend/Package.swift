// swift-tools-version:5.9
import Foundation
import PackageDescription

// projectM is built as a static library by `make projectm` into build/projectm-install.
let root = URL(fileURLWithPath: #filePath).deletingLastPathComponent().path
let projectM = "\(root)/../build/projectm-install"

let package = Package(
    name: "V1Z",
    platforms: [.macOS(.v14)],
    targets: [
        .target(
            name: "VJEngine",
            path: "Sources/VJEngine",
            cxxSettings: [
                .define("GL_SILENCE_DEPRECATION"),
                .unsafeFlags(["-I\(projectM)/include", "-fobjc-arc"]),
            ],
            linkerSettings: [
                .unsafeFlags(["-L\(projectM)/lib"]),
                .linkedLibrary("projectM-4"),
                .linkedLibrary("c++"),
                .linkedFramework("AppKit"),
                .linkedFramework("OpenGL"),
            ]
        ),
        .executableTarget(
            name: "V1Z",
            dependencies: ["VJEngine"],
            path: "Sources/V1Z"
        ),
    ],
    cxxLanguageStandard: .cxx17
)
