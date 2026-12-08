// swift-tools-version:6.0
import PackageDescription

let package = Package(
    name: "SustauMac",
    platforms: [.macOS(.v15)],
    products: [.library(name: "SustauMac", type: .static, targets: ["SustauMac"])],
    targets: [.target(name: "SustauMac", path: "Sources/SustauMac")],
    swiftLanguageModes: [.v5]
)
