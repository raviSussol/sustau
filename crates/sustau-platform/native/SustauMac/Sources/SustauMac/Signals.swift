import AppKit
import CoreGraphics

/// Permission-free activity signals (specs/design/native-macos.md): sleep/wake, screen lock, screensaver, display sleep and
/// display changes are pushed as `session` / `displays-changed` events; idle time and the monotonic clock
/// are pulled by Rust on every tick.
final class Signals {
    static let shared = Signals()
    private var started = false

    func start() {
        onMain {
            guard !self.started else { return }
            self.started = true
            let ws = NSWorkspace.shared.notificationCenter
            let session: [(NSNotification.Name, String)] = [
                (NSWorkspace.willSleepNotification, "sleep"),
                (NSWorkspace.didWakeNotification, "wake"),
                (NSWorkspace.screensDidSleepNotification, "display-sleep"),
                (NSWorkspace.screensDidWakeNotification, "display-wake"),
                (NSWorkspace.sessionDidResignActiveNotification, "switch-out"),
                (NSWorkspace.sessionDidBecomeActiveNotification, "switch-in"),
            ]
            for (name, what) in session {
                ws.addObserver(forName: name, object: nil, queue: .main) { _ in smEmit("session", ["what": what]) }
            }
            let dist = DistributedNotificationCenter.default()
            let distributed: [(String, String)] = [
                ("com.apple.screenIsLocked", "lock"),
                ("com.apple.screenIsUnlocked", "unlock"),
                ("com.apple.screensaver.didstart", "screensaver-start"),
                ("com.apple.screensaver.didstop", "screensaver-stop"),
            ]
            for (name, what) in distributed {
                dist.addObserver(forName: NSNotification.Name(name), object: nil, queue: .main) { _ in
                    smEmit("session", ["what": what])
                }
            }
            NotificationCenter.default.addObserver(
                forName: NSApplication.didChangeScreenParametersNotification, object: nil, queue: .main
            ) { _ in smEmit("displays-changed", ["count": NSScreen.screens.count]) }
        }
    }
}

@_cdecl("sm_start_signals")
public func sm_start_signals() {
    Signals.shared.start()
    onMain { Display.shared.onChange = { Surfaces.shared.restyle() } }
    Display.shared.start()
}

/// Milliseconds since the last keyboard, mouse or trackpad input (any app). No permission needed.
@_cdecl("sm_idle_ms")
public func sm_idle_ms() -> Int64 {
    let anyInput = CGEventType(rawValue: ~0)!
    let secs = CGEventSource.secondsSinceLastEventType(.combinedSessionState, eventType: anyInput)
    return secs.isFinite ? Int64(secs * 1000) : 0
}

/// A monotonic clock that keeps counting while the Mac sleeps (`mach_continuous_time`), in ms.
@_cdecl("sm_mono_ms")
public func sm_mono_ms() -> Int64 {
    Int64(clock_gettime_nsec_np(CLOCK_MONOTONIC_RAW) / 1_000_000)
}
