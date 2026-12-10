import AppKit

// C ABI surface called from Rust. Everything crosses as plain C types or JSON strings.
public typealias SMCallback = @convention(c) (UnsafePointer<CChar>) -> Void
var smCallback: SMCallback?

func smEmit(_ type: String, _ payload: [String: Any] = [:]) {
    guard let cb = smCallback else { return }
    var obj = payload
    obj["type"] = type
    guard let data = try? JSONSerialization.data(withJSONObject: obj),
          let json = String(data: data, encoding: .utf8) else { return }
    json.withCString { cb($0) }
}

/// APP-11: words Rust put into the language in use, `{"title": …}`.
func smWords(_ json: UnsafePointer<CChar>) -> [String: String] {
    (try? JSONSerialization.jsonObject(with: Data(String(cString: json).utf8))) as? [String: String] ?? [:]
}

func onMain(_ work: @escaping () -> Void) {
    if Thread.isMainThread { work() } else { DispatchQueue.main.async(execute: work) }
}

@_cdecl("sm_init")
public func sm_init(_ cb: SMCallback) { smCallback = cb }

/// Smart Pause's signals (specs/design/smart-pause.md): microphone, camera, the app in front, apps open, power assertions.
@_cdecl("sm_start_smart")
public func sm_start_smart() {
    MicMonitor.shared.start()
    CameraMonitor.shared.start()
    AppWatch.shared.start()
}

@_cdecl("sm_adopt_webview")
public func sm_adopt_webview(_ webview: UnsafeMutableRawPointer, _ kind: Int32, _ index: Int32, _ width: Double, _ height: Double) {
    let view = Unmanaged<NSView>.fromOpaque(webview).takeUnretainedValue()
    onMain { Surfaces.shared.adopt(view, kind: SurfaceKind(rawValue: kind) ?? .toast, index: Int(index), size: NSSize(width: width, height: height)) }
}

/// `opts` is a JSON object (may be empty), e.g. {"pos":"center"} for the toast or {"w":260} for a cursor hugger.
@_cdecl("sm_show")
public func sm_show(_ kind: Int32, _ opts: UnsafePointer<CChar>) {
    let json = String(cString: opts)
    let dict = (try? JSONSerialization.jsonObject(with: Data(json.utf8))) as? [String: Any] ?? [:]
    onMain { Surfaces.shared.show(SurfaceKind(rawValue: kind) ?? .toast, dict) }
}

@_cdecl("sm_hide")
public func sm_hide(_ kind: Int32) { onMain { Surfaces.shared.hide(SurfaceKind(rawValue: kind) ?? .toast) } }

/// tao activates the app at launch; a menu-bar utility should hand focus straight back.
@_cdecl("sm_resign_active")
public func sm_resign_active() {
    DispatchQueue.main.asyncAfter(deadline: .now() + 0.3) {
        let wasActive = NSApp.isActive
        if wasActive { NSApp.deactivate() }
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.3) {
            smEmit("launch-focus", ["was_active": wasActive, "active_now": NSApp.isActive,
                                    "frontmost": NSWorkspace.shared.frontmostApplication?.bundleIdentifier ?? "?"])
        }
    }
}
