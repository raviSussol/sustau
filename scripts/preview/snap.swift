// Render a page to PNG with WebKit (same engine as the app). Usage: swift snap.swift <url> <w> <h> <out.png> <scenario.js> [bg-css]
import AppKit
import WebKit

let a = CommandLine.arguments
let url = URL(string: a[1])!, w = Double(a[2])!, h = Double(a[3])!, out = a[4]
let here = (a[0] as NSString).deletingLastPathComponent
// mock.js + optional fixtures.js (stats JSON dumped by `cargo test`) are injected before the app boots
let mock = try! String(contentsOfFile: here + "/mock.js", encoding: .utf8)
  + ((try? String(contentsOfFile: here + "/fixtures.js", encoding: .utf8)) ?? "")
let scenario = try! String(contentsOfFile: a[5], encoding: .utf8)
let bg = a.count > 6 ? a[6] : ""

let app = NSApplication.shared
app.setActivationPolicy(.prohibited)
let cfg = WKWebViewConfiguration()
cfg.websiteDataStore = .nonPersistent() // never render a cached, older build
cfg.userContentController.addUserScript(WKUserScript(source: mock, injectionTime: .atDocumentStart, forMainFrameOnly: true))
cfg.userContentController.addUserScript(WKUserScript(source: """
  document.addEventListener('DOMContentLoaded', () => { const s = document.createElement('style'); s.textContent = `html { background: \(bg) !important } *, *::before, *::after { animation-duration: 0s !important; animation-delay: 0s !important; animation-iteration-count: 1 !important; transition: none !important }`; document.head.appendChild(s); });
  """, injectionTime: .atDocumentStart, forMainFrameOnly: true))
let win = NSWindow(contentRect: NSRect(x: -20000, y: -20000, width: w, height: h), styleMask: [.borderless], backing: .buffered, defer: false)
let wv = WKWebView(frame: NSRect(x: 0, y: 0, width: w, height: h), configuration: cfg)
wv.setValue(false, forKey: "drawsBackground")
win.contentView = wv
win.orderFrontRegardless()
wv.load(URLRequest(url: url))
DispatchQueue.main.asyncAfter(deadline: .now() + 1.2) {
  wv.evaluateJavaScript(scenario) { _, err in
    if let err { print("scenario error:", err) }
    DispatchQueue.main.asyncAfter(deadline: .now() + 1.6) {
      wv.evaluateJavaScript("JSON.stringify(window.__errors)") { r, _ in if let r = r as? String, r != "[]" { print("page errors:", r) } }
      let c = WKSnapshotConfiguration()
      wv.takeSnapshot(with: c) { img, err in
        guard let img, let tiff = img.tiffRepresentation, let rep = NSBitmapImageRep(data: tiff),
              let png = rep.representation(using: .png, properties: [:]) else { print("snapshot failed", err as Any); exit(1) }
        try! png.write(to: URL(fileURLWithPath: out)); print("wrote", out); exit(0)
      }
    }
  }
}
app.run()
