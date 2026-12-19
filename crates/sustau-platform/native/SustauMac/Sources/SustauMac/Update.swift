import CryptoKit
import Foundation

// APP-10: updates, in the native layer (ADR 0010). Rust decides what is installable and when to restart, and builds
// both addresses; this downloads the archive and its signature, checks them, unpacks the app and checks it, and swaps
// it in place as the very last thing before sustau quits. It shows no words of its own: it answers `install` events
// and `sm_relaunch`'s JSON, and Rust puts them into words.

/// One install at a time, and the unpacked app kept between `sm_install_update` and `sm_relaunch`.
private let updateQueue = DispatchQueue(label: "local.sustau.update")
/// The checked app, and the folder holding it (on the running app's volume). Only touched on `updateQueue`.
nonisolated(unsafe) private var staged: (app: URL, folder: URL)?

/// `{archive, signature, version, user_agent, public_key}` from Rust. Answers `install {stage: downloading | ready}`
/// or `install {error: unwritable | download | signature | bundle}`; on any error nothing is kept.
@_cdecl("sm_install_update")
public func sm_install_update(_ json: UnsafePointer<CChar>) {
    let text = String(cString: json)
    updateQueue.async {
        if let error = install(text) { smEmit("install", ["error": error]) }
    }
}

/// Swap the running app for the checked one and have the new copy opened once this process has ended. Rust calls it
/// last, then quits. `{"ok": true}`, or `{"error": "swap"}` with the running app as it was; caller frees with sm_free.
@_cdecl("sm_relaunch")
public func sm_relaunch() -> UnsafeMutablePointer<CChar>? {
    let out = updateQueue.sync { relaunch() }
    let data = (try? JSONSerialization.data(withJSONObject: out)) ?? Data(#"{"error":"swap"}"#.utf8)
    return strdup(String(decoding: data, as: UTF8.self))
}

/// Whether this copy can replace itself without asking for a password: a real `.app`, not translocated (run from
/// where it was downloaded) nor on a read-only volume (the disk image), and both it and its folder writable by this
/// user (not a standard account in /Applications, nor a copy another user installed).
private func canReplace(_ bundle: URL) -> Bool {
    guard bundle.pathExtension == "app", !bundle.path.contains("/AppTranslocation/") else { return false }
    let readOnly = (try? bundle.resourceValues(forKeys: [.volumeIsReadOnlyKey]))?.volumeIsReadOnly ?? true
    let fm = FileManager.default
    return !readOnly && fm.isWritableFile(atPath: bundle.path)
        && fm.isWritableFile(atPath: bundle.deletingLastPathComponent().path)
}

/// The whole install, on `updateQueue`. `nil` when the app is ready (and `staged`), else the error to answer.
private func install(_ text: String) -> String? {
    guard let req = (try? JSONSerialization.jsonObject(with: Data(text.utf8))) as? [String: String],
          let archive = req["archive"].flatMap(URL.init(string:)), checkable(archive),
          let signature = req["signature"].flatMap(URL.init(string:)), checkable(signature),
          let version = req["version"], let userAgent = req["user_agent"], let key = req["public_key"]
    else { return "download" }

    let bundle = Bundle.main.bundleURL
    guard canReplace(bundle) else { return "unwritable" }
    smEmit("install", ["stage": "downloading"])
    discard()

    // on the app's own volume, so the swap is one rename
    let fm = FileManager.default
    guard let folder = try? fm.url(for: .itemReplacementDirectory, in: .userDomainMask, appropriateFor: bundle, create: true)
    else { return "unwritable" }
    func fail(_ error: String) -> String {
        try? fm.removeItem(at: folder)
        return error
    }

    // both files, with the check's rules: an ephemeral session, sustau's version as the User-Agent, nothing else
    let zip = folder.appendingPathComponent("update.zip")
    let sig = folder.appendingPathComponent("update.zip.sig")
    let config = URLSessionConfiguration.ephemeral
    config.timeoutIntervalForResource = 600
    let session = URLSession(configuration: config)
    defer { session.finishTasksAndInvalidate() }
    guard download(archive, to: zip, userAgent: userAgent, session: session),
          download(signature, to: sig, userAgent: userAgent, session: session)
    else { return fail("download") }

    // the signature: raw 64-byte Ed25519 over the archive's bytes, by the key built into the app
    guard let raw = Data(base64Encoded: key), let publicKey = try? Curve25519.Signing.PublicKey(rawRepresentation: raw),
          let signed = try? Data(contentsOf: sig), signed.count == 64,
          let bytes = try? Data(contentsOf: zip, options: .mappedIfSafe),
          publicKey.isValidSignature(signed, for: bytes)
    else { return fail("signature") }

    // unpacked: one app, sustau's identifier, the version offered, and its code signature checks
    let unpacked = folder.appendingPathComponent("unpacked")
    guard run("/usr/bin/ditto", ["-x", "-k", zip.path, unpacked.path]),
          let apps = try? fm.contentsOfDirectory(at: unpacked, includingPropertiesForKeys: nil)
              .filter({ $0.pathExtension == "app" }),
          apps.count == 1, let app = apps.first,
          let info = NSDictionary(contentsOf: app.appendingPathComponent("Contents/Info.plist")),
          let id = Bundle.main.bundleIdentifier, info["CFBundleIdentifier"] as? String == id,
          info["CFBundleShortVersionString"] as? String == version,
          run("/usr/bin/codesign", ["--verify", "--deep", "--strict", app.path])
    else { return fail("bundle") }
    try? fm.removeItem(at: zip)
    try? fm.removeItem(at: sig)

    staged = (app, folder)
    smEmit("install", ["stage": "ready"])
    return nil
}

/// Forget an earlier unpacked app (a second install after a failed swap).
private func discard() {
    if let s = staged { try? FileManager.default.removeItem(at: s.folder) }
    staged = nil
}

/// Download `url` into `dest`; `false` on any error or an HTTP status other than 200.
private func download(_ url: URL, to dest: URL, userAgent: String, session: URLSession) -> Bool {
    var req = URLRequest(url: url, cachePolicy: .reloadIgnoringLocalAndRemoteCacheData, timeoutInterval: 30)
    req.httpShouldHandleCookies = false
    req.setValue(userAgent, forHTTPHeaderField: "User-Agent")
    req.setValue("en", forHTTPHeaderField: "Accept-Language")
    let done = DispatchSemaphore(value: 0)
    nonisolated(unsafe) var ok = false
    session.downloadTask(with: req) { file, response, error in
        defer { done.signal() }
        guard error == nil, let file else { return }
        if let http = response as? HTTPURLResponse, http.statusCode != 200 { return }
        ok = (try? FileManager.default.moveItem(at: file, to: dest)) != nil
    }.resume()
    done.wait()
    return ok
}

/// Run a tool and wait: `true` when it exits 0. Its output is dropped.
private func run(_ tool: String, _ args: [String]) -> Bool {
    let p = Process()
    p.executableURL = URL(fileURLWithPath: tool)
    p.arguments = args
    p.standardOutput = FileHandle.nullDevice
    p.standardError = FileHandle.nullDevice
    do { try p.run() } catch { return false }
    p.waitUntilExit()
    return p.terminationStatus == 0
}

/// The helper that will open the new copy, then the swap. Nothing is loaded from the bundle after the swap.
private func relaunch() -> [String: Any] {
    guard let s = staged else { return ["error": "swap"] }
    let bundle = Bundle.main.bundleURL
    guard canReplace(bundle) else { return ["error": "swap"] }

    // A detached shell waits (at most 30 s) for this process to end, so the history file's lock is free, then opens
    // the copy at this path, which by then is the new one. It starts first: if it can't, nothing is swapped and
    // sustau carries on. The development switches (SUSTAU_*) go along, so a hand test reopens on its test profile;
    // an autotest script doesn't, so it isn't run again (`open` hands the app its own environment too, so the
    // helper's has none of them).
    let script = #"pid=$1; shift; i=0; while kill -0 "$pid" 2>/dev/null && [ $i -lt 300 ]; do sleep 0.1; i=$((i+1)); done; exec /usr/bin/open "$@""#
    var args = ["-c", script, "sh", String(ProcessInfo.processInfo.processIdentifier)]
    var env = ProcessInfo.processInfo.environment
    for (k, v) in env where k.hasPrefix("SUSTAU_") {
        env[k] = nil
        if k != "SUSTAU_AUTOTEST" { args += ["--env", "\(k)=\(v)"] }
    }
    args.append(bundle.path)
    let helper = Process()
    helper.executableURL = URL(fileURLWithPath: "/bin/sh")
    helper.arguments = args
    helper.environment = env
    helper.standardInput = FileHandle.nullDevice
    helper.standardOutput = FileHandle.nullDevice
    helper.standardError = FileHandle.nullDevice
    do { try helper.run() } catch { return ["error": "swap"] }

    do {
        // one step on one volume, keeping only the new copy's own attributes (not the old one's quarantine); on
        // failure the original is where it was
        _ = try FileManager.default.replaceItemAt(bundle, withItemAt: s.app, backupItemName: nil,
                                                  options: [.usingNewMetadataOnly])
    } catch {
        helper.terminate()
        return ["error": "swap"]
    }
    try? FileManager.default.removeItem(at: s.folder)
    staged = nil
    return ["ok": true]
}
