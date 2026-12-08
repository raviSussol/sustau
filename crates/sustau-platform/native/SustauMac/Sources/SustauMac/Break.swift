import AppKit
import IOKit.pwr_mgt

// Break-time helpers: keep the display awake (BRK-8) and play sustau's own sounds (BRK-7).

/// BRK-8: one "prevent display sleep" power assertion while a break that wants it is on screen.
/// The system drops it if the process exits, so a crash can't leave the Mac awake.
private var awakeAssertion: IOPMAssertionID = 0

@_cdecl("sm_keep_awake")
public func sm_keep_awake(_ on: Bool) {
    onMain {
        if on && awakeAssertion == 0 {
            var id: IOPMAssertionID = 0
            let rc = IOPMAssertionCreateWithName(kIOPMAssertionTypePreventUserIdleDisplaySleep as CFString,
                                                 IOPMAssertionLevel(kIOPMAssertionLevelOn),
                                                 "sustau break in progress" as CFString, &id)
            if rc == kIOReturnSuccess { awakeAssertion = id }
            smEmit("keep-awake", ["on": true, "ok": rc == kIOReturnSuccess])
        } else if !on && awakeAssertion != 0 {
            IOPMAssertionRelease(awakeAssertion)
            awakeAssertion = 0
            smEmit("keep-awake", ["on": false, "ok": true])
        }
    }
}

/// Sounds that are still playing (NSSound stops if it's released).
private var playing: [NSSound] = []

/// Play a WAV file held in memory (synthesised by sustau-core) at `volume` 0…1. The bytes are copied
/// before this returns.
@_cdecl("sm_play_sound")
public func sm_play_sound(_ bytes: UnsafePointer<UInt8>, _ len: Int, _ volume: Double) {
    let data = Data(bytes: bytes, count: max(0, len))
    onMain {
        playing.removeAll { !$0.isPlaying }
        guard let sound = NSSound(data: data) else {
            smEmit("sound", ["ok": false])
            return
        }
        sound.volume = Float(min(1, max(0, volume)))
        playing.append(sound)
        smEmit("sound", ["ok": sound.play(), "secs": sound.duration])
    }
}
