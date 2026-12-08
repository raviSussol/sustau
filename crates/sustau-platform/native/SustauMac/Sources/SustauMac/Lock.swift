import AppKit
import Darwin

// "Lock screen" from the break screen.
// 1st choice: SACLockScreenImmediate from the private login.framework — resolved at
//             runtime with dlsym, so a future macOS that drops it just falls through.
// Fallback:   `pmset displaysleepnow` (public) — locks only if System Settings › Lock Screen requires a
//             password immediately after the display turns off.
private typealias SACLockFn = @convention(c) () -> Int32

private let sacLock: SACLockFn? = {
    guard let handle = dlopen("/System/Library/PrivateFrameworks/login.framework/Versions/Current/login", RTLD_LAZY),
          let sym = dlsym(handle, "SACLockScreenImmediate") else { return nil }
    return unsafeBitCast(sym, to: SACLockFn.self)
}()

@_cdecl("sm_lock_capability")
public func sm_lock_capability() {
    smEmit("lock-capability", ["immediate": sacLock != nil, "fallback": "pmset displaysleepnow"])
}

@_cdecl("sm_lock_screen")
public func sm_lock_screen() {
    onMain {
        if let lock = sacLock {
            let rc = lock()
            smEmit("locked", ["method": "SACLockScreenImmediate", "rc": Int(rc)])
            return
        }
        let p = Process()
        p.executableURL = URL(fileURLWithPath: "/usr/bin/pmset")
        p.arguments = ["displaysleepnow"]
        do {
            try p.run()
            smEmit("locked", ["method": "pmset displaysleepnow"])
        } catch {
            smEmit("locked", ["method": "none", "error": "\(error)"])
        }
    }
}
