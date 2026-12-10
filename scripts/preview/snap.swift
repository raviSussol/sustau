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
      // APP-11 AC8: in the test language every catalogue string is marked ⟦…⟧, so visible text without a mark
      // nearby, or a label without one, was left out of the catalogues
      if url.query?.contains("lang=ne") == true {
        // in नेपाली with Devanagari digits: visible text with English words or 0–9 in it
        wv.evaluateJavaScript("""
          (() => { const out = [], w = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
            for (let n; (n = w.nextNode()); ) { const s = n.textContent.trim(), el = n.parentElement;
              if (!/[A-Za-z]{2}|[0-9]/.test(s) || !el || el.closest('style,script,svg,[hidden]')) continue;
              if (el.getClientRects().length) out.push(s); }
            for (const el of document.querySelectorAll('[aria-label],[title],[placeholder]'))
              for (const a of ['aria-label', 'title', 'placeholder']) { const v = el.getAttribute(a);
                if (v && /[A-Za-z]{2}|[0-9]/.test(v)) out.push(a + '=' + v); }
            return JSON.stringify([...new Set(out)]); })()
          """) { r, _ in if let r = r as? String, r != "[]" { print("latin:", r) } }
      }
      if url.query?.contains("lang=qps") == true {
        wv.evaluateJavaScript("""
          (() => { const out = [], letters = /[A-Za-z]{2}/;
            const depth = (tc, at) => [...tc.slice(0, at)].reduce((d, c) => d + (c === '⟦') - (c === '⟧'), 0);
            const inside = (el, s) => { for (let i = 0; el && i < 3; i++, el = el.parentElement) { const at = el.textContent.indexOf(s);
              if (at >= 0 && depth(el.textContent, at) > 0) return true; } return false; };
            const w = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
            for (let n; (n = w.nextNode()); ) { const s = n.textContent.trim(), el = n.parentElement;
              if (!letters.test(s) || !el || el.closest('style,script,svg,[hidden]') || /[⟦⟧]/.test(s) || inside(el, s)) continue;
              if (el.getClientRects().length) out.push(s); }
            for (const el of document.querySelectorAll('[aria-label],[title],[placeholder]'))
              for (const a of ['aria-label', 'title', 'placeholder']) { const v = el.getAttribute(a);
                if (v && letters.test(v) && !v.includes('⟦')) out.push(a + '=' + v); }
            return JSON.stringify([...new Set(out)]); })()
          """) { r, _ in if let r = r as? String, r != "[]" { print("unmarked:", r) } }
      }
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
