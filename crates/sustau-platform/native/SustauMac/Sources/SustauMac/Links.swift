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

/// APP-11: the first of macOS's preferred languages ("ne-NP", "en-GB"), for *Follow macOS*; caller frees with sm_free.
@_cdecl("sm_preferred_language")
public func sm_preferred_language() -> UnsafeMutablePointer<CChar>? {
    guard let first = Locale.preferredLanguages.first else { return nil }
    return strdup(first)
}

// APP-14: the new-version check. One GET through macOS's own networking, carrying only the Accept header and
// sustau's version as the User-Agent: an ephemeral session keeps no cookies, cache or credentials, and
// Accept-Language is fixed so the Mac's languages aren't sent. Rust reads the answer (sustau_core::update).

/// Only `https`, or a `file:` / local `http:` URL (the hand-test switch, which Rust passes only in hand tests).
private func checkable(_ u: URL) -> Bool {
    switch u.scheme {
    case "https", "file": return true
    case "http": return u.host == "localhost" || u.host == "127.0.0.1"
    default: return false
    }
}

/// Answers `release {status, body}`, or `release {error}` when the request itself failed.
@_cdecl("sm_check_release")
public func sm_check_release(_ url: UnsafePointer<CChar>, _ userAgent: UnsafePointer<CChar>) {
    guard let u = URL(string: String(cString: url)), checkable(u) else {
        smEmit("release", ["error": "refused"])
        return
    }
    var req = URLRequest(url: u, cachePolicy: .reloadIgnoringLocalAndRemoteCacheData, timeoutInterval: 30)
    req.httpShouldHandleCookies = false
    req.setValue("application/vnd.github+json", forHTTPHeaderField: "Accept")
    req.setValue(String(cString: userAgent), forHTTPHeaderField: "User-Agent")
    req.setValue("en", forHTTPHeaderField: "Accept-Language")
    let session = URLSession(configuration: .ephemeral)
    session.dataTask(with: req) { data, response, error in
        if let error {
            smEmit("release", ["error": error.localizedDescription])
            return
        }
        // a file: URL answers without an HTTP status: it was read, so 200
        let status = (response as? HTTPURLResponse)?.statusCode ?? 200
        smEmit("release", ["status": status, "body": String(decoding: data ?? Data(), as: UTF8.self)])
    }.resume()
    session.finishTasksAndInvalidate()
}
