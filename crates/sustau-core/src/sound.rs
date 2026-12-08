//! sustau's own sounds (BRK-7, SND), synthesised here, so no recorded or third-party audio ships.
//!
//! **One family per theme** (SND-1/2). Every cue is a short phrase in D major, played by the theme's
//! instrument, and each has a role in the sequence around a break:
//!
//! | Cue | Role | Notes |
//! |---|---|---|
//! | [`Cue::HeadsUp`] | the question: a break is coming | A4 → E5, an open fifth on the dominant |
//! | [`Cue::Step`] | the last seconds, one per second | climbing F♯4 G4 A4 B4 C♯5: the last step is the leading note |
//! | [`Cue::Start`] / [`Cue::StartLong`] | the arrival | the steps resolve on D; the long one comes from G first (IV → I) |
//! | [`Cue::End`] | settling back | a falling D arpeggio, lower and softer |
//! | [`Cue::Ready`] | your break is ready (NOT-8) | a rising D triad, an invitation |
//! | [`Cue::Welcome`] | back from away: start fresh? | an open A–E fifth with B, unresolved, swelling in softly |
//! | [`Cue::Fresh`] / [`Cue::KeepGoing`] | the two answers | the same D–A–E chord: one strike / a small lift |
//! | [`Cue::TimesUp`] | Wait for Done reached the end | two soft notes, D5 and A5 |
//!
//! **Level and space** (SND-4): break sounds (the steps, start, end) are centred with a little room;
//! alerts are softer and wider (spread notes, more room). Every cue is normalised to its place on a fixed
//! ladder (the start is the loudest), so the sequence rises into the break and relaxes out of it. Each
//! sound fades to silence on its own, so the next one can start while it still rings (SND-2).
//!
//! Output is a stereo 16-bit PCM WAV in memory; the platform layer plays it at the user's volume for the
//! cue's [`Bus`].
//!
//! **Your own themes** (SND-8): a theme of yours plays your file for each moment it has one ([`custom`]), and
//! its built-in gap filler for the rest. A file plays on the moment's bus, and unless you turn matching off,
//! at the built-in theme's level for that moment ([`gain`]): its loudest 400 ms is brought to the theme cue's
//! loudest 400 ms ([`loudness`]), never clipping.

use crate::settings::{CustomSound, Settings, Sound};

pub const RATE: u32 = 44_100;
const SR: f64 = RATE as f64;

/// A moment that has a sound (SND-3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Cue {
    HeadsUp,
    /// One of the last seconds before a break: `Step(n)` with n seconds to go (1–5).
    Step(u8),
    Start,
    /// The start of a long break, or of one of your breaks at least that long.
    StartLong,
    End,
    Ready,
    Welcome,
    Fresh,
    KeepGoing,
    TimesUp,
    /// CHK-6: a check-in appears: Blink (two light blinks of a note), Posture (rising, like sitting
    /// up), one of your own (a gentle pair) …
    Blink,
    Posture,
    Nudge,
    /// … and a held one is ticked off (it resolves home).
    Ticked,
}

/// Which volume a cue plays at (SND-4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bus {
    /// Last seconds, start, end: `volume`.
    Break,
    /// Heads-up, ready, welcome back and its answers, time's up: `alertVolume`.
    Alert,
    /// Check-ins: `checkInVolume`.
    CheckIn,
}

impl Cue {
    pub fn bus(self) -> Bus {
        match self {
            Cue::Step(_) | Cue::Start | Cue::StartLong | Cue::End => Bus::Break,
            Cue::Blink | Cue::Posture | Cue::Nudge | Cue::Ticked => Bus::CheckIn,
            _ => Bus::Alert,
        }
    }

    /// The cue for a preview id (`gallery:sound:<id>`, the Sounds page's ▶): `step` is the last step.
    pub fn from_id(id: &str) -> Option<Cue> {
        Some(match id {
            "heads-up" => Cue::HeadsUp,
            "step" => Cue::Step(1),
            "start" => Cue::Start,
            "start-long" => Cue::StartLong,
            "end" => Cue::End,
            "ready" => Cue::Ready,
            "welcome" => Cue::Welcome,
            "fresh" => Cue::Fresh,
            "keep-going" => Cue::KeepGoing,
            "times-up" => Cue::TimesUp,
            "blink" => Cue::Blink,
            "posture" => Cue::Posture,
            "nudge" => Cue::Nudge,
            "ticked" => Cue::Ticked,
            _ => return None,
        })
    }

    /// SND-3: a theme is on (yours, or a built-in one but None) and this moment's switch is on (the answers go
    /// with *Welcome back*).
    pub fn wanted(self, s: &Settings) -> bool {
        s.sounds_on()
            && match self {
                Cue::HeadsUp => s.sound_heads_up,
                Cue::Step(_) => s.sound_countdown,
                Cue::Start | Cue::StartLong => s.sound_start,
                Cue::End => s.sound_end,
                Cue::Ready => s.sound_ready,
                Cue::Welcome | Cue::Fresh | Cue::KeepGoing => s.sound_welcome,
                Cue::TimesUp => s.sound_overtime,
                // each check-in has its own switch (the scheduler asks it)
                Cue::Blink | Cue::Posture | Cue::Nudge | Cue::Ticked => s.check_ins_on,
            }
    }

    /// SND-8: the moments whose file plays for this cue, first choice first: `start-long` falls back to `start`,
    /// `fresh` / `keep-going` to `welcome`; every check-in of your own is `nudge`.
    pub fn slots(self) -> &'static [&'static str] {
        match self {
            Cue::HeadsUp => &["heads-up"],
            Cue::Step(_) => &["step"],
            Cue::Start => &["start"],
            Cue::StartLong => &["start-long", "start"],
            Cue::End => &["end"],
            Cue::Ready => &["ready"],
            Cue::Welcome => &["welcome"],
            Cue::Fresh => &["fresh", "welcome"],
            Cue::KeepGoing => &["keep-going", "welcome"],
            Cue::TimesUp => &["times-up"],
            Cue::Blink => &["blink"],
            Cue::Posture => &["posture"],
            Cue::Nudge => &["nudge"],
            Cue::Ticked => &["ticked"],
        }
    }

    /// SND-4: its bus's volume, 0–1.
    pub fn volume(self, s: &Settings) -> f64 {
        f64::from(match self.bus() {
            Bus::Break => s.volume,
            Bus::Alert => s.alert_volume,
            Bus::CheckIn => s.check_in_volume,
        }) / 100.0
    }
}

/// SND-8: your file for this cue in the theme of yours in use, if it has one.
pub fn custom(s: &Settings, cue: Cue) -> Option<&CustomSound> {
    let theme = s.own_theme()?;
    cue.slots().iter().find_map(|slot| theme.sounds.get(*slot))
}

/// SND-8: how loud a sound is: (its loudest 400 ms as RMS, its peak), both dBFS. Measured in 100 ms
/// blocks, so a file's measure (taken by the platform when you choose it) and a theme cue's agree.
pub fn loudness(samples: &[[f32; 2]]) -> (f64, f64) {
    let block = (SR / 10.0) as usize;
    let sq: Vec<f64> = samples
        .chunks(block)
        .map(|b| b.iter().map(|v| f64::from(v[0] * v[0] + v[1] * v[1]) / 2.0).sum::<f64>() / b.len() as f64)
        .collect();
    let loud = if sq.len() <= 4 {
        sq.iter().sum::<f64>() / sq.len().max(1) as f64
    } else {
        sq.windows(4).map(|w| w.iter().sum::<f64>() / 4.0).fold(0.0, f64::max)
    };
    let peak = samples.iter().fold(0f32, |m, v| m.max(v[0].abs()).max(v[1].abs()));
    let db = |x: f64| 10.0 * x.max(1e-12).log10();
    (db(loud), db(f64::from(peak) * f64::from(peak)))
}

/// SND-8: the gain a sound of your own plays at for `cue` (times the bus's volume). Matched, it's as loud as
/// the theme's sound for the moment (Chime's when the theme is None), from −30 to +6 dB and never past
/// −1 dBFS; as-is, 1.
pub fn gain(theme: Sound, cue: Cue, c: &CustomSound) -> f64 {
    target_db(theme, cue).map_or(1.0, |target| gain_to(target, c))
}

/// SND-8: how loud the theme's sound for `cue` is (Chime's when the theme is None): what [`gain`] matches.
pub fn target_db(theme: Sound, cue: Cue) -> Option<f64> {
    let theme = if theme == Sound::None { Sound::Chime } else { theme };
    samples(theme, cue).map(|x| loudness(&x).0)
}

/// [`gain`], given the loudness to match.
pub fn gain_to(target_db: f64, c: &CustomSound) -> f64 {
    if !c.matched {
        return 1.0;
    }
    let db = (target_db - c.loud_db).min(-1.0 - c.peak_db).clamp(-30.0, 6.0);
    10f64.powf(db / 20.0)
}

/// SND-5: the whole sequence as one sound (a theme card's Play): heads-up, the last three seconds, the
/// start, the end, each at its bus's volume. Timing as in a real break, shortened. `None` for None.
pub fn tour(theme: Sound, s: &Settings) -> Option<Vec<u8>> {
    let at = |cue: Cue| cue.volume(s) as f32;
    let parts = [
        (0.0, Cue::HeadsUp),
        (2.4, Cue::Step(3)),
        (3.4, Cue::Step(2)),
        (4.4, Cue::Step(1)),
        (5.4, Cue::Start),
        (10.0, Cue::End),
    ];
    let parts: Vec<_> = parts.iter().map(|&(t, c)| (t, c, at(c))).collect();
    sequence(theme, &parts)
}

/// SND-7: where a ticking clock is on screen (the heads-up toast, the last seconds, the break screen, the
/// menu-bar panel). Each has its own switch; the theme None silences them too.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clock {
    HeadsUp,
    Countdown,
    Break,
    Panel,
}

impl Clock {
    pub fn ticks(self, s: &Settings) -> bool {
        s.sounds_on()
            && match self {
                Clock::HeadsUp => s.tick_heads_up,
                Clock::Countdown => s.tick_countdown,
                Clock::Break => s.tick_break,
                Clock::Panel => s.tick_panel,
            }
    }

    /// The Sounds page's ▶ for the ticking (`gallery:sound:tick`): four seconds of it.
    pub fn preview() -> Vec<u8> {
        let (tick, tock) = (tick_samples(false), tick_samples(true));
        let mut out = vec![[0f32; 2]; (4.2 * SR) as usize];
        for k in 0..4 {
            let at = (k as f64 * SR) as usize;
            let src = if k % 2 == 0 { &tick } else { &tock };
            for (slot, v) in out[at..].iter_mut().zip(src) {
                *slot = [slot[0] + v[0], slot[1] + v[1]];
            }
        }
        encode(&out)
    }
}

/// SND-7: the tick of an analog clock, made here like every other sound (no recording): two quick impacts of
/// the escapement, a click of bright noise on each, a small metal body ringing a few modes, and a soft knock of
/// the case under it. `tock` is the other half of the pair, a little lower, softer and the other side of
/// centre, so a run of them goes tick, tock, tick… The same for every theme.
pub fn tick(tock: bool) -> Vec<u8> {
    encode(&tick_samples(tock))
}

fn tick_samples(tock: bool) -> Vec<[f32; 2]> {
    const MODES: [(f64, f64, f64); 4] =
        [(2350.0, 1.0, 0.020), (3730.0, 0.55, 0.012), (5480.0, 0.3, 0.007), (8100.0, 0.15, 0.004)];
    const IMPACTS: [(f64, f64); 2] = [(0.0, 1.0), (0.0065, 0.5)];
    let (pitch, pan, peak) = if tock { (0.88, 0.12, 0.6) } else { (1.0, -0.12, 0.7) };
    let a = (pan + 1.0) * std::f64::consts::FRAC_PI_4;
    let (gl, gr) = (a.cos(), a.sin());
    let mut dry = vec![[0f64; 2]; (0.22 * SR) as usize];
    let mut noise = Noise(if tock { 0x9e37_79b9_7f4a_7c15 } else { 0x2545_f491_4f6c_dd1d });
    let mut bp = BandPass::default();
    for (at, level) in IMPACTS {
        let start = (at * SR) as usize;
        for (i, slot) in dry.iter_mut().enumerate().skip(start) {
            let t = (i - start) as f64 / SR;
            let mut x: f64 = MODES.iter().map(|&(f, l, d)| l * (-t / d).exp() * (tau(f * pitch) * t).sin()).sum();
            x += 0.45 * (-t / 0.016).exp() * (tau(310.0 * pitch) * t).sin();
            if t < 0.006 {
                x += 1.4 * (-t / 0.0015).exp() * bp.run(noise.next(), 4200.0 * pitch, 0.5);
            }
            slot[0] += level * x * gl;
            slot[1] += level * x * gr;
        }
    }
    let mut out = Room::new().process(&dry, 0.12);
    let tail = (0.06 * SR) as usize;
    let n = out.len();
    for (k, slot) in out.iter_mut().skip(n - tail).enumerate() {
        let g = 1.0 - k as f64 / tail as f64;
        *slot = [slot[0] * g, slot[1] * g];
    }
    let top = out.iter().fold(0f64, |m, v| m.max(v[0].abs()).max(v[1].abs())).max(1e-9);
    out.iter().map(|v| [(v[0] / top * peak) as f32, (v[1] / top * peak) as f32]).collect()
}

// D major, equal temperament (A4 = 440 Hz)
const D3: f64 = 146.83;
const G3: f64 = 196.00;
const A3: f64 = 220.00;
const D4: f64 = 293.66;
const E4: f64 = 329.63;
const FS4: f64 = 369.99;
const G4: f64 = 392.00;
const A4: f64 = 440.00;
const B4: f64 = 493.88;
const CS5: f64 = 554.37;
const D5: f64 = 587.33;
const E5: f64 = 659.26;
const FS5: f64 = 739.99;
const A5: f64 = 880.00;

/// The last seconds climb to the start: `STEPS[n - 1]` is the note with n seconds to go. One second
/// before the break is C♯5, a semitone under the D the start resolves on.
pub const STEPS: [f64; 5] = [CS5, B4, A4, G4, FS4];
/// The start's key note (an octave above its root).
pub const HOME: f64 = D5;

/// One sine partial of an instrument: frequency ratio to the note, level, decay time constant (s), and
/// the detune (Hz) of a twin that makes it beat as it fades (0 = no twin).
struct Partial {
    ratio: f64,
    level: f64,
    decay: f64,
    beat: f64,
}

/// A theme's instrument.
struct Voice {
    partials: &'static [Partial],
    /// Mallet softness: raised-cosine attack (s).
    attack: f64,
    /// The bold themes' extras (all 0 for the gentle ones):
    /// a bright noise strike at each note (mallet or pick), relative to the note …
    click: f64,
    /// … soft saturation, which thickens the tone and lifts its overtones (0–1) …
    drive: f64,
    /// … air that moves with the break: the last step rises into the start, the start lands, the end falls away …
    whoosh: f64,
    /// … and alerts and steps closer to the break sounds (dB up the ladder).
    lift_db: f64,
}

const GENTLE: Voice = Voice { partials: &[], attack: 0.0, click: 0.0, drive: 0.0, whoosh: 0.0, lift_db: 0.0 };

const CHIME: Voice = Voice {
    partials: &[
        Partial { ratio: 1.0, level: 1.0, decay: 0.9, beat: 0.0 },
        Partial { ratio: 2.0, level: 0.18, decay: 0.5, beat: 0.0 },
        Partial { ratio: 2.76, level: 0.12, decay: 0.32, beat: 0.0 },
        Partial { ratio: 5.4, level: 0.05, decay: 0.15, beat: 0.0 },
    ],
    attack: 0.006,
    ..GENTLE
};

/// A Himalayan-style bowl: inharmonic partials (about 1 : 2.7 : 5.2 : 8.4), each a slightly detuned pair,
/// so the tone beats ("sings") as it fades.
const BOWL: Voice = Voice {
    partials: &[
        Partial { ratio: 1.0, level: 1.0, decay: 2.4, beat: 0.9 },
        Partial { ratio: 2.71, level: 0.42, decay: 1.6, beat: 1.6 },
        Partial { ratio: 5.15, level: 0.14, decay: 0.8, beat: 2.3 },
        Partial { ratio: 8.42, level: 0.04, decay: 0.4, beat: 0.0 },
    ],
    attack: 0.014,
    ..GENTLE
};

/// A kalimba-like tine: a round fundamental, a faint octave, and the tine's high, quickly fading overtone.
const KALIMBA: Voice = Voice {
    partials: &[
        Partial { ratio: 1.0, level: 1.0, decay: 0.75, beat: 0.0 },
        Partial { ratio: 2.0, level: 0.07, decay: 0.35, beat: 0.0 },
        Partial { ratio: 5.93, level: 0.13, decay: 0.07, beat: 0.0 },
        Partial { ratio: 13.7, level: 0.03, decay: 0.02, beat: 0.0 },
    ],
    attack: 0.002,
    ..GENTLE
};

/// Bold: a bright glass bell. Rich, quickly fading upper partials and a crisp strike, so it cuts through a
/// busy room the way a phone's alert does, still in the family's key.
const GLASS: Voice = Voice {
    partials: &[
        Partial { ratio: 1.0, level: 1.0, decay: 0.8, beat: 0.0 },
        Partial { ratio: 2.0, level: 0.38, decay: 0.5, beat: 0.6 },
        Partial { ratio: 3.0, level: 0.24, decay: 0.3, beat: 0.0 },
        Partial { ratio: 4.17, level: 0.17, decay: 0.18, beat: 0.0 },
        Partial { ratio: 6.8, level: 0.09, decay: 0.09, beat: 0.0 },
        Partial { ratio: 9.9, level: 0.045, decay: 0.05, beat: 0.0 },
    ],
    attack: 0.0015,
    click: 0.3,
    drive: 0.25,
    whoosh: 0.0,
    lift_db: 3.5,
};

/// Bold: a synth pluck. A full harmonic stack whose upper partials close first (a filter sweeping down),
/// chorused, warmed by saturation, with air that rises into a break and falls away after it.
const PULSE: Voice = Voice {
    partials: &[
        Partial { ratio: 1.0, level: 1.0, decay: 1.1, beat: 1.3 },
        Partial { ratio: 2.0, level: 0.5, decay: 0.62, beat: 1.9 },
        Partial { ratio: 3.0, level: 0.33, decay: 0.42, beat: 0.0 },
        Partial { ratio: 4.0, level: 0.25, decay: 0.31, beat: 0.0 },
        Partial { ratio: 5.0, level: 0.2, decay: 0.24, beat: 0.0 },
        Partial { ratio: 6.0, level: 0.16, decay: 0.19, beat: 0.0 },
        Partial { ratio: 8.0, level: 0.11, decay: 0.13, beat: 0.0 },
    ],
    attack: 0.004,
    click: 0.12,
    drive: 0.45,
    whoosh: 0.3,
    lift_db: 3.0,
};

/// A note in a cue: when (s), pitch, level (0–1) and pan (−1 left … 1 right).
struct Note {
    at: f64,
    freq: f64,
    level: f64,
    pan: f64,
}

const fn n(at: f64, freq: f64, level: f64, pan: f64) -> Note {
    Note { at, freq, level, pan }
}

/// How a cue is played.
struct Phrase {
    notes: Vec<Note>,
    /// Total length (s), tail included.
    secs: f64,
    /// Scales the instrument's decay times: longer for arrivals, shorter for alerts.
    sustain: f64,
    /// Extra swell on top of the mallet (s); 0 = just the mallet.
    swell: f64,
    /// Peak level on the ladder, dB below full scale.
    level_db: f64,
    /// How much room (reverb) is mixed in.
    room: f64,
}

fn phrase(cue: Cue) -> Phrase {
    let p = |notes, secs, sustain, swell, level_db, room| Phrase { notes, secs, sustain, swell, level_db, room };
    match cue {
        Cue::HeadsUp => p(vec![n(0.0, A4, 0.8, -0.35), n(0.16, E5, 1.0, 0.35)], 2.2, 0.75, 0.0, -9.0, 0.34),
        Cue::Step(k) => {
            let f = STEPS[usize::from(k.clamp(1, 5)) - 1];
            p(vec![n(0.0, f, 1.0, 0.0)], 1.0, 0.45, 0.0, -14.0, 0.16)
        }
        Cue::Start => p(
            vec![n(0.0, D4, 0.9, -0.15), n(0.035, A4, 0.75, 0.12), n(0.07, D5, 0.8, -0.06), n(0.105, FS5, 0.55, 0.18)],
            3.4,
            1.7,
            0.0,
            -1.5,
            0.2,
        ),
        Cue::StartLong => p(
            vec![
                // IV first, softly …
                n(0.0, G3, 0.5, -0.2),
                n(0.03, D4, 0.45, 0.15),
                n(0.06, B4, 0.4, -0.05),
                // … then home
                n(0.75, D3, 0.8, -0.1),
                n(0.785, A3, 0.7, 0.15),
                n(0.82, FS4, 0.7, -0.15),
                n(0.855, D5, 0.75, 0.05),
                n(0.89, E5, 0.35, 0.2),
            ],
            4.9,
            2.1,
            0.0,
            -1.5,
            0.22,
        ),
        Cue::End => p(
            vec![n(0.0, FS4, 0.8, 0.2), n(0.14, D4, 0.8, -0.1), n(0.28, A3, 0.75, 0.1), n(0.28, D3, 0.45, 0.0)],
            3.1,
            1.3,
            0.0,
            -4.5,
            0.2,
        ),
        Cue::Ready => {
            p(vec![n(0.0, D5, 0.75, -0.35), n(0.13, FS5, 0.85, 0.0), n(0.26, A5, 0.9, 0.35)], 2.4, 0.8, 0.0, -7.0, 0.34)
        }
        Cue::Welcome => p(
            vec![n(0.0, A3, 0.8, -0.45), n(0.025, E4, 0.75, 0.45), n(0.06, B4, 0.6, 0.0)],
            2.8,
            1.2,
            0.045,
            -10.0,
            0.4,
        ),
        Cue::Fresh => {
            p(vec![n(0.0, D4, 0.8, -0.35), n(0.015, A4, 0.8, 0.0), n(0.03, E5, 0.7, 0.35)], 2.2, 0.9, 0.0, -8.0, 0.32)
        }
        Cue::KeepGoing => p(
            vec![n(0.0, D4, 0.55, -0.35), n(0.07, A4, 0.65, -0.1), n(0.14, E5, 0.75, 0.1), n(0.21, A5, 0.6, 0.35)],
            2.0,
            0.7,
            0.0,
            -9.0,
            0.32,
        ),
        Cue::TimesUp => p(vec![n(0.0, D5, 0.9, -0.3), n(0.11, A5, 0.7, 0.3)], 2.0, 0.6, 0.0, -10.0, 0.34),
        // check-ins: light, high and wide, quieter than the alerts
        Cue::Blink => p(vec![n(0.0, FS5, 0.75, -0.3), n(0.24, FS5, 0.6, 0.3)], 1.8, 0.45, 0.0, -11.0, 0.34),
        Cue::Posture => {
            p(vec![n(0.0, D4, 0.6, -0.35), n(0.11, A4, 0.7, 0.0), n(0.22, D5, 0.8, 0.35)], 2.2, 0.7, 0.0, -11.0, 0.32)
        }
        Cue::Nudge => p(vec![n(0.0, E5, 0.75, -0.3), n(0.15, B4, 0.7, 0.3)], 2.0, 0.6, 0.0, -11.0, 0.34),
        Cue::Ticked => {
            p(vec![n(0.0, A4, 0.7, -0.25), n(0.08, D5, 0.85, 0.1), n(0.16, FS5, 0.5, 0.3)], 1.9, 0.6, 0.0, -10.0, 0.3)
        }
    }
}

fn voice(theme: Sound) -> Option<&'static Voice> {
    match theme {
        Sound::None => None,
        Sound::Chime => Some(&CHIME),
        Sound::Bowl => Some(&BOWL),
        Sound::Kalimba => Some(&KALIMBA),
        Sound::Glass => Some(&GLASS),
        Sound::Pulse => Some(&PULSE),
    }
}

/// The WAV for `cue` in `theme`; `None` for [`Sound::None`].
pub fn wav(theme: Sound, cue: Cue) -> Option<Vec<u8>> {
    samples(theme, cue).map(|s| encode(&s))
}

/// Several cues mixed into one sound, each at its offset (s) and gain (the preview of a whole sequence, so
/// its timing is exact). `None` for [`Sound::None`].
pub fn sequence(theme: Sound, parts: &[(f64, Cue, f32)]) -> Option<Vec<u8>> {
    let mut out: Vec<[f32; 2]> = vec![];
    for &(at, cue, gain) in parts {
        let s = samples(theme, cue)?;
        let start = (at * SR) as usize;
        if out.len() < start + s.len() {
            out.resize(start + s.len(), [0.0; 2]);
        }
        for (slot, v) in out[start..].iter_mut().zip(&s) {
            slot[0] += v[0] * gain;
            slot[1] += v[1] * gain;
        }
    }
    let peak = out.iter().fold(0f32, |m, v| m.max(v[0].abs()).max(v[1].abs()));
    if peak > 0.95 {
        out.iter_mut().for_each(|v| *v = [v[0] / peak * 0.95, v[1] / peak * 0.95]);
    }
    Some(encode(&out))
}

/// The stereo samples (−1…1) of `cue` in `theme`.
pub fn samples(theme: Sound, cue: Cue) -> Option<Vec<[f32; 2]>> {
    let v = voice(theme)?;
    let ph = phrase(cue);
    let len = (ph.secs * SR) as usize;
    let mut dry = vec![[0f64; 2]; len];
    for note in &ph.notes {
        // equal-power pan
        let a = (note.pan.clamp(-1.0, 1.0) + 1.0) * std::f64::consts::FRAC_PI_4;
        let (gl, gr) = (a.cos(), a.sin());
        let start = (note.at * SR) as usize;
        for (i, slot) in dry.iter_mut().enumerate().skip(start) {
            let t = (i - start) as f64 / SR;
            let mut x = 0.0;
            for p in v.partials {
                let f = note.freq * p.ratio;
                if f > 16_000.0 {
                    continue;
                }
                let env = p.level * (-t / (p.decay * ph.sustain)).exp();
                if env < 1e-5 {
                    continue;
                }
                let tone = if p.beat > 0.0 {
                    0.5 * ((tau(f) * t).sin() + (tau(f + p.beat) * t).sin())
                } else {
                    (tau(f) * t).sin()
                };
                x += env * tone;
            }
            let y = note.level * rise(t, v.attack) * rise(t, ph.swell) * x;
            slot[0] += y * gl;
            slot[1] += y * gr;
        }
        if v.click > 0.0 {
            strike(&mut dry, start, note.level * v.click, (gl, gr), note.freq);
        }
    }
    if v.drive > 0.0 {
        saturate(&mut dry, v.drive);
    }
    if v.whoosh > 0.0 {
        air(&mut dry, cue, v.whoosh);
    }
    let mut out = Room::new().process(&dry, ph.room);
    // the last 0.35 s fade to silence, so the sound never ends mid-wave
    let tail = (0.35 * SR) as usize;
    let n = out.len();
    for (k, slot) in out.iter_mut().skip(n.saturating_sub(tail)).enumerate() {
        let g = 1.0 - k as f64 / tail as f64;
        slot[0] *= g;
        slot[1] *= g;
    }
    // onto the ladder (the bold themes lift alerts and steps towards the break sounds, never above the end)
    let peak = out.iter().fold(0f64, |m, v| m.max(v[0].abs()).max(v[1].abs())).max(1e-9);
    let lifted = match cue {
        Cue::Start | Cue::StartLong => ph.level_db,
        Cue::End => ph.level_db + v.lift_db / 2.0,
        _ => (ph.level_db + v.lift_db).min(phrase(Cue::End).level_db + v.lift_db / 2.0 - 1.0),
    };
    let target = 0.85 * 10f64.powf(lifted / 20.0);
    Some(out.iter().map(|v| [(v[0] / peak * target) as f32, (v[1] / peak * target) as f32]).collect())
}

/// A repeatable noise source (xorshift), so every build makes the same sound.
struct Noise(u64);

impl Noise {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0
    }
}

/// A state-variable band-pass, retuned every sample (for sweeps).
#[derive(Default)]
struct BandPass {
    low: f64,
    band: f64,
}

impl BandPass {
    fn run(&mut self, x: f64, fc: f64, q: f64) -> f64 {
        let f = 2.0 * (std::f64::consts::PI * fc.min(SR / 6.0) / SR).sin();
        self.low += f * self.band;
        let high = x - self.low - q * self.band;
        self.band += f * high;
        self.band
    }
}

/// The strike of a mallet or pick: 25 ms of bright noise, tuned a little above the note, from `start`.
fn strike(dry: &mut [[f64; 2]], start: usize, level: f64, (gl, gr): (f64, f64), freq: f64) {
    let mut noise = Noise(0x9E37_79B9_7F4A_7C15 ^ (freq * 1000.0) as u64);
    let mut bp = BandPass::default();
    let len = (0.025 * SR) as usize;
    for (k, slot) in dry.iter_mut().skip(start).take(len).enumerate() {
        let t = k as f64 / SR;
        let y = level * 2.5 * rise(t, 0.0008) * (-t / 0.0035).exp() * bp.run(noise.next(), freq * 6.0, 0.9);
        slot[0] += y * gl;
        slot[1] += y * gr;
    }
}

/// Soft saturation (tanh) of the whole phrase, level kept.
fn saturate(dry: &mut [[f64; 2]], drive: f64) {
    let peak = dry.iter().fold(0f64, |m, v| m.max(v[0].abs()).max(v[1].abs())).max(1e-9);
    let g = 1.0 + 4.0 * drive;
    let norm = g.tanh();
    for v in dry.iter_mut() {
        for c in v.iter_mut() {
            *c = (g * *c / peak).tanh() / norm * peak;
        }
    }
}

/// Air around the break (bold themes): filtered noise that sweeps up through the last second into the start,
/// lands with it, and falls away after the end. Wide (each side its own noise), `amount` of the phrase's peak.
fn air(dry: &mut [[f64; 2]], cue: Cue, amount: f64) {
    // (from s, to s, cutoff from Hz, cutoff to Hz, shape): `rise` swells to the end, `land` hits and fades
    enum Shape {
        Rise,
        Land,
    }
    let sweeps: &[(f64, f64, f64, f64, Shape)] = match cue {
        Cue::Step(1) => &[(0.0, 0.97, 350.0, 4200.0, Shape::Rise)],
        Cue::Start => &[(0.0, 1.2, 3600.0, 500.0, Shape::Land)],
        Cue::StartLong => &[(0.0, 0.75, 400.0, 3600.0, Shape::Rise), (0.75, 2.0, 3600.0, 500.0, Shape::Land)],
        Cue::End => &[(0.0, 1.3, 3200.0, 260.0, Shape::Land)],
        _ => return,
    };
    let peak = dry.iter().fold(0f64, |m, v| m.max(v[0].abs()).max(v[1].abs())).max(1e-9);
    let mut noise = [Noise(0x2545_F491_4F6C_DD1D), Noise(0x1405_7B7E_F767_814F)];
    let mut bp = [BandPass::default(), BandPass::default()];
    for (from, to, f0, f1, shape) in sweeps {
        let (a, b) = ((from * SR) as usize, ((to * SR) as usize).min(dry.len()));
        for (k, slot) in dry[a..b].iter_mut().enumerate() {
            let x = k as f64 / (b - a) as f64;
            let fc = f0 * (f1 / f0).powf(x);
            let env = match shape {
                // swells, then lets go just before the next sound arrives
                Shape::Rise if x < 0.92 => x * x,
                Shape::Rise => 0.92 * 0.92 * (1.0 - x) / 0.08,
                Shape::Land => rise(x, 0.03) * (-x * 4.0).exp(),
            };
            for c in 0..2 {
                slot[c] += amount * peak * 1.6 * env * bp[c].run(noise[c].next(), fc, 0.7);
            }
        }
    }
}

/// A raised-cosine rise over `secs` (1 from the start when `secs` is 0).
fn rise(t: f64, secs: f64) -> f64 {
    if secs <= 0.0 || t >= secs { 1.0 } else { 0.5 - 0.5 * (std::f64::consts::PI * t / secs).cos() }
}

fn tau(f: f64) -> f64 {
    2.0 * std::f64::consts::PI * f
}

/// A small, soft room (a Schroeder/Freeverb-style reverb): parallel damped combs into allpasses, with the
/// right channel's delays offset so the room is wide.
struct Room;

struct Comb {
    buf: Vec<f64>,
    i: usize,
    store: f64,
}

impl Comb {
    fn new(len: usize) -> Self {
        Comb { buf: vec![0.0; len], i: 0, store: 0.0 }
    }
    fn run(&mut self, x: f64) -> f64 {
        const FEEDBACK: f64 = 0.78;
        const DAMP: f64 = 0.45;
        let y = self.buf[self.i];
        self.store = y * (1.0 - DAMP) + self.store * DAMP;
        self.buf[self.i] = x + self.store * FEEDBACK;
        self.i = (self.i + 1) % self.buf.len();
        y
    }
}

struct Allpass {
    buf: Vec<f64>,
    i: usize,
}

impl Allpass {
    fn new(len: usize) -> Self {
        Allpass { buf: vec![0.0; len], i: 0 }
    }
    fn run(&mut self, x: f64) -> f64 {
        let b = self.buf[self.i];
        self.buf[self.i] = x + b * 0.5;
        self.i = (self.i + 1) % self.buf.len();
        b - x
    }
}

impl Room {
    fn new() -> Self {
        Room
    }

    /// `dry` with `wet` (0–1) of room mixed in.
    fn process(&self, dry: &[[f64; 2]], wet: f64) -> Vec<[f64; 2]> {
        const COMBS: [usize; 6] = [1116, 1188, 1277, 1356, 1422, 1491];
        const ALLPASSES: [usize; 3] = [556, 441, 341];
        const SPREAD: usize = 23;
        let mut chans: [(Vec<Comb>, Vec<Allpass>); 2] = std::array::from_fn(|c| {
            (
                COMBS.iter().map(|d| Comb::new(d + c * SPREAD)).collect(),
                ALLPASSES.iter().map(|d| Allpass::new(d + c * SPREAD)).collect(),
            )
        });
        dry.iter()
            .map(|x| {
                let input = (x[0] + x[1]) * 0.5 * 0.03;
                let mut o = [0f64; 2];
                for (c, (combs, aps)) in chans.iter_mut().enumerate() {
                    let mut y: f64 = combs.iter_mut().map(|cb| cb.run(input)).sum();
                    for ap in aps.iter_mut() {
                        y = ap.run(y);
                    }
                    o[c] = x[c] * (1.0 - wet) + y * wet * 2.0;
                }
                o
            })
            .collect()
    }
}

/// Stereo 16-bit PCM WAV.
fn encode(samples: &[[f32; 2]]) -> Vec<u8> {
    let data_len = (samples.len() * 4) as u32;
    let mut w = Vec::with_capacity(44 + data_len as usize);
    w.extend_from_slice(b"RIFF");
    w.extend_from_slice(&(36 + data_len).to_le_bytes());
    w.extend_from_slice(b"WAVEfmt ");
    w.extend_from_slice(&16u32.to_le_bytes()); // fmt chunk size
    w.extend_from_slice(&1u16.to_le_bytes()); // PCM
    w.extend_from_slice(&2u16.to_le_bytes()); // stereo
    w.extend_from_slice(&RATE.to_le_bytes());
    w.extend_from_slice(&(RATE * 4).to_le_bytes()); // bytes per second
    w.extend_from_slice(&4u16.to_le_bytes()); // block align
    w.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    w.extend_from_slice(b"data");
    w.extend_from_slice(&data_len.to_le_bytes());
    for s in samples {
        for c in s {
            w.extend_from_slice(&((c.clamp(-1.0, 1.0) * 32767.0).round() as i16).to_le_bytes());
        }
    }
    w
}

#[cfg(test)]
mod tests {
    use super::*;

    const THEMES: [Sound; 5] = [Sound::Chime, Sound::Bowl, Sound::Kalimba, Sound::Glass, Sound::Pulse];
    const CUES: [Cue; 18] = [
        Cue::HeadsUp,
        Cue::Step(5),
        Cue::Step(4),
        Cue::Step(3),
        Cue::Step(2),
        Cue::Step(1),
        Cue::Start,
        Cue::StartLong,
        Cue::End,
        Cue::Ready,
        Cue::Welcome,
        Cue::Fresh,
        Cue::KeepGoing,
        Cue::TimesUp,
        Cue::Blink,
        Cue::Posture,
        Cue::Nudge,
        Cue::Ticked,
    ];

    fn peak(s: &[[f32; 2]]) -> f32 {
        s.iter().fold(0f32, |m, v| m.max(v[0].abs()).max(v[1].abs()))
    }

    /// Proves SND-1 AC2.
    #[test]
    fn none_is_silent() {
        assert!(wav(Sound::None, Cue::Start).is_none());
        assert!(sequence(Sound::None, &[(0.0, Cue::Start, 1.0)]).is_none());
    }

    /// Proves SND-2 AC4.
    #[test]
    fn every_cue_is_soft_at_both_ends_and_never_clips() {
        for theme in THEMES {
            for cue in CUES {
                let s = samples(theme, cue).unwrap();
                assert!(peak(&s) <= 0.85, "{theme:?} {cue:?} peaks at {}", peak(&s));
                assert!(s[0][0].abs() < 1e-3 && s[0][1].abs() < 1e-3, "{theme:?} {cue:?} starts with a click");
                let last = s.last().unwrap();
                assert!(last[0].abs() < 1e-3 && last[1].abs() < 1e-3, "{theme:?} {cue:?} doesn't end in silence");
                let secs = s.len() as f64 / SR;
                assert!((0.9..=5.0).contains(&secs), "{theme:?} {cue:?}: {secs} s");
            }
        }
    }

    /// Proves SND-2 AC3.
    #[test]
    fn the_start_is_the_loudest_and_the_steps_the_quietest() {
        for theme in THEMES {
            let p = |c| peak(&samples(theme, c).unwrap());
            assert!(p(Cue::Start) > p(Cue::End), "{theme:?}: the end settles below the start");
            for alert in [
                Cue::HeadsUp,
                Cue::Ready,
                Cue::Welcome,
                Cue::Fresh,
                Cue::KeepGoing,
                Cue::TimesUp,
                Cue::Blink,
                Cue::Posture,
                Cue::Nudge,
                Cue::Ticked,
            ] {
                assert!(p(alert) < p(Cue::End), "{theme:?}: {alert:?} sits under the break sounds");
                assert!(p(alert) > p(Cue::Step(1)), "{theme:?}: {alert:?} is above the steps");
            }
        }
    }

    /// Proves SND-4 AC2.
    #[test]
    fn alerts_are_wider_than_break_sounds() {
        // side / mid energy: alerts are spread out and roomier, break sounds centred
        let width = |c| {
            let s = samples(Sound::Chime, c).unwrap();
            let (mut m, mut d) = (0f64, 0f64);
            for v in &s {
                m += f64::from(v[0] + v[1]).powi(2);
                d += f64::from(v[0] - v[1]).powi(2);
            }
            d / m
        };
        assert!(width(Cue::HeadsUp) > width(Cue::Start));
        assert!(width(Cue::Welcome) > width(Cue::End));
    }

    /// Proves SND-2 AC1.
    #[test]
    fn the_last_seconds_climb_to_the_start() {
        for k in 1..STEPS.len() {
            assert!(STEPS[k] < STEPS[k - 1], "each step is higher than the one before it");
        }
        let semitone = HOME / STEPS[0];
        assert!((semitone - 2f64.powf(1.0 / 12.0)).abs() < 1e-3, "the last step leads by a semitone into the start");
        assert!(
            phrase(Cue::Start).notes.iter().any(|n| (n.freq - HOME).abs() < 0.01),
            "the start lands on the home note"
        );
    }

    /// Proves SND-2 AC2.
    #[test]
    fn the_two_answers_share_one_chord() {
        let pitches = |c| {
            let mut v: Vec<i64> = phrase(c).notes.iter().map(|n| (n.freq * 100.0) as i64).collect();
            v.sort_unstable();
            v.dedup();
            v
        };
        let fresh = pitches(Cue::Fresh);
        assert!(fresh.iter().all(|f| pitches(Cue::KeepGoing).contains(f)));
    }

    /// Proves SND-2 AC5.
    #[test]
    fn a_sequence_mixes_cues_at_their_times() {
        let one = wav(Sound::Kalimba, Cue::HeadsUp).unwrap();
        let seq = sequence(Sound::Kalimba, &[(0.0, Cue::HeadsUp, 1.0), (2.0, Cue::Start, 1.0)]).unwrap();
        let start = samples(Sound::Kalimba, Cue::Start).unwrap().len();
        assert_eq!(seq.len(), 44 + (2 * RATE as usize + start) * 4);
        assert!(seq.len() > one.len());
    }

    /// Proves SND-1 AC1.
    #[test]
    fn themes_differ_and_cues_differ() {
        assert_ne!(samples(Sound::Chime, Cue::Start), samples(Sound::Bowl, Cue::Start));
        assert_ne!(samples(Sound::Chime, Cue::Start), samples(Sound::Kalimba, Cue::Start));
        assert_ne!(samples(Sound::Chime, Cue::Start), samples(Sound::Chime, Cue::End));
        assert_eq!(Cue::Start.bus(), Bus::Break);
        assert_eq!(Cue::Welcome.bus(), Bus::Alert);
    }

    /// Proves SND-3 AC3; SND-4 AC1.
    #[test]
    fn switches_and_buses_follow_settings() {
        let mut s = Settings::default();
        assert!(Cue::HeadsUp.wanted(&s) && Cue::Step(2).wanted(&s) && Cue::KeepGoing.wanted(&s));
        s.sound_welcome = false;
        assert!(!Cue::Welcome.wanted(&s) && !Cue::Fresh.wanted(&s) && !Cue::KeepGoing.wanted(&s));
        s.sound_countdown = false;
        assert!(!Cue::Step(1).wanted(&s) && Cue::Start.wanted(&s));
        (s.volume, s.alert_volume) = (80, 20);
        assert_eq!((Cue::End.volume(&s), Cue::TimesUp.volume(&s)), (0.8, 0.2));
        s.sound = Sound::None;
        assert!(!Cue::Start.wanted(&s), "None is silent whatever the switches");
        assert!(tour(Sound::None, &s).is_none());
        assert!(tour(Sound::Kalimba, &s).is_some_and(|w| w.len() > 44 + 4 * 10 * RATE as usize));
        for id in [
            "heads-up",
            "step",
            "start",
            "start-long",
            "end",
            "ready",
            "welcome",
            "fresh",
            "keep-going",
            "times-up",
            "blink",
            "posture",
            "nudge",
            "ticked",
        ] {
            assert!(Cue::from_id(id).is_some(), "{id}");
        }
    }

    /// Proves CHK-6 AC2.
    #[test]
    fn check_ins_have_their_own_bus_and_follow_their_switch() {
        let mut s = Settings { check_in_volume: 30, ..Settings::default() };
        for c in [Cue::Blink, Cue::Posture, Cue::Nudge, Cue::Ticked] {
            assert_eq!((c.bus(), c.volume(&s)), (Bus::CheckIn, 0.3));
            assert!(c.wanted(&s));
        }
        s.check_ins_on = false;
        assert!(!Cue::Blink.wanted(&s), "check-ins off is silent");
        // Posture rises; Blink is one note twice; Ticked ends on the home key
        let f = |c: Cue| phrase(c).notes.iter().map(|n| n.freq).collect::<Vec<_>>();
        assert!(f(Cue::Posture).windows(2).all(|w| w[1] > w[0]));
        assert!(f(Cue::Blink).windows(2).all(|w| w[0] == w[1]));
        assert!(f(Cue::Ticked).iter().any(|&x| (x - HOME).abs() < 0.01));
    }

    /// Proves SND-8 AC3.
    #[test]
    fn your_own_sounds_fill_their_moment_and_its_fallbacks() {
        let mine = |loud_db: f64, peak_db: f64| CustomSound {
            file: "0123456789abcdef.wav".into(),
            name: "bowl.wav".into(),
            ms: 1500,
            loud_db,
            peak_db,
            matched: true,
        };
        let mut s = Settings::default();
        assert!(custom(&s, Cue::Start).is_none(), "the built-in theme, by default");
        let mut theme = crate::settings::SoundTheme {
            id: "rain".into(),
            name: "Rain".into(),
            base: Sound::None,
            sounds: Default::default(),
        };
        theme.sounds.insert("start".into(), mine(-10.0, -1.0));
        theme.sounds.insert("welcome".into(), mine(-20.0, -6.0));
        theme.sounds.insert("nudge".into(), mine(-30.0, -12.0));
        s.sound_themes.push(theme);
        assert!(custom(&s, Cue::Start).is_none(), "only the theme in use plays");
        s.my_theme = Some("rain".into());
        assert_eq!(custom(&s, Cue::StartLong).map(|c| c.loud_db), Some(-10.0), "the long start falls back");
        assert_eq!(custom(&s, Cue::KeepGoing).map(|c| c.loud_db), Some(-20.0));
        assert_eq!(custom(&s, Cue::Nudge).map(|c| c.loud_db), Some(-30.0), "all your check-ins");
        assert!(custom(&s, Cue::End).is_none(), "a gap: its built-in theme (here silent)");
        s.sound = Sound::None;
        assert!(Cue::End.wanted(&s) && Clock::HeadsUp.ticks(&s), "your theme is on though the built-in is None");
        for slot in crate::settings::SOUND_SLOTS {
            assert!(CUES.iter().any(|c| c.slots().first() == Some(slot)), "{slot}");
        }

        // matched: as loud as the theme's cue, so a file that loud plays at 1 …
        let theme = |c: Cue| loudness(&samples(Sound::Bowl, c).unwrap());
        let (start, _) = theme(Cue::Start);
        assert!((gain(Sound::Bowl, Cue::Start, &mine(start, start + 3.0)) - 1.0).abs() < 1e-9);
        // … a loud file comes down, a soft one up (at most +6 dB, never past -1 dBFS)
        assert!(gain(Sound::Bowl, Cue::Start, &mine(start + 10.0, -0.1)) < 0.4);
        let up = gain(Sound::Bowl, Cue::Start, &mine(start - 20.0, -30.0));
        assert!((up - 2.0).abs() < 0.01, "{up}");
        assert!(gain(Sound::Bowl, Cue::Start, &mine(start - 4.0, -0.5)) < 1.0, "no clipping");
        // the end is softer than the start, so the same file plays softer there
        let file = mine(-14.0, -3.0);
        assert!(gain(Sound::Bowl, Cue::End, &file) < gain(Sound::Bowl, Cue::Start, &file));
        assert_eq!(gain(Sound::Bowl, Cue::End, &CustomSound { matched: false, ..file.clone() }), 1.0, "as-is");
        assert!(gain(Sound::None, Cue::End, &file) > 0.0);
        // a steady full-scale tone measures -3 dB RMS, 0 dB peak
        let tone: Vec<[f32; 2]> = (0..RATE).map(|i| [(i as f32 * 0.0627).sin(); 2]).collect();
        let (l, p) = loudness(&tone);
        assert!((l + 3.01).abs() < 0.05 && p.abs() < 0.01, "{l} {p}");
    }

    /// Proves SND-7 AC1.
    #[test]
    fn the_clock_ticks_where_its_switches_say() {
        let mut s = Settings::default();
        assert!(Clock::HeadsUp.ticks(&s) && Clock::Countdown.ticks(&s), "before a break, by default");
        assert!(!Clock::Break.ticks(&s) && !Clock::Panel.ticks(&s), "not through the break or in the panel");
        s.tick_panel = true;
        assert!(!Clock::Break.ticks(&s) && Clock::Panel.ticks(&s));
        s.sound = Sound::None;
        assert!(!Clock::Panel.ticks(&s), "None silences the ticking too");
    }

    /// Proves SND-7 AC2.
    #[test]
    fn a_tick_is_short_and_crisp_and_the_tock_answers_it() {
        let (tick, tock) = (tick_samples(false), tick_samples(true));
        let peak = |x: &[[f32; 2]]| x.iter().fold(0f32, |m, v| m.max(v[0].abs()).max(v[1].abs()));
        assert!(tick.len() < (0.25 * SR) as usize, "well under a second");
        assert!((peak(&tick) - 0.7).abs() < 1e-3 && (peak(&tock) - 0.6).abs() < 1e-3, "the tock is softer");
        // almost all of it is in the first 60 ms: a click, not a tone
        let energy = |x: &[[f32; 2]]| x.iter().map(|v| f64::from(v[0] * v[0] + v[1] * v[1])).sum::<f64>();
        let early = (0.06 * SR) as usize;
        assert!(energy(&tick[..early]) > 0.85 * energy(&tick));
        assert_ne!(tick, tock);
        assert_eq!(&super::tick(false)[0..4], b"RIFF");
        assert!(Clock::preview().len() > 44 + 4 * 4 * RATE as usize);
    }

    #[test]
    fn wav_header_is_valid() {
        let w = wav(Sound::Chime, Cue::Start).unwrap();
        assert_eq!(&w[0..4], b"RIFF");
        assert_eq!(&w[8..16], b"WAVEfmt ");
        assert_eq!(u32::from_le_bytes(w[4..8].try_into().unwrap()) as usize, w.len() - 8);
        assert_eq!(u16::from_le_bytes(w[22..24].try_into().unwrap()), 2, "stereo");
        assert_eq!(u32::from_le_bytes(w[24..28].try_into().unwrap()), RATE);
        assert_eq!(&w[36..40], b"data");
        assert_eq!(u32::from_le_bytes(w[40..44].try_into().unwrap()) as usize, w.len() - 44);
    }
}
