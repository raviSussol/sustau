import CoreAudio
import Foundation

/// SMP-1, microphone in use: CoreAudio "is running somewhere" per input device, plus per-app attribution from
/// the process objects (macOS 14.2+), each with its own listener so a second app joining a running device is
/// noticed. A device with a microphone and a speaker in one also runs while it only plays; `apps_known` lets Rust
/// tell that from a recording. Each running device says whether it's virtual (or an aggregate). No permission needed.
/// The on/off delays, exclusions and the ignore-virtual setting are applied in Rust (`sustau_core::smart`).
final class MicMonitor {
    static let shared = MicMonitor()
    private let queue = DispatchQueue(label: "local.sustau.mic")
    private var watched = Set<AudioObjectID>()
    private var watchedProcs = Set<AudioObjectID>()
    private var last = ""
    private let system = AudioObjectID(kAudioObjectSystemObject)

    private func address(_ sel: AudioObjectPropertySelector, _ scope: AudioObjectPropertyScope = kAudioObjectPropertyScopeGlobal) -> AudioObjectPropertyAddress {
        AudioObjectPropertyAddress(mSelector: sel, mScope: scope, mElement: kAudioObjectPropertyElementMain)
    }

    private func ids(_ obj: AudioObjectID, _ sel: AudioObjectPropertySelector) -> [AudioObjectID] {
        var addr = address(sel)
        var size: UInt32 = 0
        guard AudioObjectGetPropertyDataSize(obj, &addr, 0, nil, &size) == noErr, size > 0 else { return [] }
        var out = [AudioObjectID](repeating: 0, count: Int(size) / MemoryLayout<AudioObjectID>.size)
        guard AudioObjectGetPropertyData(obj, &addr, 0, nil, &size, &out) == noErr else { return [] }
        return out
    }

    private func u32(_ obj: AudioObjectID, _ sel: AudioObjectPropertySelector) -> UInt32 {
        var addr = address(sel)
        var v: UInt32 = 0
        var size = UInt32(MemoryLayout<UInt32>.size)
        return AudioObjectGetPropertyData(obj, &addr, 0, nil, &size, &v) == noErr ? v : 0
    }

    private func str(_ obj: AudioObjectID, _ sel: AudioObjectPropertySelector) -> String? {
        var addr = address(sel)
        var ref: Unmanaged<CFString>?
        var size = UInt32(MemoryLayout<Unmanaged<CFString>?>.size)
        guard AudioObjectGetPropertyData(obj, &addr, 0, nil, &size, &ref) == noErr, let r = ref else { return nil }
        return r.takeRetainedValue() as String
    }

    private func hasInput(_ dev: AudioObjectID) -> Bool {
        var addr = address(kAudioDevicePropertyStreams, kAudioObjectPropertyScopeInput)
        var size: UInt32 = 0
        return AudioObjectGetPropertyDataSize(dev, &addr, 0, nil, &size) == noErr && size > 0
    }

    func start() {
        queue.async {
            var devAddr = self.address(kAudioHardwarePropertyDevices)
            AudioObjectAddPropertyListenerBlock(self.system, &devAddr, self.queue) { _, _ in self.rescan() }
            var procAddr = self.address(kAudioHardwarePropertyProcessObjectList)
            AudioObjectAddPropertyListenerBlock(self.system, &procAddr, self.queue) { _, _ in self.rescan() }
            self.rescan()
        }
    }

    private func rescan() {
        for dev in ids(system, kAudioHardwarePropertyDevices) where hasInput(dev) && !watched.contains(dev) {
            var addr = address(kAudioDevicePropertyDeviceIsRunningSomewhere)
            AudioObjectAddPropertyListenerBlock(dev, &addr, queue) { _, _ in self.evaluate() }
            watched.insert(dev)
        }
        let procs = Set(ids(system, kAudioHardwarePropertyProcessObjectList))
        for p in procs.subtracting(watchedProcs) {
            var addr = address(kAudioProcessPropertyIsRunningInput)
            AudioObjectAddPropertyListenerBlock(p, &addr, queue) { _, _ in self.evaluate() }
        }
        watchedProcs = procs // a process gone takes its listener with it; a reused ID gets a new one
        evaluate()
    }

    /// Virtual devices (BlackHole, Loopback, a meeting app's own) and aggregates can stay running without a call.
    private func isVirtual(_ dev: AudioObjectID) -> Bool {
        let t = u32(dev, kAudioDevicePropertyTransportType)
        return t == kAudioDeviceTransportTypeVirtual || t == kAudioDeviceTransportTypeAggregate
            || t == kAudioDeviceTransportTypeAutoAggregate
    }

    private func evaluate() {
        let inputs = ids(system, kAudioHardwarePropertyDevices).filter(hasInput)
        let running = inputs.filter { u32($0, kAudioDevicePropertyDeviceIsRunningSomewhere) != 0 }
        let me = ProcessInfo.processInfo.processIdentifier
        var apps: [[String: String]] = [], daemons: [[String: String]] = []
        // sustau is itself an audio client, so where macOS has the list (14.2+) it's never empty
        let procs = ids(system, kAudioHardwarePropertyProcessObjectList)
        for p in procs where u32(p, kAudioProcessPropertyIsRunningInput) != 0 {
            let pid = Int32(bitPattern: u32(p, kAudioProcessPropertyPID))
            if pid == me { continue }
            let bundle = str(p, kAudioProcessPropertyBundleID)
            let ref = AppNames.ref(pid: pid) ?? ["id": bundle ?? "pid \(pid)", "name": bundle ?? "pid \(pid)"]
            // macOS's own helpers (corespeechd joins whenever an app records) aren't the app in the call
            let path = AppNames.executablePath(pid) ?? ""
            let daemon = AppNames.outermostApp(path) == nil && (path.hasPrefix("/System/") || path.hasPrefix("/usr/"))
            if daemon { if !daemons.contains(ref) { daemons.append(ref) } } else if !apps.contains(ref) { apps.append(ref) }
        }
        apps.sort { ($0["id"] ?? "") < ($1["id"] ?? "") }
        daemons.sort { ($0["id"] ?? "") < ($1["id"] ?? "") }
        let payload: [String: Any] = [
            "active": !running.isEmpty,
            "devices": running.map { ["name": str($0, kAudioObjectPropertyName) ?? "?", "virtual": isVirtual($0)] },
            "all_inputs": inputs.compactMap { str($0, kAudioObjectPropertyName) },
            "apps": apps,
            "daemons": daemons,
            "apps_known": !procs.isEmpty,
        ]
        let key = "\(payload)"
        if key != last { last = key; smEmit("mic", payload) }
    }
}
