//! Online Model workspace: embeds a web URL in the CAD content slot (not over chrome/Home).

use egui::{Color32, Rect, Sense, Ui, pos2, vec2};

use crate::SolveApp;

pub const TAB: &str = "ONLINE_MODEL";
pub const DEFAULT_URL: &str = "https://www.baidu.com";

#[derive(Clone, Debug)]
pub struct State {
    pub design_tab: String,
    pub url: String,
    /// CAD-slot rect for the native webview host (points, window space). Always the content
    /// area under the URL bar when this workspace is drawn — menus only park the HWND.
    pub content_rect: Option<Rect>,
    /// Bumped when Reload is clicked so the host navigates even if the URL string is unchanged.
    pub reload_nonce: u64,
}

impl Default for State {
    fn default() -> Self {
        State { design_tab: "MODEL".into(), url: DEFAULT_URL.into(), content_rect: None, reload_nonce: 0 }
    }
}

pub fn active(app: &SolveApp) -> bool {
    app.ui.tab == TAB
}

pub fn enter(app: &mut SolveApp, on: bool) -> Result<(), String> {
    if on {
        if app.session.active_sketch.is_some() || app.tool.is_some() || app.dialog.is_some() || app.file_load.busy() {
            return Err(crate::i18n::tr("render.error_finish_operation").into());
        }
        if crate::render_workspace::active(app) {
            crate::render_workspace::enter(app, false)?;
        }
        if crate::manufacture_workspace::active(app) {
            crate::manufacture_workspace::enter(app, false)?;
        }
        if crate::simulation_workspace::active(app) {
            crate::simulation_workspace::enter(app, false)?;
        }
        if !active(app) {
            if !crate::workspace::render_tab(&app.ui.tab)
                && app.ui.tab != crate::manufacture_workspace::TAB
                && app.ui.tab != crate::simulation_workspace::TAB
            {
                app.online_model_workspace.design_tab = app.ui.tab.clone();
            }
            if app.online_model_workspace.url.trim().is_empty() {
                app.online_model_workspace.url = DEFAULT_URL.into();
            }
            app.ui.tab = TAB.into();
        }
        app.home.open = false;
    } else if active(app) {
        app.online_model_workspace.content_rect = None;
        app.ui.tab = app.online_model_workspace.design_tab.clone();
        if app.ui.tab.is_empty()
            || crate::workspace::render_tab(&app.ui.tab)
            || app.ui.tab == crate::manufacture_workspace::TAB
            || app.ui.tab == crate::simulation_workspace::TAB
            || app.ui.tab == TAB
        {
            app.ui.tab = "MODEL".into();
        }
    }
    app.viewport.hover = None;
    app.cam_anim = None;
    Ok(())
}

/// Draw Online Model chrome; publish the CAD-slot rect for the native host.
pub fn show(app: &mut SolveApp, ui: &mut Ui) {
    // Esc leaves Online Model so a covering webview can never trap the user.
    if ui.input(|i| i.key_pressed(egui::Key::Escape)) && app.viewport.context_menu.is_none() && app.dialog.is_none() {
        let _ = enter(app, false);
        return;
    }

    let t = crate::theme::Tokens::get();
    let full = ui.max_rect();
    // Same inset as Manufacture/Simulation: below floating stage bar only — never over chrome.
    let page = crate::shell::panel_bounds(app, full);
    ui.painter().rect_filled(full, 0.0, t.panel);
    if !page.is_positive() {
        app.online_model_workspace.content_rect = None;
        return;
    }

    let bar_h = 36.0;
    let bar = Rect::from_min_size(page.min, vec2(page.width(), bar_h));
    ui.painter().rect_filled(bar, 0.0, t.panel_header);
    ui.painter().hline(bar.x_range(), bar.bottom(), egui::Stroke::new(1.0, t.border));

    let mut url = app.online_model_workspace.url.clone();
    let pad = 8.0;
    let reload_w = 72.0;
    let edit = Rect::from_min_max(pos2(bar.left() + pad, bar.top() + 6.0), pos2(bar.right() - pad - reload_w - pad, bar.bottom() - 6.0));
    let mut edit_ui = ui.new_child(egui::UiBuilder::new().max_rect(edit).id_salt("online_model_url"));
    let resp = edit_ui.add(egui::TextEdit::singleline(&mut url).desired_width(edit.width()).hint_text("https://"));
    if resp.lost_focus() || (resp.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))) {
        let trimmed = url.trim();
        app.online_model_workspace.url = if trimmed.is_empty() {
            DEFAULT_URL.into()
        } else if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
            trimmed.to_string()
        } else {
            format!("https://{trimmed}")
        };
    } else {
        app.online_model_workspace.url = url;
    }

    let reload = Rect::from_min_size(pos2(bar.right() - pad - reload_w, bar.top() + 6.0), vec2(reload_w, bar_h - 12.0));
    let rresp = ui.interact(reload, ui.scope_id().with("online_model_reload"), Sense::click());
    ui.painter().rect_filled(reload, t.radius_sm, if rresp.hovered() { t.accent.gamma_multiply(0.85) } else { t.accent });
    let label = crate::i18n::tr("ui.online_model_reload");
    let galley = ui.painter().layout_no_wrap(label.to_string(), egui::FontId::proportional(t.font_small), t.on_accent);
    ui.painter().galley(reload.center() - galley.size() * 0.5, galley, t.on_accent);
    if rresp.clicked() {
        if app.online_model_workspace.url.trim().is_empty() {
            app.online_model_workspace.url = DEFAULT_URL.into();
        }
        app.online_model_workspace.reload_nonce = app.online_model_workspace.reload_nonce.wrapping_add(1);
    }

    // This rect is the CAD replacement slot. Always publish it while Online Model is shown;
    // the host parks the HWND when menus are open (no "loading" flash).
    let content = Rect::from_min_max(pos2(page.left(), bar.bottom()), page.max);
    // Dark CAD-slot under the native HWND. Do not flash "loading" when menus park the webview.
    ui.painter().rect_filled(content, 0.0, Color32::from_rgb(0x12, 0x16, 0x1c));
    #[cfg(not(target_os = "windows"))]
    if app.viewport.context_menu.is_none() {
        let hint = crate::i18n::tr("ui.online_model_embed_hint");
        let galley = ui.painter().layout(
            hint.to_string(),
            egui::FontId::proportional(t.font_body),
            t.text_dim,
            content.width() - 32.0,
        );
        ui.painter().galley(
            content.center() - egui::vec2(galley.size().x * 0.5, galley.size().y * 0.5),
            galley,
            t.text_dim,
        );
    }
    crate::scenario::publish_rect("online_model:content", content);
    app.online_model_workspace.content_rect = content.is_positive().then_some(content);
}

pub(crate) fn stage_bar(app: &mut SolveApp, ui: &mut Ui, rect: Rect) {
    crate::scenario::publish_rect("online_model:stage_bar", rect);
    crate::ui_kit::StageBar::workspace(ui, rect, "web", app.tr_label("Online Model"), app.tr("ui.ribbon_workspace"));
}
