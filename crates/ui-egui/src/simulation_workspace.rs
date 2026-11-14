//! Process simulation workspace — Creality-style 2.5D preview (layer + step scrubbing).
//! Fork hybrid CAM; not FEA.

use egui::{Color32, Rect, Sense, Stroke, pos2, vec2};
use serde_json::{Value, json};

use crate::{
    SolveApp,
    ui_kit::{self, StageAction},
};

pub const TAB: &str = "SIMULATION";

/// WAAM deposit path / torch rod (screen).
pub const WAAM_ROD: Color32 = Color32::from_rgb(0xe0, 0x3e, 0x3e);
/// CNC mill path / tool rod (screen).
pub const CNC_ROD: Color32 = Color32::from_rgb(0x3d, 0x8b, 0xff);
pub const RAPID_ROD: Color32 = Color32::from_rgb(0x9a, 0x9a, 0xaa);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Play,
    Collision,
    Results,
}

impl Stage {
    pub const ALL: [Stage; 3] = [Stage::Play, Stage::Collision, Stage::Results];

    pub fn key(self) -> &'static str {
        match self {
            Stage::Play => "play",
            Stage::Collision => "collision",
            Stage::Results => "results",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Stage::Play => "ui.cam_sim_stage_play",
            Stage::Collision => "ui.cam_sim_stage_collision",
            Stage::Results => "ui.cam_sim_stage_results",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "play" => Some(Stage::Play),
            "collision" => Some(Stage::Collision),
            "results" => Some(Stage::Results),
            _ => None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct State {
    pub stage: Stage,
    pub design_tab: String,
    pub last_collision: Option<Value>,
    /// Highest layer index shown in the 2.5D preview (`None` = all layers).
    pub max_layer: Option<u32>,
    /// When true, toolpath and solid are clipped to the simulation cursor (progress scrub).
    pub clip_to_progress: bool,
    /// Last sim cursor (mm) at which as-built stock was rebuilt — throttle progressive updates.
    pub last_as_built_s: f64,
}

impl Default for State {
    fn default() -> Self {
        State {
            stage: Stage::Play,
            design_tab: "MODEL".into(),
            last_collision: None,
            max_layer: None,
            clip_to_progress: true,
            last_as_built_s: -1.0,
        }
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
        if crate::online_model_workspace::active(app) {
            crate::online_model_workspace::enter(app, false)?;
        }
        if !active(app) {
            if !crate::workspace::render_tab(&app.ui.tab)
                && app.ui.tab != crate::manufacture_workspace::TAB
                && app.ui.tab != crate::online_model_workspace::TAB
            {
                app.simulation_workspace.design_tab = app.ui.tab.clone();
            }
            app.ui.tab = TAB.into();
        }
        app.simulation_workspace.stage = Stage::Play;
        app.simulation_workspace.clip_to_progress = true;
        app.simulation_workspace.last_as_built_s = -1.0;
        // Start preview at the beginning of the merged path.
        let _ = app.run("cam.sim.seek", json!({"s": 0.0}));
        sync_layer_cap(app);
        sync_as_built_to_progress(app, true);
        crate::cam_workspace::enter_plate(app);
    } else if active(app) {
        app.ui.tab = app.simulation_workspace.design_tab.clone();
        if app.ui.tab.is_empty()
            || crate::workspace::render_tab(&app.ui.tab)
            || app.ui.tab == crate::manufacture_workspace::TAB
            || app.ui.tab == crate::online_model_workspace::TAB
            || app.ui.tab == TAB
        {
            app.ui.tab = "MODEL".into();
        }
        crate::cam_workspace::leave_plate(app);
    }
    app.viewport.hover = None;
    app.cam_anim = None;
    Ok(())
}

/// Dedicated Simulation / Preview page (not Design CAD).
pub fn show(app: &mut SolveApp, ui: &mut egui::Ui) {
    crate::cam_workspace::show_page(
        app,
        ui,
        |app, ui| {
            crate::cam_workspace::machine_dock(app, ui);
            ui.add_space(10.0);
            legend(ui, app);
        },
        |app, ui| panel(app, ui),
    );
}

pub fn select_stage(app: &mut SolveApp, key: &str) {
    if let Some(stage) = Stage::from_key(key) {
        app.simulation_workspace.stage = stage;
    }
}

pub(crate) fn tick(app: &mut SolveApp, dt: f64) {
    if !active(app) {
        return;
    }
    let path = app.session.cam.merged_toolpath();
    let before = app.session.cam.sim.cursor;
    app.session.cam.sim.tick(dt, &path);
    if (app.session.cam.sim.cursor - before).abs() > 1e-9 {
        app.session.revision = app.session.revision.wrapping_add(1);
        // Keep the layer slider aligned with the tip while playing.
        if let Some((_, _, Some(layer), _)) = path.at_length(app.session.cam.sim.cursor) {
            app.simulation_workspace.max_layer = Some(layer);
        }
        sync_as_built_to_progress(app, false);
    }
}

/// Rebuild progressive as-built stock so the viewport mesh tracks WAAM grow / CNC carve.
pub(crate) fn sync_as_built_to_progress(app: &mut SolveApp, force: bool) {
    if !app.simulation_workspace.clip_to_progress {
        return;
    }
    let cursor = app.session.cam.sim.cursor;
    let last = app.simulation_workspace.last_as_built_s;
    if !force && (cursor - last).abs() < 0.75 {
        return;
    }
    app.session.cam.rebuild_as_built_until(cursor);
    app.simulation_workspace.last_as_built_s = cursor;
    app.session.revision = app.session.revision.wrapping_add(1);
}

fn sync_layer_cap(app: &mut SolveApp) {
    let max = max_layer_of(app);
    if app.simulation_workspace.max_layer.is_none() {
        app.simulation_workspace.max_layer = max;
    } else if let (Some(cap), Some(m)) = (app.simulation_workspace.max_layer, max) {
        app.simulation_workspace.max_layer = Some(cap.min(m));
    }
}

pub(crate) fn max_layer_of(app: &SolveApp) -> Option<u32> {
    app.session.cam.merged_toolpath().points.iter().filter_map(|w| w.layer).max()
}

/// Peak world-Z reached along the merged path up to the sim cursor (as-built height cue).
pub fn progress_peak_z(app: &SolveApp) -> Option<f64> {
    let path = app.session.cam.merged_toolpath();
    if path.points.is_empty() {
        return None;
    }
    let cum = path.cumulative_lengths();
    let cursor = app.session.cam.sim.cursor;
    let mut z_max = f64::NEG_INFINITY;
    for (i, w) in path.points.iter().enumerate() {
        if cum[i] > cursor + 1e-6 {
            break;
        }
        z_max = z_max.max(w.p.z);
    }
    z_max.is_finite().then_some(z_max)
}

/// Hide the design CAD body during progressive sim — the as-built height-field mesh is drawn
/// instead so WAAM grow / CNC carve stages are visible. At path end, show the full design again.
pub fn progress_preview_clip(app: &SolveApp) -> Option<[f32; 4]> {
    if !active(app) || !app.simulation_workspace.clip_to_progress {
        return None;
    }
    let path = app.session.cam.merged_toolpath();
    if path.points.len() < 2 {
        return None;
    }
    let total = path.length();
    if total <= 1e-9 || app.session.cam.sim.cursor >= total - 1e-6 {
        return None;
    }
    // Clip CAD to just above the bed so only the progressive as-built overlay remains visible.
    let z0 = app
        .session
        .cam
        .setup
        .as_ref()
        .map(|s| s.stock.min.z)
        .or_else(|| progress_peak_z(app))
        .unwrap_or(0.0);
    Some([0.0, 0.0, 1.0, (z0 - 0.05) as f32])
}

/// True when simulation should draw the progressive as-built solid instead of full CAD.
pub fn show_progressive_as_built(app: &SolveApp) -> bool {
    active(app)
        && app.simulation_workspace.clip_to_progress
        && app.session.cam.merged_toolpath().points.len() >= 2
        && {
            let total = app.session.cam.merged_toolpath().length();
            total > 1e-9 && app.session.cam.sim.cursor < total - 1e-6
        }
}

/// Op id owning the waypoint under the simulation cursor.
pub fn current_op_id(app: &SolveApp) -> Option<u64> {
    let path = app.session.cam.merged_toolpath();
    if path.points.is_empty() {
        return None;
    }
    let cum = path.cumulative_lengths();
    let cursor = app.session.cam.sim.cursor;
    let mut op = path.points.first().and_then(|w| w.op_id);
    for (i, w) in path.points.iter().enumerate() {
        if cum[i] > cursor + 1e-6 {
            break;
        }
        if w.op_id.is_some() {
            op = w.op_id;
        }
    }
    op
}

/// Seek simulation cursor to the end of `layer` (or path start when None).
fn seek_to_layer(app: &mut SolveApp, layer: Option<u32>) {
    let path = app.session.cam.merged_toolpath();
    if path.points.is_empty() {
        return;
    }
    let cum = path.cumulative_lengths();
    let mut s = 0.0;
    if let Some(layer) = layer {
        for (i, w) in path.points.iter().enumerate() {
            if w.layer.map(|l| l <= layer).unwrap_or(true) {
                s = cum[i];
            }
        }
    }
    let _ = app.run("cam.sim.seek", json!({"s": s}));
    sync_as_built_to_progress(app, true);
}

fn seek_to_op(app: &mut SolveApp, op_id: u64) {
    let path = app.session.cam.merged_toolpath();
    if path.points.is_empty() {
        return;
    }
    let cum = path.cumulative_lengths();
    let mut s = 0.0;
    for (i, w) in path.points.iter().enumerate() {
        if w.op_id == Some(op_id) {
            s = cum[i];
            break;
        }
    }
    let _ = app.run("cam.sim.seek", json!({"s": s}));
    if let Some((_, _, layer, _)) = path.at_length(s) {
        app.simulation_workspace.max_layer = layer.or(app.simulation_workspace.max_layer);
    }
    let _ = app.run("cam.op.select", json!({"id": op_id}));
    sync_as_built_to_progress(app, true);
}

pub(crate) fn stage_bar(app: &mut SolveApp, ui: &mut egui::Ui, rect: Rect) {
    crate::scenario::publish_rect("simulation:stage_bar", rect);
    let labels: Vec<_> = Stage::ALL.iter().map(|s| app.tr(s.label()).to_string()).collect();
    let selected = Stage::ALL.iter().position(|s| *s == app.simulation_workspace.stage).unwrap_or(0);
    let playing = matches!(app.session.cam.sim.status, solidcraft_engine::cam_lib::SimStatus::Playing);
    let actions = [
        StageAction {
            icon: Some(if playing { "pause" } else { "play" }),
            label: app.tr_label(if playing { "Pause" } else { "Play" }),
            enabled: true,
            primary: true,
            reason: None,
        },
        StageAction { icon: Some("export"), label: app.tr_label("Reset"), enabled: true, primary: false, reason: None },
    ];
    let choice = ui_kit::StageBar::row(ui, rect, false, |ui| {
        ui_kit::StageBar::header(ui, selected, &labels.iter().map(String::as_str).collect::<Vec<_>>(), &actions)
    });
    if let Some(choice) = choice {
        if let Some(stage) = choice.stage.and_then(|i| Stage::ALL.get(i)) {
            select_stage(app, stage.key());
        }
        if choice.action == Some(0) {
            if playing {
                let _ = app.run("cam.sim.pause", json!({}));
            } else {
                let _ = app.run("cam.sim.play", json!({}));
            }
        }
        if choice.action == Some(1) {
            let _ = app.run("cam.sim.seek", json!({"s": 0.0}));
            sync_layer_cap(app);
            sync_as_built_to_progress(app, true);
        }
    }
    let split = (rect.top() + ui_kit::StageBar::HEADER_HEIGHT).min(rect.bottom());
    ui_kit::StageBar::row(ui, Rect::from_min_max(egui::pos2(rect.left(), split), rect.max), true, |ui| {
        panel(app, ui);
    });
}

fn panel(app: &mut SolveApp, ui: &mut egui::Ui) {
    ui.add_space(8.0);
    match app.simulation_workspace.stage {
        Stage::Play => play_panel(app, ui),
        Stage::Collision => collision_panel(app, ui),
        Stage::Results => results_panel(app, ui),
    }
}

fn play_panel(app: &mut SolveApp, ui: &mut egui::Ui) {
    ui.label(app.tr("ui.cam_sim_play_hint"));
    let clip_label = app.tr("ui.cam_sim_clip_progress").to_string();
    if ui.checkbox(&mut app.simulation_workspace.clip_to_progress, clip_label).changed() {
        app.simulation_workspace.last_as_built_s = -1.0;
        if app.simulation_workspace.clip_to_progress {
            sync_as_built_to_progress(app, true);
        } else {
            let _ = app.run("cam.stock.rebuild", json!({}));
        }
    }

    process_flow_panel(app, ui);

    ui.add_space(8.0);
    let path = app.session.cam.merged_toolpath();
    let total = path.length().max(1.0);
    let mut cursor = app.session.cam.sim.cursor as f32;
    let max = total as f32;
    ui.label(egui::RichText::new(app.tr("ui.cam_sim_steps")).strong());
    if ui.add(egui::Slider::new(&mut cursor, 0.0..=max).text("mm")).changed() {
        let _ = app.run("cam.sim.seek", json!({"s": cursor as f64}));
        if let Some((_, _, layer, _)) = path.at_length(cursor as f64) {
            app.simulation_workspace.max_layer = layer.or(app.simulation_workspace.max_layer);
        }
        sync_as_built_to_progress(app, true);
    }

    let layer_max = max_layer_of(app).unwrap_or(0);
    let mut layer = app.simulation_workspace.max_layer.unwrap_or(layer_max);
    ui.label(egui::RichText::new(app.tr("ui.cam_sim_layer")).strong());
    if ui.add(egui::Slider::new(&mut layer, 0..=layer_max).text("#")).changed() {
        app.simulation_workspace.max_layer = Some(layer);
        seek_to_layer(app, Some(layer));
    }

    ui.horizontal(|ui| {
        if ui.button(app.tr_label("Play")).clicked() {
            let _ = app.run("cam.sim.play", json!({}));
        }
        if ui.button(app.tr_label("Pause")).clicked() {
            let _ = app.run("cam.sim.pause", json!({}));
        }
        if ui.button(app.tr_label("Reset")).clicked() {
            let _ = app.run("cam.sim.seek", json!({"s": 0.0}));
            sync_layer_cap(app);
            sync_as_built_to_progress(app, true);
        }
    });

    if let Some((tip, kind, layer, _)) = path.at_length(app.session.cam.sim.cursor) {
        let z_peak = progress_peak_z(app).unwrap_or(tip.z);
        ui.label(format!(
            "XYZ {:.2} {:.2} {:.2}  ·  {}  ·  L{}  ·  Z:{:.2}",
            tip.x,
            tip.y,
            tip.z,
            match kind {
                solidcraft_engine::cam_lib::MoveKind::Rapid => "Rapid",
                solidcraft_engine::cam_lib::MoveKind::Feed => "CNC",
                solidcraft_engine::cam_lib::MoveKind::Deposit => "WAAM",
            },
            layer.map(|l| l.to_string()).unwrap_or_else(|| "—".into()),
            z_peak
        ));
    }

    ui.add_space(6.0);
    legend(ui, app);
}

/// Right-dock hybrid process timeline: WAAM / CNC ops in order with live params.
fn process_flow_panel(app: &mut SolveApp, ui: &mut egui::Ui) {
    ui.label(egui::RichText::new(app.tr("ui.cam_sim_process_flow")).strong());
    ui.label(egui::RichText::new(app.tr("ui.cam_sim_process_flow_hint")).size(crate::theme::Tokens::get().font_small).color(crate::theme::Tokens::get().text_dim));
    ui.add_space(4.0);

    let ops = app.session.cam.ops.clone();
    if ops.is_empty() {
        ui.label(app.tr("ui.cam_sim_no_ops"));
        return;
    }
    let active_op = current_op_id(app);
    let cursor = app.session.cam.sim.cursor;
    let path = app.session.cam.merged_toolpath();
    let cum = path.cumulative_lengths();
    let mut seek_id = None;

    for (idx, op) in ops.iter().enumerate() {
        let is_waam = matches!(op.kind, solidcraft_engine::cam_lib::OpKind::WaamDeposit);
        let is_mill = matches!(
            op.kind,
            solidcraft_engine::cam_lib::OpKind::MillRough | solidcraft_engine::cam_lib::OpKind::MillFinish
        );
        let badge = if is_waam {
            ("WAAM", WAAM_ROD)
        } else if is_mill {
            ("CNC", CNC_ROD)
        } else {
            (op.kind.as_str(), RAPID_ROD)
        };
        let current = active_op == Some(op.id);
        // Done when every point of this op sits at or before the cursor.
        let mut op_end_s = 0.0_f64;
        let mut has_pts = false;
        for (i, w) in path.points.iter().enumerate() {
            if w.op_id == Some(op.id) {
                has_pts = true;
                op_end_s = cum[i];
            }
        }
        let done = has_pts && op_end_s <= cursor + 1e-6 && !current;

        let fill = if current {
            badge.1.gamma_multiply(0.22)
        } else if done {
            Color32::from_rgb(0x2a, 0x2e, 0x34)
        } else {
            Color32::from_rgb(0x1c, 0x20, 0x26)
        };
        let stroke = if current { badge.1 } else { crate::theme::Tokens::get().border };
        let frame = egui::Frame::NONE
            .fill(fill)
            .stroke(Stroke::new(if current { 1.5 } else { 1.0 }, stroke))
            .corner_radius(6.0)
            .inner_margin(egui::Margin::symmetric(8, 6));
        frame.show(ui, |ui| {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(10.0, 22.0), Sense::hover());
                ui.painter().rect_filled(r, 2.0, badge.1);
                let title = format!("{}. {}  [{}]", idx + 1, op.name, badge.0);
                let resp = ui.selectable_label(current, egui::RichText::new(title).strong());
                if resp.clicked() {
                    seek_id = Some(op.id);
                }
                let status = if current {
                    app.tr("ui.cam_sim_op_active")
                } else if done {
                    app.tr("ui.cam_sim_op_done")
                } else {
                    app.tr("ui.cam_sim_op_pending")
                };
                ui.label(egui::RichText::new(status).size(crate::theme::Tokens::get().font_small).color(badge.1));
            });
            // Parameter detail changes per op kind.
            let p = &op.params;
            if is_waam {
                ui.label(format!(
                    "{} {:.2} mm · {} {:.2} mm · {} {:.0} · WFS {:.0} · V {:.1}",
                    app.tr("ui.cam_param_layer_height"),
                    p.layer_height,
                    app.tr("ui.cam_param_bead_width"),
                    p.effective_bead_width(),
                    app.tr("ui.cam_param_feed"),
                    p.feed,
                    p.wfs,
                    p.voltage
                ));
                ui.label(format!(
                    "{} {} · {} {:?}",
                    app.tr("ui.cam_param_pattern"),
                    p.pattern.as_str(),
                    app.tr("ui.cam_param_max_layers"),
                    p.max_layers
                ));
            } else if is_mill {
                ui.label(format!(
                    "{} {:.2} mm · {} {:.0}% · {} {:.2} mm",
                    app.tr("ui.cam_param_tool_diameter"),
                    p.tool_diameter,
                    app.tr("ui.cam_param_stepover"),
                    p.stepover * 100.0,
                    app.tr("ui.cam_param_stepdown"),
                    p.stepdown
                ));
                ui.label(format!(
                    "{} {:.0} · {} {:.0} · {} {} · {} {:.2}",
                    app.tr("ui.cam_param_feed"),
                    p.feed,
                    app.tr("ui.cam_param_spindle"),
                    p.spindle,
                    app.tr("ui.cam_param_mill_strategy"),
                    p.mill_strategy.as_str(),
                    app.tr("ui.cam_param_allowance"),
                    p.allowance
                ));
            } else {
                ui.label(format!(
                    "{} {:.2} · {} {:.2}",
                    app.tr("ui.cam_param_clear_z"),
                    p.clear_z,
                    app.tr("ui.cam_param_feed"),
                    p.feed
                ));
            }
            let pts = op.toolpath.as_ref().map(|t| t.len()).unwrap_or(0);
            ui.label(egui::RichText::new(format!("{pts} pts")).size(crate::theme::Tokens::get().font_small).color(crate::theme::Tokens::get().text_dim));
        });
        ui.add_space(4.0);
    }

    if let Some(id) = seek_id {
        seek_to_op(app, id);
    }
}

fn collision_panel(app: &mut SolveApp, ui: &mut egui::Ui) {
    ui.label(app.tr("ui.cam_sim_collision_hint"));
    ui.horizontal(|ui| {
        if ui.button(app.tr_label("Check")).clicked() {
            match app.run("cam.sim.collision_check", json!({"include_machine": true})) {
                Ok(v) => {
                    let hits = v.pointer("/report/hits").and_then(Value::as_array).map(|a| a.len()).unwrap_or(0);
                    app.set_status(format!("{}: {hits}", app.tr("ui.cam_sim_hits")), hits > 0);
                    app.simulation_workspace.last_collision = Some(v);
                }
                Err(e) => app.set_status(e, true),
            }
        }
        if ui.button(app.tr_label("Add Fixture Box")).clicked() {
            let stock = app.session.cam.setup.as_ref().map(|s| s.stock);
            if let Some(b) = stock {
                let min = [b.min.x - 20.0, b.min.y - 20.0, b.min.z - 5.0];
                let max = [b.max.x + 20.0, b.max.y + 20.0, b.min.z];
                let _ = app.run("cam.obstacle.add", json!({"min": min, "max": max}));
            }
        }
        if ui.button(app.tr_label("Clear Obstacles")).clicked() {
            let _ = app.run("cam.obstacle.clear", json!({}));
        }
    });
    if let Some(report) = &app.simulation_workspace.last_collision {
        ui.monospace(report.to_string());
    }
}

fn results_panel(app: &mut SolveApp, ui: &mut egui::Ui) {
    ui.label(app.tr("ui.cam_sim_results_hint"));
    if ui.button(app.tr_label("Refresh Results")).clicked() {
        let _ = app.run("cam.stock.rebuild", json!({}));
    }
    if let Ok(v) = app.run("cam.sim.results", json!({})) {
        if let Some(r) = v.get("results") {
            ui.label(format!("{}: {:.1} mm", app.tr("ui.cam_sim_path_length"), r.get("path_length_mm").and_then(Value::as_f64).unwrap_or(0.0)));
            ui.label(format!("{}: {:.1} mm", app.tr("ui.cam_sim_deposit_len"), r.get("deposit_length_mm").and_then(Value::as_f64).unwrap_or(0.0)));
            ui.label(format!("{}: {:.1} mm", app.tr("ui.cam_sim_feed_len"), r.get("feed_length_mm").and_then(Value::as_f64).unwrap_or(0.0)));
            ui.label(format!("{}: {:.2} min", app.tr("ui.cam_sim_est_time"), r.get("est_time_min").and_then(Value::as_f64).unwrap_or(0.0)));
            ui.label(format!("{}: {}", app.tr("ui.cam_sim_deposit_layers"), r.get("deposit_layers").and_then(Value::as_u64).unwrap_or(0)));
            ui.label(format!("{}: {:.0} mm³", app.tr("ui.cam_sim_stock_vol"), r.get("stock_volume_mm3").and_then(Value::as_f64).unwrap_or(0.0)));
            ui.label(format!("{}: {}", app.tr("ui.cam_sim_hits"), r.get("collision_hits").and_then(Value::as_u64).unwrap_or(0)));
        }
    }
}

fn legend(ui: &mut egui::Ui, app: &SolveApp) {
    ui.label(egui::RichText::new(app.tr("ui.cam_sim_legend")).strong());
    let path = app.session.cam.merged_toolpath();
    let mut rapid = 0.0_f64;
    let mut feed = 0.0_f64;
    let mut deposit = 0.0_f64;
    for w in path.points.windows(2) {
        let d = w[1].p - w[0].p;
        let len = (d.x * d.x + d.y * d.y + d.z * d.z).sqrt();
        match w[1].kind {
            solidcraft_engine::cam_lib::MoveKind::Rapid => rapid += len,
            solidcraft_engine::cam_lib::MoveKind::Feed => feed += len,
            solidcraft_engine::cam_lib::MoveKind::Deposit => deposit += len,
        }
    }
    let total = (rapid + feed + deposit).max(1e-9);
    swatch_row(ui, RAPID_ROD, app.tr("ui.cam_move_rapid"), rapid, total);
    swatch_row(ui, CNC_ROD, app.tr("ui.cam_move_feed"), feed, total);
    swatch_row(ui, WAAM_ROD, app.tr("ui.cam_move_deposit"), deposit, total);
}

fn swatch_row(ui: &mut egui::Ui, color: Color32, label: &str, len: f64, total: f64) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
        ui.painter().rect_filled(r, 2.0, color);
        ui.label(format!("{label}  {len:.0} mm  ({:.0}%)", 100.0 * len / total));
    });
}

/// Creality-style floating preview chrome: legend, scrubber above bottom actions (no right rail).
pub(crate) fn viewport_chrome(app: &mut SolveApp, ui: &mut egui::Ui, rect: Rect) {
    if !active(app) || !matches!(app.simulation_workspace.stage, Stage::Play) {
        return;
    }
    let t = crate::theme::Tokens::get();
    let path = app.session.cam.merged_toolpath();
    let has_path = path.points.len() >= 2;

    // Bottom-right action row (same as Manufacture): slice / preview / send — drawn first so
    // the scrubber can sit above it.
    let btn_h = 36.0_f32;
    let btn_gap = 8.0_f32;
    let action_labels = [
        (app.tr("ui.cam_slice_plate"), true, "slice"),
        (app.tr("ui.cam_preview"), false, "preview"),
        (app.tr("ui.cam_send_print"), false, "send"),
    ];
    let action_widths: Vec<f32> = action_labels
        .iter()
        .map(|(l, _, _)| {
            ui.painter().layout_no_wrap(l.to_string(), egui::FontId::proportional(t.font_body), Color32::WHITE).size().x + 28.0
        })
        .collect();
    let actions_w: f32 = action_widths.iter().sum::<f32>() + btn_gap * (action_labels.len() as f32 - 1.0);
    let actions_y = rect.bottom() - btn_h - 16.0;
    let mut ax = rect.right() - actions_w - 16.0;
    for (i, ((label, primary, id), w)) in action_labels.iter().zip(action_widths.iter()).enumerate() {
        let r = Rect::from_min_size(pos2(ax, actions_y), vec2(*w, btn_h));
        let resp = ui.interact(r, ui.scope_id().with(("cam_sim_action", *id)), Sense::click());
        let fill = if *primary {
            if resp.hovered() { Color32::from_rgb(0x00, 0xc2, 0x4e) } else { Color32::from_rgb(0x00, 0xae, 0x42) }
        } else if resp.hovered() {
            t.accent.gamma_multiply(0.85)
        } else {
            t.panel_header
        };
        ui.painter().rect_filled(r, t.radius_sm, fill);
        ui.painter().rect_stroke(r, t.radius_sm, Stroke::new(1.0, if *primary { fill } else { t.border }), egui::StrokeKind::Outside);
        let ink = if *primary { Color32::WHITE } else { t.text };
        let galley = ui.painter().layout_no_wrap(label.to_string(), egui::FontId::proportional(t.font_body), ink);
        ui.painter().galley(r.center() - galley.size() * 0.5, galley, ink);
        if resp.clicked() {
            match i {
                0 => crate::manufacture_workspace::generate_for_stage(app),
                1 => crate::cam_workspace::frame_plate(app),
                _ => crate::manufacture_workspace::send_to_device(app),
            }
        }
        crate::scenario::publish_rect(&format!("simulation:action:{id}"), r);
        ax += *w + btn_gap;
    }

    if !has_path {
        let galley = ui.painter().layout_no_wrap(
            app.tr("ui.cam_sim_no_path").to_string(),
            egui::FontId::proportional(t.font_body),
            t.text_dim,
        );
        let origin = pos2(rect.center().x - galley.size().x * 0.5, rect.top() + 16.0);
        let bg = Rect::from_min_size(origin - vec2(10.0, 6.0), galley.size() + vec2(20.0, 12.0));
        ui.painter().rect_filled(bg, t.radius_sm, t.panel.gamma_multiply(0.92));
        ui.painter().rect_stroke(bg, t.radius_sm, Stroke::new(1.0, t.border), egui::StrokeKind::Outside);
        ui.painter().galley(origin, galley, t.text_dim);
        crate::scenario::publish_rect("simulation:no_path", bg);
        return;
    }

    // Left legend card.
    let legend_w = 200.0_f32;
    let legend_h = 118.0_f32;
    let legend_rect = Rect::from_min_size(pos2(rect.left() + 12.0, rect.top() + 12.0), vec2(legend_w, legend_h));
    ui.painter().rect_filled(legend_rect, t.radius_md, t.panel.gamma_multiply(0.92));
    ui.painter().rect_stroke(legend_rect, t.radius_md, Stroke::new(1.0, t.border), egui::StrokeKind::Outside);
    let mut legend_ui = ui.new_child(egui::UiBuilder::new().max_rect(legend_rect.shrink(10.0)).id_salt("cam_sim_legend"));
    legend_ui.label(egui::RichText::new(app.tr("ui.cam_sim_legend")).strong().size(t.font_small));
    legend(&mut legend_ui, app);
    crate::scenario::publish_rect("simulation:legend", legend_rect);

    // Playback scrubber — above the bottom action buttons (no right vertical rail).
    let bar_h = 44.0;
    let bar_bottom = actions_y - 10.0;
    let bar = Rect::from_min_max(
        pos2(rect.left() + 220.0, bar_bottom - bar_h),
        pos2(rect.right() - 16.0, bar_bottom),
    );
    ui.painter().rect_filled(bar, t.radius_md, t.panel.gamma_multiply(0.92));
    ui.painter().rect_stroke(bar, t.radius_md, Stroke::new(1.0, t.border), egui::StrokeKind::Outside);

    let play_btn = Rect::from_center_size(pos2(bar.left() + 28.0, bar.center().y), vec2(28.0, 28.0));
    let playing = matches!(app.session.cam.sim.status, solidcraft_engine::cam_lib::SimStatus::Playing);
    let play_resp = ui.interact(play_btn, ui.scope_id().with("cam_sim_play_btn"), Sense::click());
    ui.painter().circle_filled(play_btn.center(), 12.0, if play_resp.hovered() { t.accent } else { Color32::from_rgb(0x00, 0xae, 0x42) });
    if playing {
        ui.painter().rect_filled(Rect::from_center_size(play_btn.center() - vec2(4.0, 0.0), vec2(3.0, 10.0)), 1.0, Color32::WHITE);
        ui.painter().rect_filled(Rect::from_center_size(play_btn.center() + vec2(4.0, 0.0), vec2(3.0, 10.0)), 1.0, Color32::WHITE);
    } else {
        let c = play_btn.center();
        ui.painter().add(egui::Shape::convex_polygon(
            vec![c + vec2(-3.0, -6.0), c + vec2(6.0, 0.0), c + vec2(-3.0, 6.0)],
            Color32::WHITE,
            Stroke::NONE,
        ));
    }
    if play_resp.clicked() {
        if playing {
            let _ = app.run("cam.sim.pause", json!({}));
        } else {
            let _ = app.run("cam.sim.play", json!({}));
        }
    }

    let scrub = Rect::from_min_max(pos2(bar.left() + 56.0, bar.center().y - 6.0), pos2(bar.right() - 12.0, bar.center().y + 6.0));
    ui.painter().rect_filled(scrub, 3.0, t.panel_header);
    let total = path.length().max(1e-9);
    let frac = (app.session.cam.sim.cursor / total).clamp(0.0, 1.0) as f32;
    let fill = Rect::from_min_max(scrub.min, pos2(scrub.left() + scrub.width() * frac, scrub.bottom()));
    ui.painter().rect_filled(fill, 3.0, Color32::from_rgb(0x00, 0xae, 0x42));
    let knob = Rect::from_center_size(pos2(fill.right(), scrub.center().y), vec2(12.0, 12.0));
    ui.painter().circle_filled(knob.center(), 6.0, Color32::WHITE);
    let scrub_resp = ui.interact(scrub.expand2(vec2(0.0, 10.0)), ui.scope_id().with("cam_sim_steps"), Sense::click_and_drag());
    if scrub_resp.dragged() || scrub_resp.clicked() {
        if let Some(p) = scrub_resp.interact_pointer_pos() {
            let n = ((p.x - scrub.left()) / scrub.width()).clamp(0.0, 1.0) as f64;
            let _ = app.run("cam.sim.seek", json!({"s": n * total}));
            if let Some((_, _, layer, _)) = path.at_length(n * total) {
                app.simulation_workspace.max_layer = layer.or(app.simulation_workspace.max_layer);
            }
            sync_as_built_to_progress(app, scrub_resp.drag_stopped() || scrub_resp.clicked());
        }
    }
    let steps_label = format!("{}  {:.0}/{:.0} mm", app.tr("ui.cam_sim_steps"), app.session.cam.sim.cursor, total);
    let galley = ui.painter().layout_no_wrap(steps_label, egui::FontId::proportional(t.font_small), t.text_dim);
    ui.painter().galley(pos2(scrub.left(), bar.top() + 4.0), galley, t.text_dim);
    crate::scenario::publish_rect("simulation:steps", bar);

    // Bottom-left XYZ HUD — above the scrubber.
    if let Some((tip, kind, layer, _)) = path.at_length(app.session.cam.sim.cursor) {
        let hud = format!(
            "X {:.2}   Y {:.2}   Z {:.2}   {}   L{}   peakZ {:.2}",
            tip.x,
            tip.y,
            tip.z,
            match kind {
                solidcraft_engine::cam_lib::MoveKind::Rapid => "Rapid",
                solidcraft_engine::cam_lib::MoveKind::Feed => "CNC",
                solidcraft_engine::cam_lib::MoveKind::Deposit => "WAAM",
            },
            layer.map(|l| l.to_string()).unwrap_or_else(|| "—".into()),
            progress_peak_z(app).unwrap_or(tip.z)
        );
        let galley = ui.painter().layout_no_wrap(hud, egui::FontId::proportional(t.font_small), t.text);
        let origin = pos2(rect.left() + 12.0, bar.top() - galley.size().y - 10.0);
        let bg = Rect::from_min_size(origin - vec2(6.0, 4.0), galley.size() + vec2(12.0, 8.0));
        ui.painter().rect_filled(bg, t.radius_sm, t.panel.gamma_multiply(0.9));
        ui.painter().galley(origin, galley, t.text);
    }

    if matches!(app.session.cam.sim.status, solidcraft_engine::cam_lib::SimStatus::Playing) {
        ui.ctx().request_repaint();
    }
}
