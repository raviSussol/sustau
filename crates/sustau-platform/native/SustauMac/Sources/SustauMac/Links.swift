import AppKit

// APP-13: the Help menu's and About's links. Rust builds each address; Swift hands it to the default browser, so
// sustau itself connects to nothing (NFR-3).

/// Open an `https` address in the default browser; anything else is ignored.
@_cdecl("sm_open_url")
public func sm_open_url(_ url: UnsafePointer<CChar>) {
    guard let u = URL(string: String(cString: url)), u.scheme == "https" else { return }
    onMain { NSWorkspace.shared.open(u) }
}

/// The macOS version as the system words it ("Version 26.1 (Build 25B78)"); caller frees with sm_free.
@_cdecl("sm_os_version")
public func sm_os_version() -> UnsafeMutablePointer<CChar>? {
    strdup(ProcessInfo.processInfo.operatingSystemVersionString)
}
