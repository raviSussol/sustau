//! Menu-bar item (APP-2/4): a live icon (the mark, its ring filling toward the next break) and a compact
//! countdown; left click toggles the panel, right click shows a small native menu. The menu is rebuilt when
//! what it lists changes: your break types (TYP-2) and a scheduled break that's ready (TYP-9).

use std::sync::Mutex;

use serde_json::json;
use sustau_core::Settings;
use sustau_core::settings::MenuBar;
use sustau_platform::{Surface, platform};
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{App, AppHandle, Manager, Wry};

use crate::runner::Status;

pub const ID: &str = "main";

/// Menu items whose enabled state follows the engine.
struct Items {
    take: Submenu<Wry>,
    snooze: Submenu<Wry>,
    pause: Submenu<Wry>,
    resume: MenuItem<Wry>,
}
static ITEMS: Mutex<Option<Items>> = Mutex::new(None);

/// What the right-click menu lists. Rebuilt when this changes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuModel {
    short_for: i64,
    long_for: i64,
    /// Your break types that are on: (action id, label).
    types: Vec<(String, String)>,
    /// TYP-9: (type id, name) of a scheduled break that's ready.
    ready: Option<(String, String)>,
    /// SMP-9: what Smart Pause is holding breaks for (a greyed first row).
    holding: Option<String>,
}

impl MenuModel {
    pub fn of(s: &Settings, st: &Status) -> MenuModel {
        MenuModel {
            short_for: i64::from(s.short_for_secs),
            long_for: i64::from(s.long_for_secs),
            types: s
                .break_types
                .iter()
                .filter(|t| t.on)
                .map(|t| {
                    let len = t.secs.map_or("until I'm back".to_string(), |secs| spoken(i64::from(secs)));
                    (format!("type:{}", t.id), format!("{} · {len}", t.name.trim()))
                })
                .collect(),
            ready: st.ready.as_ref().map(|r| (r.id.clone(), r.name.clone())),
            holding: reason(st),
        }
    }
}

/// SMP-9: "Break waiting · Microphone in use · Zoom" (a due break held), "Holding breaks · …" (not due yet).
pub fn reason(st: &Status) -> Option<String> {
    match (&st.held, &st.holding) {
        (Some(h), _) if st.phase == "held" => Some(format!("Break waiting · {h}")),
        (_, Some(h)) if matches!(st.phase.as_str(), "working" | "held") => Some(format!("Holding breaks · {h}")),
        _ => None,
    }
}

/// The menu-bar item's tooltip: sustau, and the hold when there is one (SMP-9).
pub fn tooltip(st: &Status) -> String {
    reason(st).map_or_else(|| "sustau".into(), |r| format!("sustau · {r}"))
}

/// 20 → "20 s", 2700 → "45 min", 5400 → "1 h 30 min".
fn spoken(secs: i64) -> String {
    let (h, m, s) = (secs / 3600, secs % 3600 / 60, secs % 60);
    match (h, m, s) {
        (0, 0, s) => format!("{s} s"),
        (0, m, 0) => format!("{m} min"),
        (0, m, s) => format!("{m} min {s} s"),
        (h, 0, _) => format!("{h} h"),
        (h, m, _) => format!("{h} h {m} min"),
    }
}

fn menu<M: Manager<Wry>>(app: &M, model: &MenuModel) -> tauri::Result<(Menu<Wry>, Items)> {
    let item = |id: &str, text: &str| MenuItem::with_id(app, id, text, true, None::<&str>);
    // APP-4, TYP-2: Take a break ▸ the rhythm's breaks, your types, Custom…
    let take = Submenu::with_id(app, "take", "Take a break", true)?;
    take.append(&item("break", &format!("Break now · {}", spoken(model.short_for)))?)?;
    take.append(&item("long", &format!("Long break · {}", spoken(model.long_for)))?)?;
    if !model.types.is_empty() {
        take.append(&PredefinedMenuItem::separator(app)?)?;
        for (id, label) in &model.types {
            take.append(&item(id, label)?)?;
        }
    }
    take.append(&PredefinedMenuItem::separator(app)?)?;
    take.append(&item("custom", "Custom…")?)?;
    let snooze = Submenu::with_items(
        app,
        "Snooze",
        true,
        &[&item("snooze5", "5 minutes")?, &item("snooze10", "10 minutes")?, &item("snooze15", "15 minutes")?],
    )?;
    let pause = Submenu::with_items(
        app,
        "Pause",
        true,
        &[&item("pause30", "30 minutes")?, &item("pause60", "1 hour")?, &item("pauseday", "Until tomorrow")?],
    )?;
    let resume = MenuItem::with_id(app, "resume", "Resume", false, None::<&str>)?;
    let menu = Menu::new(app)?;
    if let Some(r) = &model.holding {
        menu.append(&MenuItem::with_id(app, "holding", r, false, None::<&str>)?)?;
        menu.append(&PredefinedMenuItem::separator(app)?)?;
    }
    if let Some((id, name)) = &model.ready {
        // TYP-9: the reminder's row, as in the panel
        menu.append(&item(&format!("ready-start:{id}"), &format!("{name} is ready · Start"))?)?;
        menu.append(&PredefinedMenuItem::separator(app)?)?;
    }
    menu.append_items(&[
        &take,
        &snooze,
        &pause,
        &resume,
        &PredefinedMenuItem::separator(app)?,
        &item("today", "Activity…")?,
        &MenuItem::with_id(app, "settings", "Settings…", true, Some("CmdOrCtrl+,"))?,
        &PredefinedMenuItem::separator(app)?,
        &MenuItem::with_id(app, "quit", "Quit sustau", true, Some("CmdOrCtrl+Q"))?,
    ])?;
    Ok((menu, Items { take, snooze, pause, resume }))
}

/// The right-click menu again, for new break types or a reminder (on the main thread, like all menu work).
pub fn rebuild(app: &AppHandle, model: &MenuModel, st: &Status) {
    let (h, model, st) = (app.clone(), model.clone(), st.clone());
    let _ = app.run_on_main_thread(move || {
        let Some(tray) = h.tray_by_id(ID) else { return };
        match menu(&h, &model) {
            Ok((m, items)) => {
                let _ = tray.set_menu(Some(m));
                *ITEMS.lock().unwrap_or_else(|p| p.into_inner()) = Some(items);
                set_menu_state(&h, &st);
            }
            Err(e) => eprintln!("[tray] menu: {e}"),
        }
    });
}

pub fn build(app: &App, settings: &Settings) -> tauri::Result<()> {
    let (menu, items) = menu(app, &MenuModel::of(settings, &Status::default()))?;
    *ITEMS.lock().unwrap_or_else(|p| p.into_inner()) = Some(items);
    TrayIconBuilder::with_id(ID)
        .icon_templated(Icon::Working(0).image())
        .tooltip("sustau")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|_tray, ev| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Down, .. } = ev {
                platform().show(Surface::Panel, &json!({}));
            }
        })
        .on_menu_event(|app, ev| crate::commands::act(app, ev.id().as_ref()))
        .build(app)?;
    Ok(())
}

pub fn set_title(app: &AppHandle, title: &str) {
    if let Some(tray) = app.tray_by_id(ID) {
        let _ = tray.set_title(Some(title));
    }
}

pub fn set_tooltip(app: &AppHandle, text: &str) {
    if let Some(tray) = app.tray_by_id(ID) {
        let _ = tray.set_tooltip(Some(text));
    }
}

pub fn set_icon(app: &AppHandle, icon: Icon) {
    if let Some(tray) = app.tray_by_id(ID) {
        let _ = tray.set_icon_templated(if icon == Icon::Hidden { None } else { Some(icon.image()) });
    }
}

pub fn set_menu_state(_app: &AppHandle, st: &Status) {
    if let Some(i) = ITEMS.lock().unwrap_or_else(|p| p.into_inner()).as_ref() {
        let paused = st.phase == "paused";
        let _ = i.take.set_enabled(st.phase != "break");
        let _ = i.resume.set_enabled(paused);
        let _ = i.pause.set_enabled(!paused && st.phase != "break");
        let _ = i
            .snooze
            .set_enabled(st.snoozes_left != Some(0) && matches!(st.phase.as_str(), "working" | "held" | "break"));
    }
}

/// "12m", "45s".
fn compact(secs: i64) -> String {
    if secs >= 60 { format!("{}m", (secs + 59) / 60) } else { format!("{}s", secs.max(0)) }
}

/// The text beside the icon (APP-2).
pub fn title(st: &Status, mode: MenuBar) -> String {
    if mode == MenuBar::Icon {
        return String::new();
    }
    match st.phase.as_str() {
        "break" => match st.break_left {
            Some(s) if s < 0 => format!("+{}", compact(-s)),
            Some(s) => compact(s),
            None => String::new(),
        },
        "paused" if st.paused > 0 => compact(st.paused),
        // away: the icon says it (APP-2a); a frozen countdown beside it would only mislead
        "paused" | "off-hours" | "held" | "away" => String::new(),
        _ => compact(st.next),
    }
}

/// Icon states (APP-2). `Working` carries the ring's fill in [`STEPS`] steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Hidden,
    Working(u8),
    Held,
    Paused,
    OffHours,
    Break,
    /// APP-2a: away. The canopy is [`DOTS`] dots, lit one by one as the away time comes to a fresh start, and a
    /// small "z" rests beside it; all lit, the ring closes (a fresh start when you're back).
    Away(u8),
}

pub const STEPS: u8 = 48;
pub const DOTS: u8 = 12;
/// 18 pt at 2×.
const SIZE: usize = 36;

impl Icon {
    pub fn of(st: &Status, mode: MenuBar) -> Icon {
        // With "time only" the icon still shows when there is no time to show.
        if mode == MenuBar::Time && !title(st, mode).is_empty() {
            return Icon::Hidden;
        }
        match st.phase.as_str() {
            "break" => Icon::Break,
            "held" => Icon::Held,
            "paused" => Icon::Paused,
            "off-hours" => Icon::OffHours,
            // (a break that ended while you were away: already fresh)
            "away" => Icon::Away(st.away_for.map_or(DOTS, |secs| {
                let done = secs as f64 / st.fresh_at.max(1) as f64;
                (done.clamp(0.0, 1.0) * f64::from(DOTS)).floor() as u8
            })),
            _ => {
                let done = 1.0 - st.next as f64 / st.interval.max(1) as f64;
                Icon::Working((done.clamp(0.0, 1.0) * f64::from(STEPS)).round() as u8)
            }
        }
    }

    pub fn image(self) -> Image<'static> {
        Image::new_owned(self.render(), SIZE as u32, SIZE as u32)
    }

    /// Draw the mark (design/: a chautari, its canopy a ring) as a template image: black with alpha.
    fn render(self) -> Vec<u8> {
        let k = SIZE as f64 / 24.0; // viewBox units → px
        let w = 1.6 * k / 2.0; // half stroke
        let p = |x: f64, y: f64| (x * k, y * k);
        let (cx, cy, r) = (12.0 * k, 9.0 * k, 6.0 * k);
        let base = [
            (p(12.0, 15.0), p(12.0, 18.5)),
            (p(8.0, 18.5), p(16.0, 18.5)),
            (p(5.0, 21.5), p(19.0, 21.5)),
            (p(8.0, 18.5), p(7.0, 21.5)),
            (p(16.0, 18.5), p(17.0, 21.5)),
        ];
        let dim = if self == Icon::OffHours { 0.45 } else { 1.0 };
        let mut out = vec![0u8; SIZE * SIZE * 4];
        for py in 0..SIZE {
            for px in 0..SIZE {
                let (x, y) = (px as f64 + 0.5, py as f64 + 0.5);
                let cov = |d: f64, half: f64| (half + 0.5 - d).clamp(0.0, 1.0);
                let mut a: f64 = 0.0;
                for (s, e) in base {
                    a = a.max(cov(seg_dist((x, y), s, e), w));
                }
                let (dx, dy) = (x - cx, y - cy);
                let len = (dx * dx + dy * dy).sqrt();
                let ring = cov((len - r).abs(), w);
                match self {
                    Icon::Working(step) => {
                        a = a.max(ring * 0.35);
                        let frac = f64::from(step) / f64::from(STEPS);
                        if frac > 0.0 {
                            a = a.max(cov(arc_dist((x, y), (cx, cy), r, frac), w));
                        }
                    }
                    Icon::Held => {
                        a = a.max(ring).max(cov(len, 1.7 * k));
                    }
                    Icon::Paused => {
                        a = a.max(ring * 0.35);
                        for bx in [10.6, 13.4] {
                            a = a.max(cov(seg_dist((x, y), p(bx, 7.0), p(bx, 11.0)), w));
                        }
                    }
                    Icon::Break => a = a.max(cov(len, r + w)),
                    Icon::Away(lit) if lit >= DOTS => a = a.max(ring).max(zed(x, y, k)),
                    Icon::Away(lit) => {
                        let dot = 1.15 * k;
                        for i in 0..DOTS {
                            let t = std::f64::consts::TAU * f64::from(i) / f64::from(DOTS);
                            let (ex, ey) = (cx + r * t.sin(), cy - r * t.cos());
                            let d = ((x - ex).powi(2) + (y - ey).powi(2)).sqrt();
                            a = a.max(cov(d, dot) * if i < lit { 1.0 } else { 0.32 });
                        }
                        a = a.max(zed(x, y, k));
                    }
                    Icon::OffHours | Icon::Hidden => a = a.max(ring),
                }
                out[(py * SIZE + px) * 4 + 3] = (a * dim * 255.0).round() as u8;
            }
        }
        out
    }
}

/// The resting "z" at the top right of the mark (viewBox 18.6–23 × 0.8–5.2), a thinner stroke than the mark.
fn zed(x: f64, y: f64, k: f64) -> f64 {
    let p = |x: f64, y: f64| (x * k, y * k);
    let half = 1.25 * k / 2.0;
    let strokes = [(p(18.9, 1.2), p(22.6, 1.2)), (p(22.6, 1.2), p(18.9, 4.8)), (p(18.9, 4.8), p(22.6, 4.8))];
    strokes.iter().map(|&(s, e)| (half + 0.5 - seg_dist((x, y), s, e)).clamp(0.0, 1.0)).fold(0.0, f64::max)
}

fn seg_dist(p: (f64, f64), a: (f64, f64), b: (f64, f64)) -> f64 {
    let (vx, vy) = (b.0 - a.0, b.1 - a.1);
    let t = (((p.0 - a.0) * vx + (p.1 - a.1) * vy) / (vx * vx + vy * vy)).clamp(0.0, 1.0);
    ((p.0 - a.0 - t * vx).powi(2) + (p.1 - a.1 - t * vy).powi(2)).sqrt()
}

/// Distance to an arc of the circle (`c`, `r`) running clockwise from 12 o'clock over `frac` of a turn.
fn arc_dist(p: (f64, f64), c: (f64, f64), r: f64, frac: f64) -> f64 {
    let (dx, dy) = (p.0 - c.0, p.1 - c.1);
    let ring = ((dx * dx + dy * dy).sqrt() - r).abs();
    if frac >= 1.0 {
        return ring;
    }
    let tau = std::f64::consts::TAU;
    let angle = dx.atan2(-dy).rem_euclid(tau); // 0 at the top, clockwise
    if angle <= frac * tau {
        return ring;
    }
    let end = frac * tau;
    let start_pt = (c.0, c.1 - r);
    let end_pt = (c.0 + r * end.sin(), c.1 - r * end.cos());
    let d = |q: (f64, f64)| ((p.0 - q.0).powi(2) + (p.1 - q.1).powi(2)).sqrt();
    d(start_pt).min(d(end_pt))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn st(phase: &str, next: i64) -> Status {
        Status { phase: phase.into(), next, interval: 1200, ..Status::default() }
    }

    /// Proves APP-2 AC1.
    #[test]
    fn titles_are_compact() {
        assert_eq!(title(&st("working", 754), MenuBar::IconTime), "13m");
        assert_eq!(title(&st("working", 45), MenuBar::IconTime), "45s");
        assert_eq!(title(&st("working", 754), MenuBar::Icon), "");
        assert_eq!(title(&Status { break_left: Some(-75), ..st("break", 0) }, MenuBar::IconTime), "+2m");
        assert_eq!(title(&Status { paused: -1, ..st("paused", 0) }, MenuBar::IconTime), "");
        assert_eq!(title(&Status { paused: 1800, ..st("paused", 0) }, MenuBar::IconTime), "30m");
        // until I'm back counts up, like overtime
        assert_eq!(title(&Status { break_left: Some(-600), ..st("break", 0) }, MenuBar::IconTime), "+10m");
    }

    /// Proves APP-4 AC1.
    #[test]
    fn menu_lists_your_break_types() {
        let mut s = Settings::default();
        s.break_types[2].on = false;
        let m = MenuModel::of(&s, &Status::default());
        let labels: Vec<_> = m.types.iter().map(|(id, l)| format!("{id} {l}")).collect();
        assert_eq!(
            labels,
            ["type:lunch Lunch · 45 min", "type:walk Walk · 15 min", "type:stepping-out Stepping out · until I'm back"]
        );
        assert_eq!(
            (spoken(20), spoken(300), spoken(5400), spoken(90)),
            ("20 s".into(), "5 min".into(), "1 h 30 min".into(), "1 min 30 s".into())
        );
        let st = Status {
            ready: Some(sustau_core::engine::ReadyView {
                id: "lunch".into(),
                name: "Lunch".into(),
                icon: "fork".into(),
            }),
            ..Status::default()
        };
        assert_ne!(MenuModel::of(&s, &st), m, "a reminder changes the menu");
    }

    /// Proves SMP-9 AC2.
    #[test]
    fn the_hold_shows_in_the_tooltip_and_menu() {
        let zoom = Some("Microphone in use · Zoom".to_string());
        assert_eq!(tooltip(&st("working", 600)), "sustau");
        let holding = Status { holding: zoom.clone(), ..st("working", 600) };
        assert_eq!(tooltip(&holding), "sustau · Holding breaks · Microphone in use · Zoom");
        let held = Status { held: zoom.clone(), holding: zoom.clone(), ..st("held", 0) };
        assert_eq!(reason(&held).as_deref(), Some("Break waiting · Microphone in use · Zoom"));
        assert_eq!(reason(&Status { holding: zoom, ..st("paused", 0) }), None);
        let s = Settings::default();
        assert_eq!(MenuModel::of(&s, &holding).holding.as_deref(), Some("Holding breaks · Microphone in use · Zoom"));
        assert_ne!(MenuModel::of(&s, &holding), MenuModel::of(&s, &st("working", 600)), "a hold changes the menu");
    }

    /// Proves APP-2 AC2.
    #[test]
    fn icon_states() {
        assert_eq!(Icon::of(&st("working", 1200), MenuBar::IconTime), Icon::Working(0));
        assert_eq!(Icon::of(&st("working", 600), MenuBar::IconTime), Icon::Working(STEPS / 2));
        assert_eq!(Icon::of(&st("working", 600), MenuBar::Time), Icon::Hidden);
        assert_eq!(Icon::of(&Status { paused: -1, ..st("paused", 0) }, MenuBar::Time), Icon::Paused);
        // drawn: something opaque on the ring, nothing in the corners
        let px = Icon::Break.render();
        let alpha = |x: usize, y: usize| px[(y * SIZE + x) * 4 + 3];
        assert_eq!(alpha(0, 0), 0);
        assert_eq!(alpha(SIZE / 2, (9.0 * SIZE as f64 / 24.0) as usize), 255);
        // SUSTAU_DUMP_ICONS=<dir>: write each state's alpha bytes (36×36) to look at.
        if let Some(dir) = std::env::var_os("SUSTAU_DUMP_ICONS") {
            let states = [
                ("working-0", Icon::Working(0)),
                ("working-12", Icon::Working(12)),
                ("working-36", Icon::Working(36)),
                ("held", Icon::Held),
                ("paused", Icon::Paused),
                ("off-hours", Icon::OffHours),
                ("break", Icon::Break),
                ("away-0", Icon::Away(0)),
                ("away-5", Icon::Away(5)),
                ("away-12", Icon::Away(DOTS)),
            ];
            for (name, icon) in states {
                let a: Vec<u8> = icon.render().chunks(4).map(|p| p[3]).collect();
                std::fs::write(std::path::Path::new(&dir).join(format!("{name}.a")), a).unwrap();
            }
        }
        let half = Icon::Working(STEPS / 2).render();
        let right = half[((9 * SIZE / 24 * SIZE) + (18 * SIZE / 24)) * 4 + 3];
        let left = half[((9 * SIZE / 24 * SIZE) + (6 * SIZE / 24)) * 4 + 3];
        assert!(right > 200 && left < 120, "ring half filled clockwise: right {right}, left {left}");
    }

    /// Proves APP-2a AC1.
    #[test]
    fn away_shows_rest_and_how_close_a_fresh_start_is() {
        let away = |secs: Option<i64>| Status { away_for: secs, fresh_at: 180, ..st("away", 754) };
        assert_eq!(title(&away(Some(60)), MenuBar::IconTime), "", "no frozen countdown");
        assert_eq!(Icon::of(&away(Some(60)), MenuBar::IconTime), Icon::Away(4));
        assert_eq!(Icon::of(&away(Some(14)), MenuBar::IconTime), Icon::Away(0));
        assert_eq!(Icon::of(&away(Some(900)), MenuBar::IconTime), Icon::Away(DOTS), "a fresh start is earned");
        assert_eq!(Icon::of(&away(None), MenuBar::IconTime), Icon::Away(DOTS), "a break ended while away");
        assert_eq!(Icon::of(&away(Some(60)), MenuBar::Time), Icon::Away(4), "time only still shows it");
        // drawn: the z in the top right, a lit dot at 12 o'clock, an unlit one at 6
        let px = Icon::Away(1).render();
        let alpha = |vx: f64, vy: f64| {
            px[((vy * SIZE as f64 / 24.0) as usize * SIZE + (vx * SIZE as f64 / 24.0) as usize) * 4 + 3]
        };
        assert!(alpha(20.7, 1.2) > 200, "the z");
        assert!(alpha(12.0, 3.0) > 200 && (40..120).contains(&alpha(6.0, 9.0)), "dots lit clockwise");
        assert!(Icon::Working(0).render()[((SIZE / 24) * SIZE + 20 * SIZE / 24) * 4 + 3] == 0, "no z when working");
    }
}
