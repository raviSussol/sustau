//! Windows: floating surfaces hosted by the native layer, and the regular app window.

use sustau_platform::{Surface, platform};
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};

/// Create a hidden web view and hand it to the native layer, which re-parents it into a
/// non-activating glass panel. `view` tells the UI bundle which surface to render.
pub fn create(
    app: &AppHandle,
    label: &str,
    view: &str,
    surface: Surface,
    index: i32,
    w: f64,
    h: f64,
) -> tauri::Result<()> {
    let win = WebviewWindowBuilder::new(app, label, WebviewUrl::App("index.html".into()))
        .initialization_script(format!("window.__SUSTAU_VIEW__ = {view:?};"))
        .inner_size(w, h)
        .decorations(false)
        .transparent(true)
        .visible(false)
        .focused(false)
        .skip_taskbar(true)
        .shadow(false)
        // One click = focus + press: the first click on an unfocused panel reaches the button too.
        .accept_first_mouse(true)
        .build()?;
    // SAFETY: `with_webview` runs on the main thread and hands us Tauri's live WKWebView.
    win.with_webview(move |wv| unsafe { platform().adopt(wv.inner(), surface, index, w, h) })?;
    Ok(())
}

pub const PAGES: [&str; 13] = [
    "today",
    "week",
    "general",
    "breaks",
    "alerts",
    "screen",
    "sounds",
    "check-ins",
    "smart",
    "discipline",
    "data",
    "about",
    // the hidden debug page (⌥-click the panel's ring)
    "debug",
];

/// The app window (Activity + Settings). Created on first use, then hidden on close and reused.
/// The app menu (shown while the window is open): Tauri's default, except for our own items, whose events the tray's
/// menu handler gets too (so they reach `commands::act` once):
/// - *About sustau*, `about`, opens Settings › About in place of the native About dialog (APP-13);
/// - *Quit sustau* (⌘Q), `app-quit`, so it can ask first (APP-12). Logging out or shutting down doesn't go through it;
/// - the Help menu's links, `link:<name>` (APP-13), and *Check for Updates…*, `check-updates` (APP-14).
pub fn app_menu(app: &AppHandle) -> tauri::Result<()> {
    use sustau_core::i18n::t;
    use sustau_core::links::Link;
    use tauri::menu::{HELP_SUBMENU_ID, Menu, MenuItem, MenuItemKind, PredefinedMenuItem};
    let lang = app.state::<crate::state::AppState>().lang();
    let menu = Menu::default(app)?;
    if let Some(MenuItemKind::Submenu(sustau)) = menu.items()?.into_iter().next() {
        let quit = sustau.items()?.len().saturating_sub(1); // the default's last item is Quit
        sustau.remove_at(quit)?;
        sustau.append(&MenuItem::with_id(app, "app-quit", t(lang, "menu.quit", &[]), true, Some("CmdOrCtrl+Q"))?)?;
        sustau.remove_at(0)?; // the default's first item is the native About
        sustau.insert(&MenuItem::with_id(app, "about", t(lang, "menu.about", &[]), true, None::<&str>)?, 0)?;
    }
    if let Some(MenuItemKind::Submenu(help)) = menu.get(HELP_SUBMENU_ID) {
        for link in Link::ALL {
            if link.starts_group() {
                help.append(&PredefinedMenuItem::separator(app)?)?;
            }
            let label = link.label().render(lang);
            help.append(&MenuItem::with_id(app, format!("link:{}", link.name()), label, true, None::<&str>)?)?;
        }
        help.append(&PredefinedMenuItem::separator(app)?)?;
        help.append(&MenuItem::with_id(app, "check-updates", t(lang, "menu.checkUpdates", &[]), true, None::<&str>)?)?;
    }
    app.set_menu(menu)?;
    Ok(())
}

pub fn open_window(app: &AppHandle, page: &str) {
    let page = if PAGES.contains(&page) { page } else { "today" };
    let win = match app.get_webview_window("main") {
        Some(w) => {
            let _ = w.emit("goto", page);
            w
        }
        None => {
            let b = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
                .initialization_script(format!("window.__SUSTAU_VIEW__ = \"main\"; window.__SUSTAU_PAGE__ = {page:?};"))
                .title("sustau")
                .inner_size(940.0, 660.0)
                .min_inner_size(820.0, 560.0)
                .background_color(tauri::window::Color(20, 24, 44, 255))
                .visible(false)
                .center();
            #[cfg(target_os = "macos")]
            let b = b.title_bar_style(tauri::TitleBarStyle::Overlay).hidden_title(true);
            match b.build() {
                Ok(w) => w,
                Err(e) => {
                    eprintln!("[window] {e}");
                    return;
                }
            }
        }
    };
    present(app, &win);
}

/// Show the app window in front. While it's open sustau is an ordinary app, in the Dock and the ⌘Tab
/// switcher, so it's easy to get back to from other apps; [`crate::commands::hide_main`] makes it a
/// menu-bar-only app again.
pub fn present(app: &AppHandle, win: &tauri::WebviewWindow) {
    #[cfg(target_os = "macos")]
    let _ = app.set_activation_policy(tauri::ActivationPolicy::Regular);
    #[cfg(not(target_os = "macos"))]
    let _ = app;
    let _ = win.unminimize();
    let _ = win.show();
    // it's only sent the status while it's visible (runner `show`)
    if let Some(st) = app.try_state::<crate::state::AppState>() {
        let _ = app.emit_to("main", "status", st.status().clone());
    }
    let _ = win.set_focus(); // the user asked for it, so taking focus is expected here
}
