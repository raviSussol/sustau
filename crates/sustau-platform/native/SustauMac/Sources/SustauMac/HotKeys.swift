import Carbon.HIToolbox
import Foundation

// System-wide keys, as Carbon hot keys (no permission needed). One event handler for all of them, so they never
// shadow each other: it answers only the keys it registered and passes the rest on.
// - Esc while a toast is up (PRE-1a): the toast never takes the keyboard on its own, so Esc is caught system-wide
//   only while a toast shows; that one press goes to the toast, not the app in front. Return and Tab still need a
//   click (catching those would get in the way of typing).
// - Your global shortcuts (APP-7), registered whenever the settings change.

private let signature = OSType(0x5355_4553) // "SUES"
private let escID: UInt32 = 1
/// Shortcut ids start here: id → action.
private let firstShortcutID: UInt32 = 100
private var shortcutActions: [UInt32: String] = [:]
private var shortcutRefs: [EventHotKeyRef] = []
private var handler: EventHandlerRef?

private func installHandler() {
    guard handler == nil else { return }
    var spec = EventTypeSpec(eventClass: OSType(kEventClassKeyboard), eventKind: UInt32(kEventHotKeyPressed))
    InstallEventHandler(GetApplicationEventTarget(), { _, event, _ in
        var id = EventHotKeyID()
        let got = GetEventParameter(event, EventParamName(kEventParamDirectObject), EventParamType(typeEventHotKeyID),
                                    nil, MemoryLayout<EventHotKeyID>.size, nil, &id)
        guard got == noErr, id.signature == signature else { return OSStatus(eventNotHandledErr) }
        if id.id == escID {
            smEmit("toast-esc")
        } else if let action = shortcutActions[id.id] {
            smEmit("shortcut", ["action": action])
        } else {
            return OSStatus(eventNotHandledErr)
        }
        return noErr
    }, 1, &spec, nil, &handler)
}

final class EscKey {
    static let shared = EscKey()
    private var hotKey: EventHotKeyRef?

    func arm() {
        guard hotKey == nil else { return }
        installHandler()
        let id = EventHotKeyID(signature: signature, id: escID)
        let status = RegisterEventHotKey(UInt32(kVK_Escape), 0, id, GetApplicationEventTarget(), 0, &hotKey)
        smEmit("esc-armed", ["status": Int(status)]) // diagnostics, like focus-check (0 = armed)
    }

    func disarm() {
        if let k = hotKey { UnregisterEventHotKey(k) }
        hotKey = nil
    }
}

/// Replace every shortcut with `[{"action", "keyCode", "mods"}]` (Carbon codes and masks). Answers
/// `[{"action", "status"}]`: 0 = registered, otherwise macOS's refusal (e.g. -9878: another app has those keys).
/// Caller frees with sm_free.
@_cdecl("sm_set_shortcuts")
public func sm_set_shortcuts(_ json: UnsafePointer<CChar>) -> UnsafeMutablePointer<CChar>? {
    let wanted = (try? JSONSerialization.jsonObject(with: Data(String(cString: json).utf8))) as? [[String: Any]] ?? []
    let work: () -> [[String: Any]] = {
        shortcutRefs.forEach { UnregisterEventHotKey($0) }
        shortcutRefs = []
        shortcutActions = [:]
        guard !wanted.isEmpty else { return [] }
        installHandler()
        var out: [[String: Any]] = []
        for (i, w) in wanted.enumerated() {
            guard let action = w["action"] as? String, let code = w["keyCode"] as? Int, let mods = w["mods"] as? Int
            else { continue }
            let id = firstShortcutID + UInt32(i)
            var ref: EventHotKeyRef?
            let status = RegisterEventHotKey(UInt32(code), UInt32(mods), EventHotKeyID(signature: signature, id: id),
                                             GetApplicationEventTarget(), 0, &ref)
            if status == noErr, let ref {
                shortcutRefs.append(ref)
                shortcutActions[id] = action
            }
            out.append(["action": action, "status": Int(status)])
        }
        return out
    }
    let result = Thread.isMainThread ? work() : DispatchQueue.main.sync(execute: work)
    let data = (try? JSONSerialization.data(withJSONObject: result)) ?? Data("[]".utf8)
    return strdup(String(decoding: data, as: UTF8.self))
}
