// Fake Tauri runtime for rendering the UI in a plain WebView (design previews only; see scenarios.sh).
(() => {
  const cbs = new Map(); let next = 1; const listeners = {};
  window.__SUSTAU_PREVIEW__ = true;
  window.__errors = [];
  addEventListener("error", (e) => __errors.push(String(e.message)));
  addEventListener("unhandledrejection", (e) => __errors.push("rejection: " + String(e.reason && (e.reason.stack || e.reason))));
  window.__TAURI_INTERNALS__ = {
    metadata: { currentWindow: { label: "preview" }, currentWebview: { label: "preview", windowLabel: "preview" } },
    transformCallback(cb) { const id = next++; cbs.set(id, cb); return id; },
    unregisterCallback(id) { cbs.delete(id); },
    async invoke(cmd, args) {
      if (cmd === "plugin:event|listen") { (listeners[args.event] ||= []).push(args.handler); return args.handler; }
      if (cmd === "plugin:event|unlisten") return;
      const r = window.__MOCK__ && window.__MOCK__[cmd];
      return typeof r === "function" ? r(args) : r;
    },
  };
  // Defaults; fixtures.js (generated) replaces the stats ones with real output from db.rs.
  window.__MOCK__ = {
    get_settings: { shortEverySecs: 1200, shortForSecs: 20, longOn: true, longEvery: 3, longForSecs: 300, headsUp: true, headsUpLead: 60,
                    toastPos: "center", finalStyle: "orb", finalSecs: 3, strictness: "balanced", skipHold: 5, lockButton: true, showBattery: true, sound: "bowl",
                    volume: 60, alertVolume: 45, soundHeadsUp: true, soundCountdown: true, soundStart: true, soundEnd: true,
                    soundReady: true, soundWelcome: true, soundOvertime: true, tickVolume: 35, tickHeadsUp: true, tickCountdown: true, tickBreak: false, tickPanel: false, 
                    myTheme: "rain", soundThemes: [
                      { id: "rain", name: "Rainy day", base: "bowl", sounds: {
                        "heads-up": { file: "0123456789abcdef.wav", name: "soft-knock.wav", ms: 900, loudDb: -18, peakDb: -4, matched: true },
                        start: { file: "1123456789abcdef.wav", name: "Temple bowl, soft strike.wav", ms: 4200, loudDb: -14, peakDb: -2, matched: true },
                        end: { file: "2123456789abcdef.m4a", name: "rain-fade.m4a", ms: 6100, loudDb: -16, peakDb: -3, matched: false },
                        nudge: { file: "fedcba9876543210.m4a", name: "water-drop.m4a", ms: 900, loudDb: -20, peakDb: -6, matched: true } } },
                      { id: "theme-2", name: "Arcade", base: "none", sounds: {} } ],
                    freshAfterSecs: 180, notWelcome: true, background: "frosted", keepAwake: "long", escEsc: "skip", snoozePerDay: 6, snoozePerSession: 2,
                    smartMic: true, smartVideo: true, smartFullscreen: true, smartCamera: false, smartIgnoreVirtual: true,
                    smartVideoMode: "frontmost", smartCooldownSecs: 60, typingDelay: true, smartNoticeOff: ["video"],
                    smartMicExclude: ["com.apple.SpeechRecognitionCore", "com.superwhisper.app"], smartVideoExclude: [],
                    smartApps: [{ id: "com.apple.Keynote", name: "Keynote", mode: "fullscreen" }, { id: "com.figma.Desktop", name: "Figma", mode: "frontmost" }],
                    workDays: ["Mon", "Tue", "Wed", "Thu", "Fri"],
                    workStart: "09:00", workEnd: "18:00", workSameHours: true, workByDay: {}, maxHoldSecs: 0, endLongAfter: 80, launchAtLogin: true, askBeforeQuit: true, checkUpdates: true, keepHistory: "forever", language: "system", devanagariDigits: true,
                    shortcuts: { snooze5: "", panel: "cmd+shift+KeyM", "type:lunch": "ctrl+alt+KeyL", "type:walk": "cmd+shift+F5" },
                    checkInsOn: true, checkInPos: "top-center", checkInDim: false, checkInRipple: false, checkInLook: "glass", checkInHidden: true,
                    checkInVolume: 50, checkInRestart: true, checkInSmartPause: false, checkInCombine: true,
                    checkIns: [
                      { id: "blink", kind: "blink", name: "Blink", icon: "eye", everySecs: 1200, showSecs: 4, held: false, sound: true, on: true },
                      { id: "posture", kind: "posture", name: "Sit up tall", icon: "leaf", everySecs: 1800, showSecs: 4, held: false, sound: true, on: true },
                      { id: "check-in-1", kind: "custom", name: "Drink some water", icon: "drop", everySecs: 2700, showSecs: 4, held: true, sound: true, on: true },
                    ],
                    breakTypes: [
                      { id: "lunch", name: "Lunch", icon: "fork", secs: 2700, onStart: "lock", keepAwake: false, countsAsBreak: true,
                        schedule: { at: "12:30", days: ["Mon", "Tue", "Wed", "Thu", "Fri"] }, on: true },
                      { id: "walk", name: "Walk", icon: "walk", secs: 900, onStart: "screen", keepAwake: false, countsAsBreak: true, on: true },
                      { id: "coffee", name: "Coffee", icon: "cup", secs: 600, onStart: "screen", keepAwake: false, countsAsBreak: true, on: true },
                      { id: "stepping-out", name: "Stepping out", icon: "door", secs: null, onStart: "lock", keepAwake: false, countsAsBreak: false, on: true },
                    ] },
    get_smart: { mic: { active: true, apps: [{ id: "us.zoom.xos", name: "zoom.us" }], devices: [{ name: "AirPods Pro", virtual: false }] },
                 camera: false, video: [], front: { app: { id: "us.zoom.xos", name: "zoom.us" }, fullscreen: false },
                 holds: ["Microphone in use · zoom.us"],
                 seen: { mic: [{ id: "us.zoom.xos", name: "zoom.us" }, { id: "com.apple.SpeechRecognitionCore", name: "Dictation" }], video: [{ id: "com.apple.Safari", name: "Safari" }] },
                 running: [{ id: "com.apple.Safari", name: "Safari" }, { id: "com.google.Chrome", name: "Google Chrome" }, { id: "us.zoom.xos", name: "zoom.us" },
                           { id: "com.apple.Keynote", name: "Keynote" }, { id: "com.superwhisper.app", name: "superwhisper" }, { id: "com.microsoft.VSCode", name: "Code" }] },
    choose_app: null,
    login_item: { status: "enabled", bundle: "/Applications/sustau.app" },
    get_update: { state: "idle" },
    about: { version: "1.0.0-rc.2", copyright: "Copyright © 2026 Ravi Shrestha. Apache License 2.0.",
             links: [{ name: "guide", label: "sustau User Guide" }, { name: "notes", label: "Release Notes" },
                     { name: "issue", label: "Report an Issue…" }, { name: "repo", label: "sustau on GitHub" }] },
    shortcut_defaults: { break: "ctrl+alt+KeyB", pause: "ctrl+alt+KeyP", snooze5: "ctrl+alt+KeyS", panel: "ctrl+alt+KeyM" },
    shortcut_status: { break: 0, pause: 0, "type:lunch": 0, "type:walk": -9878 },
    set_setting: ({ key, value }) => key === "shortcuts" && value["type:coffee"] === "ctrl+alt+KeyB"
      ? Promise.reject("⌃⌥B is already the shortcut for Take a break now") : undefined,
    choose_sound: () => Promise.reject("That sound is 42 s long; pick one up to 10 s"),
    get_limits: { shortEverySecs: [60, 86400], shortForSecs: [5, 3600], longForSecs: [5, 14400], longEvery: [2, 100],
                  maxHoldSecs: [0, 86400], headsUpLead: [5, 3600], snoozePerDay: [0, 100], snoozePerSession: [0, 100],
                  breakTypeSecs: [60, 14400], volume: [0, 100], alertVolume: [0, 100], tickVolume: [0, 100], freshAfterSecs: [120, 3600],
                  checkInEverySecs: [60, 14400], checkInShowSecs: [3, 60], checkInVolume: [0, 100], smartCooldownSecs: [0, 300] },
    ...(window.__MOCK__ || {}),
  };
  window.__emit = (event, payload) => (listeners[event] || []).forEach((id) => cbs.get(id)?.({ event, id, payload }));
})();
