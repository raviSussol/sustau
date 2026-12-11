import AppKit
import QuartzCore
import WebKit

enum SurfaceKind: Int32 { case toast = 1, countdown = 2, overlay = 3, orb = 4, quick = 5, hugger = 6, checkIn = 7 }

/// Non-activating panel: can take keyboard focus without activating the app (Spotlight-style),
/// so the user's frontmost app never loses its active state.
final class SMPanel: NSPanel {
    var allowsKey = true
    override var canBecomeKey: Bool { allowsKey }
    override var canBecomeMain: Bool { false }
}

final class Surfaces {
    static let shared = Surfaces()
    private var panels: [SurfaceKind: [Int: SMPanel]] = [:]
    private var webviews: [SurfaceKind: [Int: NSView]] = [:]
    private var followTimers: [SurfaceKind: Timer] = [:]
    private let hover = HoverTracker()
    private var quickClosedAt = Date.distantPast
    private var toastHome = NSRect.zero
    private var swipeOffset: CGFloat = 0
    private var swiping = false
    private var swallowMomentum = false
    private var shake = ShakeDetector()
    private var scrollMonitor: Any?
    /// Each surface's own latest end time (NFR-2): it hides itself then, whatever Rust does.
    private var deadlines: [SurfaceKind: DispatchWorkItem] = [:]
    private var overlay = OverlaySession()
    private var screensObserver: NSObjectProtocol?
    /// The orb's own size: each show starts from it (the hide swells the window, and must not leave it swollen).
    private var orbSize = NSSize.zero
    /// The check-in's glass (CHK-5): a shape under the web view that springs out of a point.
    private var checkInGlass: NSView?
    /// CHK-5 Skeleton look: no glass, and the page takes the chautari apart before the window fades.
    private var checkInSkeleton = false
    private var checkInFade: DispatchWorkItem?
    /// Dim and ripple (CHK-5), on the check-in's screen while it is up.
    private var checkInFx: NSPanel?
    /// The corner radius of each glass surface, to rebuild its glass when Reduce Transparency changes (ACC-4).
    private var radii: [SurfaceKind: CGFloat] = [:]

    // MARK: adopt a Tauri webview into a Swift-owned native window
    func adopt(_ webview: NSView, kind: SurfaceKind, index: Int, size: NSSize) {
        let rect = NSRect(origin: .zero, size: size)
        let panel = SMPanel(contentRect: rect, styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: false)
        panel.isFloatingPanel = true
        panel.hidesOnDeactivate = false
        panel.isOpaque = false
        panel.backgroundColor = .clear
        panel.isMovable = false
        panel.alphaValue = 0
        panel.animationBehavior = .none
        panel.isReleasedWhenClosed = false          // overlays are closed and dropped after every break
        panel.collectionBehavior = [.canJoinAllSpaces, .stationary, .fullScreenAuxiliary, .ignoresCycle]

        let container: NSView
        switch kind {
        case .toast:
            panel.level = .statusBar
            panel.hasShadow = true
            // Focusable on click: becomes key (keyboard works) but never activates the app. The web view
            // accepts the first mouse (set from Rust), so that same click also presses the button.
            panel.becomesKeyOnlyIfNeeded = false
            radii[kind] = 22
            container = Self.glass(cornerRadius: 22)
            hover.attach(to: container)
            observeKey(panel) { smEmit("toast-key", ["key": $0]) }
            installSwipe()
        case .quick:
            // Menu-bar panel: takes keyboard focus as soon as it opens, closes when it loses it.
            panel.level = .popUpMenu
            panel.hasShadow = true
            panel.becomesKeyOnlyIfNeeded = false
            radii[kind] = 18
            container = Self.glass(cornerRadius: 18)
            // Closes on Esc, an action, a click outside, or switching apps (see watchOutside) — not on
            // resign-key alone, which can happen transiently while macOS settles activation.
            observeKey(panel) { smEmit("quick-key", ["key": $0]) }
        case .hugger:
            panel.level = NSWindow.Level(rawValue: NSWindow.Level.screenSaver.rawValue + 1)
            panel.hasShadow = true
            panel.ignoresMouseEvents = true
            panel.allowsKey = false
            radii[kind] = size.height / 2
            container = Self.glass(cornerRadius: size.height / 2)
        case .countdown, .orb:
            // PRE-2: no glass, just the chautari drawn by the page on a clear window, so it covers almost nothing
            panel.level = NSWindow.Level(rawValue: NSWindow.Level.screenSaver.rawValue + 1)
            panel.hasShadow = false
            panel.ignoresMouseEvents = true
            panel.allowsKey = false
            container = NSView()
            if kind == .orb { orbSize = size }
        case .overlay:
            panel.level = .screenSaver                 // 1000: above full-screen apps and the Dock
            panel.hasShadow = false
            panel.becomesKeyOnlyIfNeeded = false
            container = Self.backdrop(overlay.background, screen: overlay.screen(for: index))
        case .checkIn:
            // Above the windows, below the break's surfaces; never takes the keyboard. Clicks only reach it
            // when it waits for Done (see show). The glass is its own view so it can change shape under
            // the page, which stays put.
            panel.level = .statusBar
            panel.hasShadow = false
            panel.allowsKey = false
            panel.ignoresMouseEvents = true
            container = NSView()
            let g = Self.glass(cornerRadius: Self.orb / 2)
            g.frame = rect
            container.addSubview(g)
            checkInGlass = g
        }
        container.frame = rect
        container.autoresizingMask = [.width, .height]
        webview.removeFromSuperview()
        webview.frame = container.bounds
        webview.autoresizingMask = [.width, .height]
        Self.embed(webview, in: container)
        panel.contentView = container
        panels[kind, default: [:]][index] = panel
        webviews[kind, default: [:]][index] = webview
        smEmit("adopted", ["kind": Int(kind.rawValue), "index": index])
        if kind == .overlay {
            if let wv = webview as? WKWebView, let screen = overlay.screen(for: index) {
                wv.configuration.userContentController.addUserScript(
                    WKUserScript(source: Self.topInsetScript(screen), injectionTime: .atDocumentStart, forMainFrameOnly: true))
            }
            presentOverlay(index)
        }
    }

    /// BRK-13: the camera housing (notch) at the top of a built-in display covers the middle of the screen's top
    /// edge, where the break screen has its clock and battery. The page keeps them below `--top-inset`, the screen's
    /// safe-area inset (0 on a display without a notch). Set as the page starts, and again if it has already loaded.
    private static func topInsetScript(_ screen: NSScreen) -> String {
        let px = Int(screen.safeAreaInsets.top.rounded(.up))
        return """
            (() => { const set = () => document.documentElement.style.setProperty('--top-inset', '\(px)px');
              if (document.documentElement) set(); else document.addEventListener('readystatechange', set, { once: true }); })();
            """
    }

    private func setTopInset(_ index: Int) {
        guard let wv = webviews[.overlay]?[index] as? WKWebView, let screen = overlay.screen(for: index) else { return }
        wv.evaluateJavaScript(Self.topInsetScript(screen))
    }

    /// The web view goes inside the glass on macOS 26 (its content view), on top of anything else.
    private static func embed(_ webview: NSView, in container: NSView) {
        if #available(macOS 26.0, *), let g = container as? NSGlassEffectView {
            g.contentView = webview
        } else {
            container.addSubview(webview)
        }
    }

    /// ACC-4: Reduce Transparency changed while sustau runs: every glass surface and an open break screen get
    /// their backing again (glass, or the opaque surface in its place), keeping their web views.
    func restyle() {
        for kind in [SurfaceKind.toast, .quick, .hugger] {
            guard let r = radii[kind] else { continue }
            for (i, p) in panels[kind] ?? [:] {
                guard let wv = webviews[kind]?[i], let old = p.contentView else { continue }
                let c = Self.glass(cornerRadius: r)
                rebuild(p, old: old, new: c, webview: wv)
                if kind == .toast { hover.attach(to: c) }
            }
        }
        if let old = checkInGlass, let parent = old.superview {
            let g = Self.glass(cornerRadius: Self.orb / 2)
            g.frame = old.frame
            g.isHidden = old.isHidden
            parent.replaceSubview(old, with: g)
            checkInGlass = g
        }
        if overlay.on {
            for (i, p) in panels[.overlay] ?? [:] {
                guard let wv = webviews[.overlay]?[i], let old = p.contentView else { continue }
                rebuild(p, old: old, new: Self.backdrop(overlay.background, screen: overlay.screen(for: i)), webview: wv)
            }
        }
    }

    private func rebuild(_ p: NSPanel, old: NSView, new: NSView, webview: NSView) {
        new.frame = old.frame
        new.autoresizingMask = [.width, .height]
        webview.removeFromSuperview()
        webview.frame = new.bounds
        webview.autoresizingMask = [.width, .height]
        Self.embed(webview, in: new)
        p.contentView = new
        if p.isKeyWindow { p.makeFirstResponder(webview) }
    }

    /// BRK-2: `frosted` blurs what's behind the window; `wallpaper` blurs the screen's desktop picture;
    /// `dusk` is a plain dark base the web content paints its gradient over. ACC-4: dusk under Reduce Transparency,
    /// whatever the setting (the page does the same, `html.rt`).
    static func backdrop(_ chosen: String, screen: NSScreen?) -> NSView {
        let dark = NSAppearance(named: .darkAqua)
        let style = Display.shared.reduceTransparency ? "dusk" : chosen
        if style == "dusk" {
            let v = NSView()
            v.wantsLayer = true
            v.layer?.backgroundColor = NSColor(red: 0.08, green: 0.09, blue: 0.17, alpha: 1).cgColor
            return v
        }
        let fx = NSVisualEffectView()
        fx.material = .fullScreenUI
        fx.state = .active
        fx.appearance = dark
        fx.blendingMode = .behindWindow
        if style == "wallpaper", let screen, let url = NSWorkspace.shared.desktopImageURL(for: screen),
           let image = NSImage(contentsOf: url) {
            let base = NSView()
            base.wantsLayer = true
            base.layer?.contents = image
            base.layer?.contentsGravity = .resizeAspectFill
            fx.blendingMode = .withinWindow                // blur the picture underneath, inside this window
            fx.frame = base.bounds
            fx.autoresizingMask = [.width, .height]
            base.addSubview(fx)
            return base
        }
        return fx
    }

    private func observeKey(_ panel: NSPanel, _ cb: @escaping (Bool) -> Void) {
        for (name, key) in [(NSWindow.didBecomeKeyNotification, true), (NSWindow.didResignKeyNotification, false)] {
            NotificationCenter.default.addObserver(forName: name, object: panel, queue: .main) { _ in cb(key) }
        }
    }

    /// ACC-4: the opaque surface a glass becomes under Reduce Transparency, sustau's dusk as the glass shows it on a
    /// dark desktop (the toast's and panel's pages paint their own tint over it, `html.rt` in components.css).
    static let solid = NSColor(srgbRed: 0.13, green: 0.15, blue: 0.27, alpha: 1)

    /// Glass with sustau's tint, or under Reduce Transparency an opaque surface of the same shape (ACC-4).
    /// The glass is always dark (ACC-6): in Light mode over a white page it would turn near-white under white text;
    /// dark, it's at most mid-grey there (measured, native-macos.md), which the pages' tint makes readable.
    static func glass(cornerRadius: CGFloat) -> NSView {
        if Display.shared.reduceTransparency {
            let v = NSView()
            v.wantsLayer = true
            v.layer?.backgroundColor = solid.cgColor
            v.layer?.cornerRadius = cornerRadius
            v.layer?.cornerCurve = .continuous
            v.layer?.masksToBounds = true
            return v
        }
        if #available(macOS 26.0, *) {
            let g = NSGlassEffectView()
            g.cornerRadius = cornerRadius
            g.tintColor = NSColor.black.withAlphaComponent(0.35)
            g.appearance = NSAppearance(named: .darkAqua)
            return g
        }
        let v = NSVisualEffectView()
        v.material = .menu                                  // dark appearance: 123 over white, darker than .hudWindow
        v.appearance = NSAppearance(named: .darkAqua)
        v.blendingMode = .behindWindow
        v.state = .active
        v.wantsLayer = true
        v.layer?.cornerRadius = cornerRadius
        v.layer?.masksToBounds = true
        return v
    }

    static func mouseScreen() -> NSScreen {
        let p = NSEvent.mouseLocation
        return NSScreen.screens.first { NSMouseInRect(p, $0.frame, false) } ?? NSScreen.main ?? NSScreen.screens[0]
    }

    /// The status item lives in an `NSStatusBarWindow` owned by this process (created by Tauri's tray).
    static func statusItemFrame() -> NSRect? {
        NSApp.windows.first { String(describing: type(of: $0)).contains("StatusBarWindow") && $0.isVisible }?.frame
    }

    private static let spring = CAMediaTimingFunction(controlPoints: 0.2, 0.9, 0.25, 1.0)

    // MARK: show / hide with native motion
    func show(_ kind: SurfaceKind, _ opts: [String: Any] = [:]) {
        if kind == .overlay { return beginOverlay(opts) }
        guard let set = panels[kind], !set.isEmpty, let p = set[0] else { return }
        arm(kind, opts["max"] as? Double)
        let before = NSWorkspace.shared.frontmostApplication?.bundleIdentifier ?? "?"
        switch kind {
        case .toast:
            let vf = Self.mouseScreen().visibleFrame
            let size = p.frame.size
            let centered = (opts["pos"] as? String) == "center"
            let x = centered ? vf.midX - size.width / 2 : vf.maxX - size.width - 16
            let target = NSRect(x: x, y: vf.maxY - size.height - 12, width: size.width, height: size.height)
            toastHome = target
            swipeOffset = 0
            EscKey.shared.arm()
            // ACC-3: with Reduce Motion it fades in where it stays
            p.setFrame(Display.shared.reduceMotion ? target : target.offsetBy(dx: 0, dy: 28), display: false)
            p.orderFrontRegardless()
            NSAnimationContext.runAnimationGroup { ctx in
                ctx.duration = 0.38
                ctx.timingFunction = Self.spring
                p.animator().setFrame(target, display: true)
                p.animator().alphaValue = 1
            }
        case .quick:
            if p.isVisible && p.alphaValue > 0 { hide(.quick); return }
            if Date().timeIntervalSince(quickClosedAt) < 0.3 { return } // the same click that just closed it
            let size = p.frame.size
            let anchor = Self.statusItemFrame() ?? NSRect(origin: NSEvent.mouseLocation, size: .zero)
            let screen = NSScreen.screens.first { $0.frame.intersects(anchor) } ?? Self.mouseScreen()
            let vf = screen.visibleFrame
            let x = min(max(anchor.midX - size.width / 2, vf.minX + 8), vf.maxX - size.width - 8)
            let target = NSRect(x: x, y: vf.maxY - size.height - 6, width: size.width, height: size.height)
            p.setFrame(Display.shared.reduceMotion ? target : target.offsetBy(dx: 0, dy: 8), display: false)
            // orderFrontRegardless + makeKey: key window without activating the app (makeKeyAndOrderFront activates)
            p.orderFrontRegardless()
            p.makeKey()
            if let wv = webviews[kind]?[0] { p.makeFirstResponder(wv) }
            watchOutside(p)
            NSAnimationContext.runAnimationGroup { ctx in
                ctx.duration = 0.2
                ctx.timingFunction = Self.spring
                p.animator().setFrame(target, display: true)
                p.animator().alphaValue = 1
            }
            smEmit("quick-open")
        case .countdown, .hugger:
            if let w = opts["w"] as? Double {
                p.setContentSize(NSSize(width: w, height: p.frame.height))
            }
            if kind == .hugger { shake = ShakeDetector() }
            place(p)
            p.orderFrontRegardless()
            NSAnimationContext.runAnimationGroup { $0.duration = 0.2; p.animator().alphaValue = 1 }
            followTimers[kind]?.invalidate()
            let t = Timer(timeInterval: 1.0 / 120.0, repeats: true) { [weak self] _ in
                guard let self else { return }
                self.place(p)
                if kind == .hugger, self.shake.feed(NSEvent.mouseLocation.x) {
                    smEmit("hugger-shaken")
                    self.poof(p, kind)
                }
            }
            RunLoop.main.add(t, forMode: .common)
            followTimers[kind] = t
        case .orb:
            let sf = Self.mouseScreen().frame
            let size = orbSize
            let target = NSRect(x: sf.midX - size.width / 2, y: sf.midY - size.height / 2 + sf.height * 0.06,
                                width: size.width, height: size.height)
            let from = Display.shared.reduceMotion ? target : target.insetBy(dx: size.width * 0.18, dy: size.height * 0.18)
            p.setFrame(from, display: false)
            p.orderFrontRegardless()
            NSAnimationContext.runAnimationGroup { ctx in
                ctx.duration = 0.45
                ctx.timingFunction = Self.spring
                p.animator().setFrame(target, display: true)
                p.animator().alphaValue = 1
            }
        case .checkIn:
            showCheckIn(p, opts)
        case .overlay:
            break // see beginOverlay
        }
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.5) {
            let after = NSWorkspace.shared.frontmostApplication?.bundleIdentifier ?? "?"
            smEmit("focus-check", ["surface": "\(kind)", "frontmost_before": before, "frontmost_after": after,
                                   "app_active": NSApp.isActive, "key": set.values.contains { $0.isKeyWindow },
                                   "levels": set.values.map { $0.level.rawValue },
                                   "frames": set.values.map { NSStringFromRect($0.frame) }])
        }
    }

    // MARK: quick panel: close on a click elsewhere or when another app comes forward
    private var outsideMonitors: [Any] = []
    private var appObserver: NSObjectProtocol?
    private func watchOutside(_ p: NSPanel) {
        stopWatchingOutside()
        let close: () -> Void = { [weak self] in self?.quickClosedAt = Date(); self?.hide(.quick) }
        if let g = NSEvent.addGlobalMonitorForEvents(matching: [.leftMouseDown, .rightMouseDown], handler: { _ in close() }) {
            outsideMonitors.append(g) // clicks in other apps (mouse monitors need no permission)
        }
        if let l = NSEvent.addLocalMonitorForEvents(matching: [.leftMouseDown, .rightMouseDown], handler: { e in
            let cls = e.window.map { String(describing: type(of: $0)) } ?? ""
            if e.window !== p && !cls.contains("StatusBarWindow") { close() } // the status item toggles itself
            return e
        }) { outsideMonitors.append(l) }
        appObserver = NSWorkspace.shared.notificationCenter.addObserver(
            forName: NSWorkspace.didActivateApplicationNotification, object: nil, queue: .main) { n in
            let app = n.userInfo?[NSWorkspace.applicationUserInfoKey] as? NSRunningApplication
            if app?.processIdentifier != ProcessInfo.processInfo.processIdentifier { close() }
        }
    }
    private func stopWatchingOutside() {
        outsideMonitors.forEach(NSEvent.removeMonitor)
        outsideMonitors.removeAll()
        if let o = appObserver { NSWorkspace.shared.notificationCenter.removeObserver(o); appObserver = nil }
    }

    /// After a key-taking surface goes away, hand the keyboard straight back to the user's app.
    private func giveBackFocus() {
        // Leave focus alone if any window still wants it (another panel, or the Settings window just opened).
        let busy = NSApp.windows.contains { w in
            w.isVisible && w.alphaValue > 0 && (w.isKeyWindow || !(w is SMPanel))
                && !String(describing: type(of: w)).contains("StatusBar")
        }
        if !busy && NSApp.isActive { NSApp.deactivate() }
    }

    func hide(_ kind: SurfaceKind) {
        disarm(kind)
        if kind == .overlay { return endOverlay(fade: 0.5) }
        guard let set = panels[kind] else { return }
        if kind == .quick {
            stopWatchingOutside()
            if let p = set[0], p.isVisible { smEmit("quick-close") } // the panel's clock stops ticking (SND-7)
        }
        followTimers[kind]?.invalidate(); followTimers[kind] = nil
        if kind == .toast { hover.reset(); EscKey.shared.disarm() }
        if kind == .checkIn, let p = set[0] { return hideCheckIn(p) }
        if kind == .orb, let p = set[0], p.isVisible {
            // swell and dissolve into the break screen (ACC-3: only dissolve, with Reduce Motion)
            let f = p.frame
            let still = Display.shared.reduceMotion
            NSAnimationContext.runAnimationGroup({ ctx in
                ctx.duration = 0.45
                ctx.timingFunction = CAMediaTimingFunction(name: .easeIn)
                if !still { p.animator().setFrame(f.insetBy(dx: -f.width * 0.2, dy: -f.height * 0.2), display: true) }
                p.animator().alphaValue = 0
            }, completionHandler: { p.orderOut(nil) })
            return
        }
        NSAnimationContext.runAnimationGroup({ ctx in
            ctx.duration = kind == .overlay ? 0.5 : (kind == .quick ? 0.15 : 0.25)
            for p in set.values { p.animator().alphaValue = 0 }
        }, completionHandler: { [weak self] in
            for p in set.values where p.alphaValue == 0 { p.orderOut(nil) }
            if kind == .quick || kind == .toast { self?.giveBackFocus() }
        })
    }

    // MARK: check-in (CHK-5): a glass orb that springs out of a point, at the chosen place
    //
    // show(.checkIn, {pos, count, held, hidden, dim, ripple, max}). One check-in is a 60 pt orb; several together
    // a short capsule, one chautari each (`orbStep` apart). The window is the glass plus `orbMargin` all round (the
    // page draws a halo there) and is sized for each show; the page lays itself out from the same numbers
    // (src/surfaces/check-in.css). In: 0.42 s from a small circle; out: 0.26 s back to it, fading.
    static let orb: CGFloat = 60
    static let orbStep: CGFloat = 46
    static let orbMargin: CGFloat = 14
    static let skeletonMargin: CGFloat = 26
    static let skeletonStep: CGFloat = 60

    private func showCheckIn(_ p: SMPanel, _ opts: [String: Any]) {
        let held = opts["held"] as? Bool ?? false
        let hidden = opts["hidden"] as? Bool ?? true
        let count = max(1, opts["count"] as? Int ?? 1)
        checkInFade?.cancel()
        checkInFade = nil
        checkInSkeleton = opts["look"] as? String == "skeleton"
        // the skeleton's pieces fly out past where the glass would end: more clear room round it
        let m = checkInSkeleton ? Self.skeletonMargin : Self.orbMargin
        let step = checkInSkeleton ? Self.skeletonStep : Self.orbStep
        let glassSize = NSSize(width: Self.orb + CGFloat(count - 1) * step, height: Self.orb)
        let size = NSSize(width: glassSize.width + 2 * m, height: glassSize.height + 2 * m)
        let screen = Self.mouseScreen()
        let vf = screen.visibleFrame
        let origin: NSPoint
        switch opts["pos"] as? String ?? "top-center" {
        case "center": origin = NSPoint(x: vf.midX - size.width / 2, y: vf.midY - size.height / 2 + vf.height * 0.08)
        case "top-right": origin = NSPoint(x: vf.maxX - size.width - 16 + m, y: vf.maxY - size.height - 10 + m)
        case "bottom-right": origin = NSPoint(x: vf.maxX - size.width - 16 + m, y: vf.minY + 16 - m)
        default: origin = NSPoint(x: vf.midX - size.width / 2, y: vf.maxY - size.height - 10 + m)
        }
        let target = NSRect(origin: origin, size: size)
        p.ignoresMouseEvents = !held
        p.sharingType = hidden ? .none : .readOnly
        let wasUp = p.isVisible && p.alphaValue > 0
        p.setFrame(target, display: true)
        guard let g = checkInGlass else { return }
        g.isHidden = checkInSkeleton
        let open = NSRect(origin: NSPoint(x: m, y: m), size: glassSize)
        let seed = Self.orb * 0.45
        let dot = NSRect(x: size.width / 2 - seed / 2, y: size.height / 2 - seed / 2, width: seed, height: seed)
        let still = Display.shared.reduceMotion
        if wasUp || still {
            g.frame = open
            p.orderFrontRegardless()
            NSAnimationContext.runAnimationGroup { $0.duration = 0.2; p.animator().alphaValue = 1 }
        } else {
            g.frame = dot
            p.alphaValue = 0
            p.orderFrontRegardless()
            NSAnimationContext.runAnimationGroup { ctx in
                ctx.duration = 0.42
                ctx.timingFunction = CAMediaTimingFunction(controlPoints: 0.18, 0.95, 0.3, 1)
                g.animator().frame = open
                p.animator().alphaValue = 1
            }
        }
        checkInEffects(screen: screen, centre: NSPoint(x: target.midX, y: target.midY),
                        dim: opts["dim"] as? Bool ?? false, ripple: opts["ripple"] as? Bool ?? false, hidden: hidden)
    }

    private func hideCheckIn(_ p: SMPanel) {
        endCheckInEffects()
        guard p.isVisible, let g = checkInGlass else { p.orderOut(nil); return }
        p.ignoresMouseEvents = true
        if checkInSkeleton && !Display.shared.reduceMotion {
            // the page flies the pieces apart and spins the canopy away (~0.9 s); then the clear window goes
            let fade = DispatchWorkItem { [weak self] in
                self?.checkInFade = nil
                NSAnimationContext.runAnimationGroup({ ctx in
                    ctx.duration = 0.15
                    p.animator().alphaValue = 0
                }, completionHandler: { if p.alphaValue == 0 { p.orderOut(nil) } })
            }
            checkInFade = fade
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.95, execute: fade)
            return
        }
        let seed = Self.orb * 0.5
        let f = p.frame
        let dot = NSRect(x: f.width / 2 - seed / 2, y: f.height / 2 - seed / 2, width: seed, height: seed)
        p.ignoresMouseEvents = true
        NSAnimationContext.runAnimationGroup({ ctx in
            ctx.duration = 0.26
            ctx.timingFunction = CAMediaTimingFunction(controlPoints: 0.5, 0, 0.75, 0.6)
            if !Display.shared.reduceMotion { g.animator().frame = dot } // ACC-3: it only fades
            p.animator().alphaValue = 0
        }, completionHandler: { if p.alphaValue == 0 { p.orderOut(nil) } })
    }

    /// Dim the check-in's screen a little and/or send rings out from it (CHK-5, both off unless chosen).
    private func checkInEffects(screen: NSScreen, centre: NSPoint, dim: Bool, ripple: Bool, hidden: Bool) {
        endCheckInEffects(fade: 0)
        guard dim || ripple else { return }
        let f = screen.frame
        let p = NSPanel(contentRect: f, styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: false)
        p.isOpaque = false
        p.backgroundColor = .clear
        p.hasShadow = false
        p.ignoresMouseEvents = true
        p.isReleasedWhenClosed = false
        p.animationBehavior = .none
        p.level = NSWindow.Level(rawValue: NSWindow.Level.statusBar.rawValue - 1)
        p.collectionBehavior = [.canJoinAllSpaces, .stationary, .fullScreenAuxiliary, .ignoresCycle]
        p.sharingType = hidden ? .none : .readOnly
        p.setFrame(f, display: false)
        let v = NSView(frame: NSRect(origin: .zero, size: f.size))
        v.wantsLayer = true
        p.contentView = v
        guard let root = v.layer else { return }
        let dimLayer = CALayer()
        dimLayer.frame = root.bounds
        dimLayer.backgroundColor = NSColor.black.withAlphaComponent(dim ? 0.28 : 0).cgColor
        root.addSublayer(dimLayer)
        if ripple {
            let c = CGPoint(x: centre.x - f.minX, y: centre.y - f.minY)
            let ring = { (r: CGFloat) in CGPath(ellipseIn: CGRect(x: c.x - r, y: c.y - r, width: 2 * r, height: 2 * r), transform: nil) }
            let start = CACurrentMediaTime() + 0.45
            for i in 0..<3 {
                let l = CAShapeLayer()
                l.path = ring(30)
                l.fillColor = nil
                l.strokeColor = NSColor.white.withAlphaComponent(0.55).cgColor
                l.lineWidth = 1.5
                l.opacity = 0
                root.addSublayer(l)
                let grow = CABasicAnimation(keyPath: "path")
                grow.fromValue = ring(30)
                grow.toValue = ring(320)
                let fade = CAKeyframeAnimation(keyPath: "opacity")
                fade.values = [0, 0.9, 0]
                fade.keyTimes = [0, 0.12, 1]
                let group = CAAnimationGroup()
                group.animations = [grow, fade]
                group.duration = 1.7
                group.beginTime = start + Double(i) * 0.38
                group.timingFunction = CAMediaTimingFunction(controlPoints: 0.15, 0.6, 0.3, 1)
                group.fillMode = .backwards
                l.add(group, forKey: "ripple")
            }
        }
        p.alphaValue = 0
        p.orderFrontRegardless()
        NSAnimationContext.runAnimationGroup { $0.duration = 0.45; p.animator().alphaValue = 1 }
        checkInFx = p
    }

    private func endCheckInEffects(fade: Double = 0.4) {
        guard let p = checkInFx else { return }
        checkInFx = nil
        if fade <= 0 { p.orderOut(nil); p.close(); return }
        NSAnimationContext.runAnimationGroup({ ctx in
            ctx.duration = fade
            p.animator().alphaValue = 0
        }, completionHandler: { p.orderOut(nil); p.close() })
    }

    // MARK: deadlines: every surface hides itself by its own clock (wall time, so sleep counts)
    private func arm(_ kind: SurfaceKind, _ secs: Double?) {
        guard let secs, secs > 0 else { return }
        deadlines[kind]?.cancel()
        let item = DispatchWorkItem { [weak self] in
            self?.hide(kind)
            smEmit("surface-expired", ["kind": Int(kind.rawValue)])
        }
        deadlines[kind] = item
        DispatchQueue.main.asyncAfter(wallDeadline: .now() + secs, execute: item)
    }

    private func disarm(_ kind: SurfaceKind) {
        deadlines[kind]?.cancel()
        deadlines[kind] = nil
    }

    // MARK: break overlay: one panel per screen, web views made for this break and dropped after it
    //
    // show(.overlay, {background, max}) starts a session and asks Rust for one web view per screen
    // ("overlay-need"); each adopted web view presents itself on its screen (index % 100; Rust puts a
    // generation in the hundreds). hide(.overlay) fades out, closes the panels and reports their indexes
    // ("overlay-closed") so Rust can destroy the web views. Showing again during a session only moves the
    // deadline (overtime). A change in the number of screens rebuilds the set; a rearrangement re-frames it.
    private func beginOverlay(_ opts: [String: Any]) {
        let secs = opts["max"] as? Double ?? 600
        if overlay.on {
            overlay.deadline = max(overlay.deadline, Date().addingTimeInterval(secs))
            return
        }
        overlay = OverlaySession()
        overlay.on = true
        overlay.background = opts["background"] as? String ?? "frosted"
        overlay.deadline = Date().addingTimeInterval(secs)
        overlay.frontmost = NSWorkspace.shared.frontmostApplication
        overlay.frames = NSScreen.screens.map(\.frame)
        let t = Timer(timeInterval: 1, repeats: true) { [weak self] _ in
            guard let self, self.overlay.on, Date() >= self.overlay.deadline else { return }
            self.endOverlay(fade: 0.2)
            smEmit("surface-expired", ["kind": Int(SurfaceKind.overlay.rawValue)])
        }
        RunLoop.main.add(t, forMode: .common)
        overlay.timer = t
        if screensObserver == nil {
            screensObserver = NotificationCenter.default.addObserver(
                forName: NSApplication.didChangeScreenParametersNotification, object: nil, queue: .main
            ) { [weak self] _ in self?.screensChanged() }
        }
        smEmit("overlay-need", ["count": NSScreen.screens.count])
    }

    private func presentOverlay(_ index: Int) {
        guard let p = panels[.overlay]?[index] else { return }
        guard overlay.on, let screen = overlay.screen(for: index) else {
            return closeOverlays([index: p], fade: 0) // arrived after the break ended, or one screen too many
        }
        p.setFrame(screen.frame, display: false)
        setTopInset(index)
        p.orderFrontRegardless()
        // key panel = the one under the mouse, so Esc reaches the web content without activating the app
        if screen == Self.mouseScreen() || (panels[.overlay]?.count ?? 0) == 1 {
            p.makeKey()
            if let wv = webviews[.overlay]?[index] { p.makeFirstResponder(wv) }
        }
        NSAnimationContext.runAnimationGroup({ ctx in
            ctx.duration = 0.5 // BRK-4
            p.animator().alphaValue = 1
        }, completionHandler: { [weak self] in
            // the first screen of this break has faded in: a "lock the Mac" break locks now (TYP-5)
            guard let self, self.overlay.on, !self.overlay.shown else { return }
            self.overlay.shown = true
            smEmit("overlay-shown", [:])
        })
    }

    private func endOverlay(fade: Double) {
        overlay.timer?.invalidate()
        let wasOn = overlay.on
        overlay.on = false
        closeOverlays(panels[.overlay] ?? [:], fade: fade)
        if wasOn {
            let before = overlay.frontmost
            DispatchQueue.main.asyncAfter(deadline: .now() + fade + 0.05) { self.restoreFocus(before) }
        }
    }

    /// Fade out, take the web views out of the panels, close the panels, then tell Rust (it destroys the
    /// web views; specs/design/native-macos.md: the panel goes before the Tauri window).
    private func closeOverlays(_ set: [Int: SMPanel], fade: Double) {
        guard !set.isEmpty else { return }
        var views: [Int: NSView] = [:]
        for i in set.keys {
            panels[.overlay]?[i] = nil
            views[i] = webviews[.overlay]?.removeValue(forKey: i)
        }
        let finish = {
            for (i, p) in set {
                views[i]?.removeFromSuperview()
                p.orderOut(nil)
                p.contentView = nil
                p.close()
            }
            smEmit("overlay-closed", ["indexes": Array(set.keys)])
        }
        if fade <= 0 { return finish() }
        NSAnimationContext.runAnimationGroup({ ctx in
            ctx.duration = fade
            for p in set.values { p.animator().alphaValue = 0 }
        }, completionHandler: finish)
    }

    private func screensChanged() {
        guard overlay.on else { return }
        let frames = NSScreen.screens.map(\.frame)
        guard frames != overlay.frames else { return }
        let sameCount = frames.count == overlay.frames.count
        overlay.frames = frames
        if sameCount {
            for (i, p) in panels[.overlay] ?? [:] {
                if let s = overlay.screen(for: i) { p.setFrame(s.frame, display: true); setTopInset(i) }
            }
            return
        }
        // a display came or went: new web views for the new set (the old ones go at once)
        closeOverlays(panels[.overlay] ?? [:], fade: 0)
        smEmit("overlay-need", ["count": frames.count])
    }

    /// BRK-9: after the break, the keyboard goes back to the app that had it.
    private func restoreFocus(_ before: NSRunningApplication?) {
        giveBackFocus()
        let me = ProcessInfo.processInfo.processIdentifier
        if NSWorkspace.shared.frontmostApplication?.processIdentifier == me, let app = before,
           app.processIdentifier != me, !app.isTerminated {
            app.activate()
        }
        smEmit("focus-restored", ["frontmost": NSWorkspace.shared.frontmostApplication?.bundleIdentifier ?? "?"])
    }

    private func poof(_ p: NSPanel, _ kind: SurfaceKind) {
        followTimers[kind]?.invalidate(); followTimers[kind] = nil
        let f = p.frame
        let still = Display.shared.reduceMotion // ACC-3: it fades without the puff
        NSAnimationContext.runAnimationGroup({ ctx in
            ctx.duration = 0.25
            if !still { p.animator().setFrame(f.insetBy(dx: -f.width * 0.15, dy: -f.height * 0.15), display: true) }
            p.animator().alphaValue = 0
        }, completionHandler: { p.orderOut(nil) })
    }

    private func place(_ p: NSPanel) {
        let m = NSEvent.mouseLocation
        let s = p.frame.size
        p.setFrameOrigin(NSPoint(x: m.x + 18, y: m.y - s.height - 18))
    }

    // MARK: two-finger swipe to dismiss the toast (like Notification Center)
    private func installSwipe() {
        guard scrollMonitor == nil else { return }
        scrollMonitor = NSEvent.addLocalMonitorForEvents(matching: .scrollWheel) { [weak self] e in
            guard let self, let p = self.panels[.toast]?[0], e.window === p, p.alphaValue > 0 else { return e }
            return self.swipe(e, p) ? nil : e
        }
    }

    private func swipe(_ e: NSEvent, _ p: NSPanel) -> Bool {
        if !e.momentumPhase.isEmpty { return swallowMomentum }
        if e.phase.contains(.began) { swiping = false; swallowMomentum = false; swipeOffset = 0 }
        let dx = e.scrollingDeltaX, dy = e.scrollingDeltaY
        if !swiping && abs(dx) <= abs(dy) { return false }
        swiping = true
        swallowMomentum = true
        let finger = e.isDirectionInvertedFromDevice ? dx : -dx
        if e.phase.contains(.changed) || e.phase.contains(.began) {
            swipeOffset += finger
            p.setFrameOrigin(NSPoint(x: toastHome.minX + swipeOffset, y: toastHome.minY))
            p.alphaValue = max(0.2, 1 - abs(swipeOffset) / (toastHome.width * 1.2))
        }
        if e.phase.contains(.ended) || e.phase.contains(.cancelled) {
            swiping = false
            if abs(swipeOffset) > 70 {
                let dir: CGFloat = swipeOffset > 0 ? 1 : -1
                NSAnimationContext.runAnimationGroup({ ctx in
                    ctx.duration = 0.22
                    p.animator().setFrameOrigin(NSPoint(x: toastHome.minX + dir * (toastHome.width + 40), y: toastHome.minY))
                    p.animator().alphaValue = 0
                }, completionHandler: { p.orderOut(nil) })
                hover.reset()
                smEmit("toast-swiped")
            } else {
                NSAnimationContext.runAnimationGroup { ctx in
                    ctx.duration = 0.3
                    ctx.timingFunction = Self.spring
                    p.animator().setFrameOrigin(toastHome.origin)
                    p.animator().alphaValue = 1
                }
            }
            swipeOffset = 0
        }
        return true
    }
}

struct OverlaySession {
    var on = false
    var background = "frosted"
    var deadline = Date.distantFuture
    var frontmost: NSRunningApplication?
    var frames: [NSRect] = []
    var timer: Timer?
    /// `overlay-shown` was sent (once per break, when its first screen has faded in).
    var shown = false

    func screen(for index: Int) -> NSScreen? {
        let screens = NSScreen.screens
        let i = index % 100
        return i < screens.count ? screens[i] : nil
    }
}

/// "Shake the mouse to dismiss": several fast left/right reversals within a short window.
struct ShakeDetector {
    private var lastX: CGFloat?
    private var lastDir: CGFloat = 0
    private var reversals: [TimeInterval] = []
    private let start = ProcessInfo.processInfo.systemUptime

    mutating func feed(_ x: CGFloat) -> Bool {
        let now = ProcessInfo.processInfo.systemUptime
        if now - start < 0.6 { lastX = x; return false } // ignore the motion that summoned it
        defer { lastX = x }
        guard let lx = lastX else { return false }
        let d = x - lx
        guard abs(d) > 6 else { return false }              // ~720 pt/s at 120 Hz
        let dir: CGFloat = d > 0 ? 1 : -1
        if lastDir != 0 && dir != lastDir { reversals.append(now) }
        lastDir = dir
        reversals.removeAll { now - $0 > 0.9 }
        return reversals.count >= 4
    }
}

/// Reports mouse enter/exit even when the panel isn't key (WebKit's own hover needs key status).
final class HoverTracker: NSResponder {
    private var inside = false
    func attach(to view: NSView) {
        view.addTrackingArea(NSTrackingArea(rect: .zero,
                                            options: [.mouseEnteredAndExited, .activeAlways, .inVisibleRect],
                                            owner: self, userInfo: nil))
    }
    override func mouseEntered(with event: NSEvent) { set(true) }
    override func mouseExited(with event: NSEvent) { set(false) }
    func reset() { set(false) }
    private func set(_ v: Bool) {
        guard v != inside else { return }
        inside = v
        smEmit("toast-hover", ["inside": v])
    }
}
