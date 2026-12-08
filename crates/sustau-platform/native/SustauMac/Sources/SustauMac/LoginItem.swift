import Foundation
import ServiceManagement

// APP-6: launch at login, as the app's own login item (SMAppService, macOS 13+). No permission needed; macOS
// lists it in System Settings › General › Login Items, where it can also be turned off, so the status here is
// the truth and the setting follows it. Only a real .app can register: a bare binary (a debug build) answers
// "not-found" or an error.

private func loginItemState(_ error: Error? = nil) -> UnsafeMutablePointer<CChar>? {
    let status: String
    switch SMAppService.mainApp.status {
    case .enabled: status = "enabled"
    case .notRegistered: status = "off"
    case .requiresApproval: status = "needs-approval"
    case .notFound: status = "not-found"
    @unknown default: status = "unknown"
    }
    var out: [String: Any] = ["status": status, "bundle": Bundle.main.bundleURL.path]
    if let error { out["error"] = error.localizedDescription }
    let data = (try? JSONSerialization.data(withJSONObject: out)) ?? Data("{}".utf8)
    return strdup(String(decoding: data, as: UTF8.self))
}

/// `{"status": "enabled" | "off" | "needs-approval" | "not-found", "bundle", "error"?}`; caller frees with sm_free.
@_cdecl("sm_login_item")
public func sm_login_item() -> UnsafeMutablePointer<CChar>? {
    loginItemState()
}

/// Turn launch at login on or off, then answer as `sm_login_item` does (with `error` if macOS refused).
@_cdecl("sm_set_login_item")
public func sm_set_login_item(_ on: Bool) -> UnsafeMutablePointer<CChar>? {
    if !on && SMAppService.mainApp.status == .notRegistered { return loginItemState() } // nothing to undo
    do {
        if on {
            try SMAppService.mainApp.register()
        } else {
            try SMAppService.mainApp.unregister()
        }
        return loginItemState()
    } catch {
        return loginItemState(error)
    }
}

/// System Settings › General › Login Items, where macOS asks for the OK (`needs-approval`).
@_cdecl("sm_open_login_items")
public func sm_open_login_items() {
    onMain { SMAppService.openSystemSettingsLoginItems() }
}
