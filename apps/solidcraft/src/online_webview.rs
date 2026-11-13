//! Native WebView2 child host for the Online Model workspace (Windows).
//! Replaces only the CAD content rect — never the app bar, stage bar, or Home/menus.

#![cfg(target_os = "windows")]

use solidcraft_ui_egui::SolveApp;
use wry::{Rect as WryRect, WebView, WebViewBuilder};

pub struct OnlineWebview {
    webview: Option<WebView>,
    loaded_url: String,
    applied_reload: u64,
    last_bounds: Option<(i32, i32, i32, i32)>,
}

impl Default for OnlineWebview {
    fn default() -> Self {
        Self { webview: None, loaded_url: String::new(), applied_reload: 0, last_bounds: None }
    }
}

impl OnlineWebview {
    pub fn sync(&mut self, app: &SolveApp, ctx: &egui::Context, frame: &eframe::Frame) {
        // Home / dialogs take the whole window; tear the HWND down so it cannot cover them.
        let show = solidcraft_ui_egui::online_model_workspace::active(app) && !app.home.open && app.dialog.is_none();
        let url = app.online_model_workspace.url.clone();
        let reload = app.online_model_workspace.reload_nonce;
        let content = app.online_model_workspace.content_rect.filter(|r| r.is_positive() && r.is_finite());

        if !show || url.trim().is_empty() {
            self.close();
            return;
        }

        // Workspace / context menus are egui layers above the CAD slot — park the HWND so clicks reach them.
        if app.viewport.context_menu.is_some() || content.is_none() {
            self.park();
            return;
        }
        let content = content.expect("checked above");
        let ppp = ctx.pixels_per_point().max(0.5);
        let x = (content.min.x * ppp).round() as i32;
        let y = (content.min.y * ppp).round() as i32;
        let w = (content.width() * ppp).round().max(1.0) as i32;
        let h = (content.height() * ppp).round().max(1.0) as i32;
        let bounds = (x, y, w, h);

        if self.webview.is_none() {
            match WebViewBuilder::new().with_url(&url).with_bounds(to_wry_rect(bounds)).with_devtools(false).build_as_child(frame) {
                Ok(wv) => {
                    self.webview = Some(wv);
                    self.loaded_url = url;
                    self.applied_reload = reload;
                    self.last_bounds = Some(bounds);
                }
                Err(e) => log::warn!("online model webview: {e}"),
            }
            return;
        }

        if self.loaded_url != url || self.applied_reload != reload {
            if let Some(wv) = &self.webview
                && let Err(e) = wv.load_url(&url)
            {
                log::warn!("online model navigate: {e}");
            }
            self.loaded_url = url;
            self.applied_reload = reload;
        }
        if self.last_bounds != Some(bounds) {
            if let Some(wv) = &self.webview
                && let Err(e) = wv.set_bounds(to_wry_rect(bounds))
            {
                log::warn!("online model bounds: {e}");
            }
            self.last_bounds = Some(bounds);
        }
    }

    /// Move the child HWND off-screen so egui menus/Home receive input without destroying the session.
    fn park(&mut self) {
        if self.webview.is_none() {
            return;
        }
        // Far off-screen (not 0,0): a 1×1 HWND in the corner can still steal chrome clicks.
        let parked = (-10_000, -10_000, 1, 1);
        if self.last_bounds == Some(parked) {
            return;
        }
        if let Some(wv) = &self.webview {
            if let Err(e) = wv.set_bounds(to_wry_rect(parked)) {
                log::warn!("online model park: {e}");
                return;
            }
            self.last_bounds = Some(parked);
        }
    }

    pub fn close(&mut self) {
        self.webview = None;
        self.loaded_url.clear();
        self.applied_reload = 0;
        self.last_bounds = None;
    }
}

fn to_wry_rect(bounds: (i32, i32, i32, i32)) -> WryRect {
    use dpi::{PhysicalPosition, PhysicalSize};
    let (x, y, w, h) = bounds;
    WryRect { position: PhysicalPosition::new(x, y).into(), size: PhysicalSize::new(w as u32, h as u32).into() }
}
