//! Dedicated Manufacture / Simulation page — not the Design CAD shell.
//! Creality-like 2.5D plate view with side parameter docks.

use egui::{Color32, Rect, Stroke, Ui, pos2, vec2};
use solidcraft_engine::render::{Camera, StandardView};

use crate::SolveApp;

#[derive(Clone, Debug, Default)]
pub struct State {
    /// Design camera restored when leaving Manufacture/Simulation.
    pub design_cam: Option<Camera>,
    /// Plate camera already framed for the current stock/session.
    pub plate_framed: bool,
}

pub fn active(app: &SolveApp) -> bool {
    crate::manufacture_workspace::active(app) || crate::simulation_workspace::active(app)
}

/// Call when entering Manufacture or Simulation from Design (or the other CAM tab).
pub fn enter_plate(app: &mut SolveApp) {
    if app.cam_workspace.design_cam.is_none() {
        app.cam_workspace.design_cam = Some(app.cam.clone());
    }
    app.cam_workspace.plate_framed = false;
    frame_plate(app);
}

/// Call when leaving both Manufacture and Simulation back to Design.
pub fn leave_plate(app: &mut SolveApp) {
    if active(app) {
        return;
    }
    if let Some(cam) = app.cam_workspace.design_cam.take() {
        app.cam = cam;
        app.cam_anim = None;
    }
    app.cam_workspace.plate_framed = false;
}

pub fn frame_plate(app: &mut SolveApp) {
    let (target, span) = plate_focus(app);
    app.cam.set_view(StandardView::Top);
    // Slight tilt so the plate reads as 2.5D (Creality-like), not a flat 2D drawing.
    let (yaw, pitch) = StandardView::Top.angles();
    app.cam.yaw = yaw;
    app.cam.pitch = (pitch - 0.35).clamp(-1.4, 1.4);
    app.cam.target = target;
    app.cam.distance = (span * 1.6).max(40.0);
    app.cam_anim = None;
    app.cam_workspace.plate_framed = true;
}

fn plate_focus(app: &SolveApp) -> (solidcore_record::Vec3, f64) {
    // Frame the fixed 250 mm Creality tray (diagonal ≈ 353 mm), not the machine volume.
    let span = crate::cam_plate::PLATE_SIZE_MM * std::f64::consts::SQRT_2;
    if let Some(setup) = app.session.cam.setup.as_ref() {
        let s = &setup.stock;
        if !s.is_empty() {
            let c = solidcore_record::Vec3::new((s.min.x + s.max.x) * 0.5, (s.min.y + s.max.y) * 0.5, s.min.z);
            return (c, span);
        }
    }
    let b = crate::viewport::scene_bounds(app);
    if b.is_empty() {
        (solidcore_record::Vec3::new(0.0, 0.0, 0.0), span)
    } else {
        (solidcore_record::Vec3::new(b.center().x, b.center().y, b.min.z), span)
    }
}

/// Creality-style page: left dock + plate viewport + right dock. Not the Design CAD shell.
pub fn show_page(app: &mut SolveApp, ui: &mut Ui, left: impl FnOnce(&mut SolveApp, &mut Ui), right: impl FnOnce(&mut SolveApp, &mut Ui)) {
    if !app.cam_workspace.plate_framed {
        frame_plate(app);
    }
    let t = crate::theme::Tokens::get();
    let full = ui.max_rect();
    // Stay below the floating stage bar (制造/仿真工作区 + 准备/播放…); otherwise docks are clipped under it.
    let below_stage = crate::shell::panel_bounds(app, full);
    ui.painter().rect_filled(full, 0.0, t.viewport_bottom);

    let left_w = 232.0_f32;
    let right_w = 300.0_f32;
    let gap = 8.0_f32;
    let usable = below_stage.shrink2(vec2(gap, gap));
    if !usable.is_positive() {
        return;
    }
    let left_rect = Rect::from_min_max(usable.min, pos2(usable.left() + left_w, usable.bottom()));
    let right_rect = Rect::from_min_max(pos2(usable.right() - right_w, usable.top()), usable.max);
    let plate_rect = Rect::from_min_max(pos2(left_rect.right() + gap, usable.top()), pos2(right_rect.left() - gap, usable.bottom()));

    paint_dock(ui, left_rect, t.panel);
    paint_dock(ui, right_rect, t.panel);
    paint_dock(ui, plate_rect, Color32::from_rgb(0x14, 0x18, 0x1e));

    {
        let mut left_ui = ui.new_child(egui::UiBuilder::new().max_rect(left_rect.shrink(10.0)).id_salt("cam_left_dock_body"));
        left_ui.set_clip_rect(left_rect.shrink(1.0));
        left(app, &mut left_ui);
    }
    {
        let mut plate_ui = ui.new_child(egui::UiBuilder::new().max_rect(plate_rect).id_salt("cam_plate_viewport"));
        plate_ui.set_clip_rect(plate_rect);
        crate::viewport::show_cam_plate(app, &mut plate_ui);
        // Chrome after the plate so controls sit on top, but do NOT cover the whole plate with a
        // foreground Area — that blocked pan / zoom. Only the small control rects take pointer.
        if crate::manufacture_workspace::active(app) {
            crate::manufacture_workspace::viewport_chrome(app, &mut plate_ui, plate_rect);
        }
        if crate::simulation_workspace::active(app) {
            crate::simulation_workspace::viewport_chrome(app, &mut plate_ui, plate_rect);
        }
    }
    {
        let mut right_ui = ui.new_child(egui::UiBuilder::new().max_rect(right_rect.shrink(10.0)).id_salt("cam_right_dock_body"));
        right_ui.set_clip_rect(right_rect.shrink(1.0));
        egui::ScrollArea::vertical().id_salt("cam_right_scroll").show(&mut right_ui, |ui| {
            right(app, ui);
        });
    }

    crate::scenario::publish_rect("cam:left", left_rect);
    crate::scenario::publish_rect("cam:plate", plate_rect);
    crate::scenario::publish_rect("cam:right", right_rect);
}

fn paint_dock(ui: &Ui, rect: Rect, fill: Color32) {
    let t = crate::theme::Tokens::get();
    ui.painter().rect_filled(rect, t.radius_md, fill);
    ui.painter().rect_stroke(rect, t.radius_md, Stroke::new(1.0, t.border), egui::StrokeKind::Outside);
}

/// Shared left-dock machine / stock summary.
pub fn machine_dock(app: &mut SolveApp, ui: &mut Ui) {
    ui.label(egui::RichText::new(app.tr("ui.cam_machine_dock")).strong());
    ui.add_space(6.0);
    let device = if app.preferences.cam_device_name.trim().is_empty() {
        "LinuxCNC"
    } else {
        app.preferences.cam_device_name.trim()
    };
    ui.label(format!("{}: {device}", app.tr("ui.cam_device_prefs")));
    ui.label(format!("{}: {}", app.tr("ui.cam_axes"), app.manufacture_workspace.axes_choice));
    ui.add_space(8.0);
    ui.label(egui::RichText::new(app.tr("ui.cam_stock_card")).strong());
    if let Some(setup) = app.session.cam.setup.as_ref() {
        let s = &setup.stock;
        ui.label(format!(
            "{} {:.1} × {:.1} × {:.1} mm",
            app.tr("ui.cam_size"),
            (s.max.x - s.min.x).abs(),
            (s.max.y - s.min.y).abs(),
            (s.max.z - s.min.z).abs()
        ));
    } else {
        ui.label(app.tr("ui.cam_no_setup"));
        if ui.button(app.tr_label("Create Setup")).clicked() {
            let _ = app.run("cam.setup.create", serde_json::json!({"template": false, "from_mesh": true}));
            crate::manufacture_workspace::after_setup_changed(app);
            frame_plate(app);
        }
    }
    ui.add_space(10.0);
    if ui.button(app.tr("ui.cam_frame_plate")).clicked() {
        frame_plate(app);
    }
    ui.add_space(8.0);
    ui.label(egui::RichText::new(app.tr("ui.cam_pipeline")).strong());
    let ops = app.session.cam.ops.len();
    let pts: usize = app.session.cam.ops.iter().filter_map(|o| o.toolpath.as_ref().map(|t| t.len())).sum();
    ui.label(format!("ops {ops} · path pts {pts}"));
}
