import AppKit
import CoreGraphics
import Darwin
import IOKit.pwr_mgt

// Smart Pause signals about apps (SMP-3/4/5, NOT-4; specs/design/smart-pause.md), all without a permission:
// - `front`: the app in front and whether one of its windows covers its display (window bounds and owner from
//   CGWindowList; titles, which need Screen Recording, are never read). On app and Space changes (and 1.5 s
//   after), and every 5 s.
// - `apps`: the apps open, menu-bar apps included. On launch and quit.
// - `assertions`: who keeps the display awake (IOPMCopyAssertionsByProcess), every 5 s.
// The rules (which of these hold a break) are in Rust: `sustau_core::smart`.

/// An app as the signals name it: `{"id": bundle ID, "name": its name}`.
enum AppNames {
    static let me = ProcessInfo.processInfo.processIdentifier

    /// The app a process belongs to: the outermost `.app` around its executable (so a helper inside Google
    /// Chrome.app is Google Chrome), else the process's own bundle ID and name. WebKit's processes live in the
    /// system's WebKit, outside any app: they're Safari's when Safari is open.
    static func ref(pid: pid_t) -> [String: String]? {
        if let path = executablePath(pid), let outer = outermostApp(path), let ref = ref(bundleAt: outer) {
            return ref
        }
        let app = NSRunningApplication(processIdentifier: pid)
        let process = processName(pid) ?? "pid \(pid)"
        let id = app?.bundleIdentifier ?? process
        if id.hasPrefix("com.apple.WebKit"),
           let safari = NSRunningApplication.runningApplications(withBundleIdentifier: "com.apple.Safari").first {
            return ["id": "com.apple.Safari", "name": safari.localizedName ?? "Safari"]
        }
        return ["id": id, "name": app?.localizedName ?? process]
    }

    /// A running app's own `{id, name}` (nil without a bundle ID).
    static func ref(_ app: NSRunningApplication) -> [String: String]? {
        guard let id = app.bundleIdentifier else { return nil }
        return ["id": id, "name": app.localizedName ?? id]
    }

    static func ref(bundleAt url: URL) -> [String: String]? {
        guard let bundle = Bundle(url: url), let id = bundle.bundleIdentifier else { return nil }
        let info = bundle.localizedInfoDictionary ?? [:]
        let name = (info["CFBundleDisplayName"] ?? bundle.infoDictionary?["CFBundleDisplayName"]
                    ?? info["CFBundleName"] ?? bundle.infoDictionary?["CFBundleName"]) as? String
        return ["id": id, "name": name ?? url.deletingPathExtension().lastPathComponent]
    }

    static func executablePath(_ pid: pid_t) -> String? {
        var buf = [CChar](repeating: 0, count: 4 * Int(MAXPATHLEN))
        let n = proc_pidpath(pid, &buf, UInt32(buf.count))
        return n > 0 ? String(cString: buf) : nil
    }

    static func processName(_ pid: pid_t) -> String? {
        var buf = [CChar](repeating: 0, count: 256)
        let n = proc_name(pid, &buf, UInt32(buf.count))
        return n > 0 ? String(cString: buf) : nil
    }

    /// `/Applications/Google Chrome.app/Contents/Frameworks/…/Google Chrome Helper.app/…` → `…/Google Chrome.app`.
    static func outermostApp(_ path: String) -> URL? {
        var url = URL(fileURLWithPath: "/")
        for part in path.split(separator: "/") {
            url.appendPathComponent(String(part))
            if part.hasSuffix(".app") { return url }
        }
        return nil
    }
}

final class AppWatch {
    static let shared = AppWatch()
    private let queue = DispatchQueue(label: "local.sustau.apps", qos: .utility)
    private var timer: DispatchSourceTimer?
    private var started = false
    private var last: [String: String] = [:]

    /// The assertion types that keep the display on (`NoDisplaySleepAssertion` is the old name, still in use).
    private let displayAwake: Set<String> = ["PreventUserIdleDisplaySleep", "NoDisplaySleepAssertion"]

    func start() {
        onMain {
            guard !self.started else { return }
            self.started = true
            let nc = NSWorkspace.shared.notificationCenter
            for name in [NSWorkspace.didActivateApplicationNotification, NSWorkspace.activeSpaceDidChangeNotification] {
                // and again a moment later: an app's windows (or its full screen) often arrive after it activates
                nc.addObserver(forName: name, object: nil, queue: nil) { _ in
                    self.queue.async { self.front() }
                    self.queue.asyncAfter(deadline: .now() + 1.5) { self.front() }
                }
            }
            for name in [NSWorkspace.didLaunchApplicationNotification, NSWorkspace.didTerminateApplicationNotification] {
                nc.addObserver(forName: name, object: nil, queue: nil) { _ in self.queue.async { self.running() } }
            }
            let t = DispatchSource.makeTimerSource(queue: self.queue)
            t.schedule(deadline: .now() + 5, repeating: 5, leeway: .seconds(1))
            t.setEventHandler { self.front(); self.assertions() }
            t.resume()
            self.timer = t
            self.queue.async { self.running(); self.front(); self.assertions() }
        }
    }

    /// Emit only what changed.
    private func emit(_ type: String, _ payload: [String: Any]) {
        guard let data = try? JSONSerialization.data(withJSONObject: payload, options: .sortedKeys) else { return }
        let key = String(decoding: data, as: UTF8.self)
        if last[type] == key { return }
        last[type] = key
        smEmit(type, payload)
    }

    private func front() {
        guard let app = NSWorkspace.shared.frontmostApplication, app.processIdentifier != AppNames.me,
              let ref = AppNames.ref(app) ?? AppNames.ref(pid: app.processIdentifier) else {
            emit("front", ["app": NSNull(), "fullscreen": false])
            return
        }
        emit("front", ["app": ref, "fullscreen": covers(app.processIdentifier)])
    }

    /// SMP-4: one of the app's ordinary windows covers a whole display (±2 pt).
    private func covers(_ pid: pid_t) -> Bool {
        let opts: CGWindowListOption = [.optionOnScreenOnly, .excludeDesktopElements]
        guard let windows = CGWindowListCopyWindowInfo(opts, kCGNullWindowID) as? [[String: Any]] else { return false }
        var count: UInt32 = 0
        CGGetActiveDisplayList(0, nil, &count)
        var ids = [CGDirectDisplayID](repeating: 0, count: Int(count))
        CGGetActiveDisplayList(count, &ids, &count)
        let displays = ids.map(CGDisplayBounds)
        let near = { (a: CGFloat, b: CGFloat) in abs(a - b) <= 2 }
        for w in windows {
            guard (w[kCGWindowOwnerPID as String] as? Int32) == pid, (w[kCGWindowLayer as String] as? Int) == 0,
                  let b = w[kCGWindowBounds as String] as? NSDictionary,
                  let r = CGRect(dictionaryRepresentation: b) else { continue }
            if displays.contains(where: { near($0.minX, r.minX) && near($0.minY, r.minY)
                                          && near($0.width, r.width) && near($0.height, r.height) }) {
                return true
            }
        }
        return false
    }

    private func running() {
        let apps = NSWorkspace.shared.runningApplications
            .filter { $0.activationPolicy != .prohibited && $0.processIdentifier != AppNames.me }
            .compactMap(AppNames.ref)
            .sorted { ($0["id"] ?? "") < ($1["id"] ?? "") }
        emit("apps", ["running": apps])
    }

    /// SMP-3, NOT-4: the display-awake assertions (not sustau's own), with the app each is for.
    private func assertions() {
        var dict: Unmanaged<CFDictionary>?
        guard IOPMCopyAssertionsByProcess(&dict) == kIOReturnSuccess,
              let byPid = dict?.takeRetainedValue() as? [NSNumber: [[String: Any]]] else { return }
        var out: [[String: Any]] = []
        for (pidNum, list) in byPid {
            let pid = pidNum.int32Value
            if pid == AppNames.me { continue }
            for a in list {
                let type = a["AssertType"] as? String ?? ""
                guard displayAwake.contains(type) else { continue }
                // WebKit plays media for the app that asked (`Created for PID` in `pmset -g assertions`)
                let owner = (a["AssertionOnBehalfOfPID"] as? NSNumber)?.int32Value ?? pid
                var item: [String: Any] = [
                    "pid": Int(pid),
                    "process": a["Process Name"] as? String ?? AppNames.processName(pid) ?? "",
                    "type": type,
                    "name": a["AssertName"] as? String ?? "",
                ]
                if let ref = AppNames.ref(pid: owner) { item["app"] = ref }
                out.append(item)
            }
        }
        out.sort { "\($0["pid"] ?? 0)\($0["name"] ?? "")" < "\($1["pid"] ?? 0)\($1["name"] ?? "")" }
        emit("assertions", ["list": out])
    }
}


/// SMP-1/3/5: pick an app (Smart Pause's exclusions and chosen apps). `{"id", "name"}` as JSON (the caller frees
/// it with sm_free), or nil if cancelled or the app has no bundle ID. `words`: `{"title", "prompt"}`, in the language in
/// use (APP-11: Swift shows no words of its own).
@_cdecl("sm_choose_app")
public func sm_choose_app(_ words: UnsafePointer<CChar>) -> UnsafeMutablePointer<CChar>? {
    let w = smWords(words)
    let ask: () -> URL? = {
        let panel = NSOpenPanel()
        panel.title = w["title"] ?? ""
        panel.prompt = w["prompt"] ?? ""
        panel.allowedContentTypes = [.application]
        panel.allowsMultipleSelection = false
        panel.canChooseDirectories = false
        panel.directoryURL = URL(fileURLWithPath: "/Applications")
        NSApp.activate(ignoringOtherApps: true)
        return panel.runModal() == .OK ? panel.url : nil
    }
    let url = Thread.isMainThread ? ask() : DispatchQueue.main.sync(execute: ask)
    guard let url, let ref = AppNames.ref(bundleAt: url),
          let data = try? JSONSerialization.data(withJSONObject: ref) else { return nil }
    return strdup(String(decoding: data, as: UTF8.self))
}

// SMP-6: how long ago a key was pressed or a mouse button let go, and whether one is held. The same
// permission-free source as idle time (`sm_idle_ms`): no Input Monitoring, no Accessibility.

private func since(_ types: [CGEventType]) -> Int64 {
    let secs = types.map { CGEventSource.secondsSinceLastEventType(.combinedSessionState, eventType: $0) }
        .filter(\.isFinite).min() ?? .infinity
    return secs.isFinite ? Int64(secs * 1000) : Int64.max
}

@_cdecl("sm_since_key_ms")
public func sm_since_key_ms() -> Int64 { since([.keyDown]) }

@_cdecl("sm_since_mouse_up_ms")
public func sm_since_mouse_up_ms() -> Int64 { since([.leftMouseUp, .rightMouseUp, .otherMouseUp]) }

@_cdecl("sm_mouse_down")
public func sm_mouse_down() -> Bool { NSEvent.pressedMouseButtons != 0 }
