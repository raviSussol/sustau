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
      // APP-11 AC9: text cut off by its box, out past the surface's sides, or drawn over other text
      if url.query?.contains("fit=1") == true {
        wv.evaluateJavaScript("""
          (() => { const out = [], short = (s) => s.trim().replace(/\\s+/g, ' ').slice(0, 50);
            // hit-test what's drawn, a tooltip that lets clicks through included
            const all = document.head.appendChild(document.createElement('style'));
            all.textContent = '* { pointer-events: auto !important; }';
            const faded = (el) => { for (let e = el; e; e = e.parentElement) if (+getComputedStyle(e).opacity <= 0.05) return true; return false; };
            const shown = (el) => el && el.getClientRects().length && !el.closest('style,script,[hidden],[aria-hidden=true]')
              && getComputedStyle(el).visibility !== 'hidden' && !faded(el);
            // Something solid (a popover, a dropdown) drawn over text hides it on purpose: the text isn't seen, so it
            // can't clash. Text over text is no such thing: their first solid box holds both.
            const solid = (e) => { const cs = getComputedStyle(e), m = cs.backgroundColor.match(/[\\d.]+/g);
              return (cs.webkitBackdropFilter || 'none') !== 'none' || (m && (m.length < 4 || +m[3] >= 0.5)); };
            const hides = (hit, el) => { for (let e = hit; e && e !== document.body; e = e.parentElement)
              if (solid(e)) return !e.contains(el); return false; };
            const covered = (b, el) => [[.5, .5], [.15, .25], [.85, .25], [.15, .75], [.85, .75]].every(([fx, fy]) =>
              hides(document.elementFromPoint(b.left + fx * b.width, b.top + fy * b.height), el));
            // The part of a box its ancestors let through (a closed drawer shows nothing). A box clips only what it
            // contains in CSS's sense: a fixed box escapes every box around it, an absolute one the unpositioned boxes.
            // A scroller clips too, but what it hides can be scrolled to: text counts as cut off only by a fixed clip
            // with no scroller in between.
            const name = (e) => e.tagName.toLowerCase() + [...e.classList].map((c) => '.' + c).join('');
            const seen = (b, el) => { let l = b.left, t = b.top, r = b.right, btm = b.bottom, cut = false, sx = false, sy = false;
              let pos = 'static';
              for (let e = el; e && e !== document.body; e = e.parentElement) {
                const cs = getComputedStyle(e), o = cs.overflowX + cs.overflowY, positioned = cs.position !== 'static';
                const clips = e === el || pos !== 'absolute' || positioned;
                if (clips && o !== 'visiblevisible') {
                  const c = e.getBoundingClientRect();
                  const fx = /hidden|clip/.test(cs.overflowX) && !sx, fy = /hidden|clip/.test(cs.overflowY) && !sy;
                  if ((fx && (c.left > l + 1 || c.right < r - 1)) || (fy && (c.top > t + 2 || c.bottom < btm - 2))) cut = cut || name(e);
                  sx ||= /auto|scroll/.test(cs.overflowX); sy ||= /auto|scroll/.test(cs.overflowY);
                  l = Math.max(l, c.left); t = Math.max(t, c.top); r = Math.min(r, c.right); btm = Math.min(btm, c.bottom); }
                if (cs.position === 'fixed') break;
                if (clips && cs.position !== 'static') pos = cs.position;
                else if (clips) pos = pos === 'absolute' ? 'absolute' : 'static';
              }
              return { left: l, top: t, right: r, bottom: btm, width: r - l, height: btm - t, cut }; };
            for (const el of document.querySelectorAll('body *')) {
              if (!shown(el) || !/\\S/.test(el.textContent) || el.matches('input,select,textarea,svg,svg *') || el.closest('.roll')) continue;
              const cs = getComputedStyle(el), clips = /hidden|clip/.test(cs.overflowX + cs.overflowY) || cs.textOverflow === 'ellipsis';
              // a rolling countdown's outgoing digit drops below the line for a moment: only width counts there
              if (clips && (el.scrollWidth > el.clientWidth + 1 || (!el.querySelector('.roll') && el.scrollHeight > el.clientHeight + 2))
                  && [...el.childNodes].some((n) => n.nodeType === 3 && /\\S/.test(n.textContent)))
                out.push('clipped: ' + short(el.textContent) + ' (by ' + name(el) + ')');
            }
            const boxes = [], w = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
            for (let n; (n = w.nextNode()); ) {
              if (!/\\S/.test(n.textContent) || !shown(n.parentElement)) continue;
              const r = document.createRange(); r.selectNodeContents(n);
              for (const raw of r.getClientRects()) {
                const b = seen(raw, n.parentElement);
                if (b.width < 1 || b.height < 1 || covered(b, n.parentElement)) continue;
                if (b.cut && !n.parentElement.closest('.roll')) out.push('clipped: ' + short(n.textContent) + ' (by ' + b.cut + ')');
                if (b.right > innerWidth + 1 || b.left < -1) out.push('outside: ' + short(n.textContent));
                boxes.push({ b, n });
              }
            }
            // where two texts cross, the one on top may sit on a solid layer the other isn't in
            const layered = (a, c, px, py) => { const hit = document.elementFromPoint(px, py);
              return hides(hit, a.n.parentElement) || hides(hit, c.n.parentElement); };
            for (let i = 0; i < boxes.length; i++) for (let j = i + 1; j < boxes.length; j++) {
              const a = boxes[i], c = boxes[j];
              if (a.n === c.n || a.n.parentElement.closest('.roll') || c.n.parentElement.closest('.roll')) continue;
              const x = Math.min(a.b.right, c.b.right) - Math.max(a.b.left, c.b.left);
              const y = Math.min(a.b.bottom, c.b.bottom) - Math.max(a.b.top, c.b.top);
              if (x > 2 && y > 3 && !layered(a, c, Math.max(a.b.left, c.b.left) + x / 2, Math.max(a.b.top, c.b.top) + y / 2))
                out.push('overlap: ' + short(a.n.textContent) + ' ⟷ ' + short(c.n.textContent));
            }
            all.remove(); return JSON.stringify([...new Set(out)]); })()
          """) { r, err in
          if let err { print("fit check error:", err) }
          if let r = r as? String, r != "[]" { print("fit:", r) }
        }
      }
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
          """) { r, err in if let err { print("latin check error:", err) }; if let r = r as? String, r != "[]" { print("latin:", r) } }
      }
      // APP-11 AC8: in the test language every catalogue string is marked ⟦…⟧, so visible text without a mark
      // nearby, or a label without one, was left out of the catalogues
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
          """) { r, err in if let err { print("unmarked check error:", err) }; if let r = r as? String, r != "[]" { print("unmarked:", r) } }
      }
      // scripts run in order, so this one answers after every check above has printed
      wv.evaluateJavaScript("0") { _, _ in
        wv.takeSnapshot(with: WKSnapshotConfiguration()) { img, err in
          guard let img, let tiff = img.tiffRepresentation, let rep = NSBitmapImageRep(data: tiff),
                let png = rep.representation(using: .png, properties: [:]) else { print("snapshot failed", err as Any); exit(1) }
          try! png.write(to: URL(fileURLWithPath: out)); print("wrote", out); exit(0)
        }
      }
    }
  }
}
app.run()
