import Foundation
import IOKit.ps

/// BRK-13: the power source, for the battery on the break screen (the break screen hides the menu bar). Watched only
/// while Rust asks (a break screen is up): macOS calls back when something changes, nothing is polled, and no
/// permission is needed. Swift reports what macOS says (`power`); Rust decides what shows (`sustau_core::battery`).
///
/// `SUSTAU_POWER=64,battery` (or `18,battery`, `64,charging`, `100,ac`, `none`) reports those values instead, for
/// testing without a charger or on a Mac without a battery.
final class Power {
    static let shared = Power()
    private let forced = ProcessInfo.processInfo.environment["SUSTAU_POWER"]
    private var source: CFRunLoopSource?
    private var last: [String: AnyHashable]?

    /// Start (report now, then on every change) or stop watching. Main thread.
    func watch(_ on: Bool) {
        if on {
            last = nil
            if source == nil && forced == nil,
               let s = IOPSNotificationCreateRunLoopSource({ _ in Power.shared.report() }, nil)?.takeRetainedValue() {
                CFRunLoopAddSource(CFRunLoopGetMain(), s, .defaultMode)
                source = s
            }
            report()
        } else if let s = source {
            CFRunLoopRemoveSource(CFRunLoopGetMain(), s, .defaultMode)
            CFRunLoopSourceInvalidate(s)
            source = nil
        }
    }

    /// Tell Rust, only if something changed since the last report (macOS also calls when only its time estimate
    /// moved).
    private func report() {
        let now = forced.map(Power.parse) ?? Power.read()
        guard now != last else { return }
        last = now
        smEmit("power", now)
    }

    /// What macOS says now: the internal battery's level and whether it's charging, and what powers the Mac.
    private static func read() -> [String: AnyHashable] {
        var out: [String: AnyHashable] = ["percent": 0, "charging": false, "onBattery": false, "hasBattery": false]
        guard let blob = IOPSCopyPowerSourcesInfo()?.takeRetainedValue(),
              let list = IOPSCopyPowerSourcesList(blob)?.takeRetainedValue() as? [CFTypeRef] else { return out }
        let providing = IOPSGetProvidingPowerSourceType(blob)?.takeUnretainedValue() as String?
        for ps in list {
            guard let d = IOPSGetPowerSourceDescription(blob, ps)?.takeUnretainedValue() as? [String: Any],
                  d[kIOPSTypeKey] as? String == kIOPSInternalBatteryType,
                  d[kIOPSIsPresentKey] as? Bool ?? true else { continue }
            let current = d[kIOPSCurrentCapacityKey] as? Int ?? 0
            let max = d[kIOPSMaxCapacityKey] as? Int ?? 100
            out["percent"] = max > 0 ? Int((Double(current) * 100 / Double(max)).rounded()) : 0
            out["charging"] = d[kIOPSIsChargingKey] as? Bool ?? false
            out["onBattery"] = providing == kIOPSBatteryPowerValue
            out["hasBattery"] = true
            break
        }
        return out
    }

    /// `SUSTAU_POWER`: `<percent>,battery|charging|ac`, or `none`.
    private static func parse(_ text: String) -> [String: AnyHashable] {
        let parts = text.split(separator: ",").map { $0.trimmingCharacters(in: .whitespaces) }
        let percent = Int(parts.first ?? "") ?? 0
        let how = parts.count > 1 ? parts[1] : "none"
        return ["percent": percent, "charging": how == "charging", "onBattery": how == "battery",
                "hasBattery": how != "none" && parts.first != "none"]
    }
}

@_cdecl("sm_watch_power")
public func sm_watch_power(_ on: Bool) {
    onMain { Power.shared.watch(on) }
}
