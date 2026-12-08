import CoreMediaIO
import Foundation

/// SMP-2: camera in use, from CoreMediaIO's "is running somewhere" per video device (any app, no permission;
/// which app isn't known). Listeners, no polling.
final class CameraMonitor {
    static let shared = CameraMonitor()
    private let queue = DispatchQueue(label: "local.sustau.camera")
    private var watched = Set<CMIOObjectID>()
    private var last = ""
    private let system = CMIOObjectID(kCMIOObjectSystemObject)

    private func address(_ sel: Int) -> CMIOObjectPropertyAddress {
        CMIOObjectPropertyAddress(mSelector: CMIOObjectPropertySelector(sel),
                                  mScope: CMIOObjectPropertyScope(kCMIOObjectPropertyScopeGlobal),
                                  mElement: CMIOObjectPropertyElement(kCMIOObjectPropertyElementMain))
    }

    private func devices() -> [CMIOObjectID] {
        var addr = address(kCMIOHardwarePropertyDevices)
        var size: UInt32 = 0
        guard CMIOObjectGetPropertyDataSize(system, &addr, 0, nil, &size) == noErr, size > 0 else { return [] }
        var out = [CMIOObjectID](repeating: 0, count: Int(size) / MemoryLayout<CMIOObjectID>.size)
        var used: UInt32 = 0
        guard CMIOObjectGetPropertyData(system, &addr, 0, nil, size, &used, &out) == noErr else { return [] }
        return out
    }

    private func running(_ dev: CMIOObjectID) -> Bool {
        var addr = address(kCMIODevicePropertyDeviceIsRunningSomewhere)
        var v: UInt32 = 0
        var used: UInt32 = 0
        return CMIOObjectGetPropertyData(dev, &addr, 0, nil, UInt32(MemoryLayout<UInt32>.size), &used, &v) == noErr && v != 0
    }

    private func name(_ dev: CMIOObjectID) -> String? {
        var addr = address(kCMIOObjectPropertyName)
        var ref: Unmanaged<CFString>?
        var used: UInt32 = 0
        let size = UInt32(MemoryLayout<Unmanaged<CFString>?>.size)
        guard CMIOObjectGetPropertyData(dev, &addr, 0, nil, size, &used, &ref) == noErr, let r = ref else { return nil }
        return r.takeRetainedValue() as String
    }

    func start() {
        queue.async {
            var addr = self.address(kCMIOHardwarePropertyDevices)
            CMIOObjectAddPropertyListenerBlock(self.system, &addr, self.queue) { _, _ in self.rescan() }
            self.rescan()
        }
    }

    private func rescan() {
        for dev in devices() where !watched.contains(dev) {
            var addr = address(kCMIODevicePropertyDeviceIsRunningSomewhere)
            CMIOObjectAddPropertyListenerBlock(dev, &addr, queue) { _, _ in self.evaluate() }
            watched.insert(dev)
        }
        evaluate()
    }

    private func evaluate() {
        let on = devices().filter(running)
        let payload: [String: Any] = ["active": !on.isEmpty, "devices": on.compactMap(name)]
        let key = "\(payload)"
        if key != last { last = key; smEmit("camera", payload) }
    }
}

