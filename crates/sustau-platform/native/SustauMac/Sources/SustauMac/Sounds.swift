import AppKit
import AVFoundation
import UniformTypeIdentifiers

// SND-8: your own sounds. The picker, and the one-time measure sustau takes of a file when you choose it
// (its length, and its loudness the same way sustau-core measures its own sounds: the loudest 400 ms of
// 100 ms blocks as RMS, and the peak). Playing goes through sm_play_sound like every other sound.

/// Ask for a sound file. Returns its path (a string the caller frees with sm_free), or nil if cancelled. `words`:
/// `{"title", "prompt", "message"}`, in the language in use (APP-11).
@_cdecl("sm_choose_sound")
public func sm_choose_sound(_ words: UnsafePointer<CChar>) -> UnsafeMutablePointer<CChar>? {
    let w = smWords(words)
    let ask: () -> String? = {
        let panel = NSOpenPanel()
        panel.title = w["title"] ?? ""
        panel.prompt = w["prompt"] ?? ""
        panel.message = w["message"] ?? ""
        panel.allowedContentTypes = [.audio]
        panel.allowsMultipleSelection = false
        panel.canChooseDirectories = false
        NSApp.activate(ignoringOtherApps: true)
        return panel.runModal() == .OK ? panel.url?.path : nil
    }
    let path = Thread.isMainThread ? ask() : DispatchQueue.main.sync(execute: ask)
    return path.flatMap { strdup($0) }
}

/// Measure a sound file: `{"ms":…, "loudDb":…, "peakDb":…}`, or `{"error": "no-sound" | "unplayable"}` (Rust puts
/// it into words).
/// Reads at most ~11 s (longer files are refused by the caller anyway). Caller frees with sm_free.
@_cdecl("sm_probe_sound")
public func sm_probe_sound(_ path: UnsafePointer<CChar>) -> UnsafeMutablePointer<CChar>? {
    let url = URL(fileURLWithPath: String(cString: path))
    var out: [String: Any]
    do {
        out = try probe(url)
    } catch {
        out = ["error": "unplayable"]
    }
    let data = (try? JSONSerialization.data(withJSONObject: out)) ?? Data("{}".utf8)
    return strdup(String(decoding: data, as: UTF8.self))
}

@_cdecl("sm_free")
public func sm_free(_ p: UnsafeMutablePointer<CChar>?) { free(p) }

private func probe(_ url: URL) throws -> [String: Any] {
    let file = try AVAudioFile(forReading: url)
    let format = file.processingFormat
    let rate = format.sampleRate
    guard rate > 0, file.length > 0 else { return ["error": "no-sound"] }
    let ms = Double(file.length) / rate * 1000
    let block = AVAudioFrameCount(max(1, (rate / 10).rounded()))
    guard let buf = AVAudioPCMBuffer(pcmFormat: format, frameCapacity: block) else {
        return ["error": "unplayable"]
    }
    let channels = Int(format.channelCount)
    var squares: [Double] = []
    var peak: Float = 0
    let limit = AVAudioFramePosition(rate * 11)
    while file.framePosition < min(file.length, limit) {
        try file.read(into: buf, frameCount: block)
        let n = Int(buf.frameLength)
        guard n > 0, let data = buf.floatChannelData else { break }
        var sum = 0.0
        for c in 0..<channels {
            let ch = data[c]
            for i in 0..<n {
                let v = ch[i]
                sum += Double(v * v)
                peak = max(peak, abs(v))
            }
        }
        squares.append(sum / Double(n * max(1, channels)))
    }
    let loud: Double
    if squares.count <= 4 {
        loud = squares.reduce(0, +) / Double(max(1, squares.count))
    } else {
        loud = (0...(squares.count - 4)).map { squares[$0..<$0 + 4].reduce(0, +) / 4 }.max() ?? 0
    }
    let db = { (x: Double) in 10 * log10(max(x, 1e-12)) }
    return ["ms": Int(ms.rounded()), "loudDb": db(loud), "peakDb": db(Double(peak) * Double(peak))]
}
