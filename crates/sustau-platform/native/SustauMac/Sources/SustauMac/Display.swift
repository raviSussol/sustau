import AppKit

/// ACC-3/4/5: macOS's display options (Reduce Transparency, Increase Contrast, Reduce Motion), read here and nowhere
/// else (specs/design/native-macos.md). Rust is told at start and on every change (`display-options`) and forwards
/// them to the web views; the native surfaces restyle themselves through `onChange`.
///
/// `SUSTAU_DISPLAY=rt,ic,rm` turns options on for one run, for testing without changing System Settings (they're
/// system-wide).
final class Display {
    static let shared = Display()
    private let forced: Set<String> = Set(
        (ProcessInfo.processInfo.environment["SUSTAU_DISPLAY"] ?? "").split(separator: ",")
            .map { $0.trimmingCharacters(in: .whitespaces) })
    private var started = false
    private var last: [Bool] = []
    /// Called on the main thread after an option changed (the surfaces restyle).
    var onChange: (() -> Void)?

    var reduceTransparency: Bool {
        forced.contains("rt") || NSWorkspace.shared.accessibilityDisplayShouldReduceTransparency
    }
    var increaseContrast: Bool {
        forced.contains("ic") || NSWorkspace.shared.accessibilityDisplayShouldIncreaseContrast
    }
    var reduceMotion: Bool {
        forced.contains("rm") || NSWorkspace.shared.accessibilityDisplayShouldReduceMotion
    }

    /// Report the options now, and again whenever one changes (ACC-4 AC2).
    func start() {
        onMain {
            guard !self.started else { return }
            self.started = true
            NSWorkspace.shared.notificationCenter.addObserver(
                forName: NSWorkspace.accessibilityDisplayOptionsDidChangeNotification, object: nil, queue: .main
            ) { _ in Display.shared.report() }
            self.report()
        }
    }

    private func report() {
        let now = [reduceTransparency, increaseContrast, reduceMotion]
        guard now != last else { return }
        let first = last.isEmpty
        last = now
        smEmit("display-options", ["reduceTransparency": now[0], "increaseContrast": now[1], "reduceMotion": now[2]])
        if !first { onChange?() }
    }
}

/// ACC-1: have VoiceOver say `text` now, without moving focus. sustau never activates, so a live region in a web
/// view isn't reliably read; an announcement posted for the app is. Without VoiceOver it does nothing.
@_cdecl("sm_announce")
public func sm_announce(_ text: UnsafePointer<CChar>) {
    let s = String(cString: text)
    onMain {
        NSAccessibility.post(element: NSApp as Any, notification: .announcementRequested,
                             userInfo: [.announcement: s, .priority: NSAccessibilityPriorityLevel.high.rawValue])
    }
}
