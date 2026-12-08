fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        // Builds native/SustauMac with SwiftPM and links the static library + Swift runtime.
        // swift-rs only emits link-search / link-lib directives, which carry through to the final binary.
        swift_rs::SwiftLinker::new("15.0").with_package("SustauMac", "./native/SustauMac").link();
        println!("cargo:rerun-if-changed=native/SustauMac/Sources");
        println!("cargo:rerun-if-changed=native/SustauMac/Package.swift");
    }
}
