fn main() {
    // APP-13: About's copyright and licence, from `bundle.copyright` in tauri.conf.json, the one place it's written.
    // Tauri leaves `bundle` out of the config it compiles in (only the bundler, for Info.plist, reads it).
    println!("cargo:rerun-if-changed=tauri.conf.json");
    let conf = std::fs::read_to_string("tauri.conf.json").expect("tauri.conf.json");
    let conf: serde_json::Value = serde_json::from_str(&conf).expect("tauri.conf.json is JSON");
    let copyright = conf["bundle"]["copyright"].as_str().unwrap_or_default();
    println!("cargo:rustc-env=SUSTAU_COPYRIGHT={copyright}");
    tauri_build::build()
}
