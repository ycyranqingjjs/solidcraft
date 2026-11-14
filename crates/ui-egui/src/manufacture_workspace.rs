//! Manufacture workspace: hybrid CAM pipeline with a Design-like tab + ribbon tools layout.
//! Tabs: Prepare / Material / Additive / Mill — each with property groups on the right dock.

use egui::{Color32, Rect, Sense, Stroke, pos2, vec2};
use serde_json::{Value, json};

use crate::{
    SolveApp,
    ui_kit::{self, StageAction},
};

pub const TAB: &str = "MANUFACTURE";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Prepare,
    Material,
    Additive,
    Subtractive,
}

impl Stage {
    pub const ALL: [Stage; 4] = [Stage::Prepare, Stage::Material, Stage::Additive, Stage::Subtractive];

    pub fn key(self) -> &'static str {
        match self {
            Stage::Prepare => "prepare",
            Stage::Material => "material",
            Stage::Additive => "additive",
            Stage::Subtractive => "subtractive",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Stage::Prepare => "ui.cam_stage_prepare",
            Stage::Material => "ui.cam_stage_material",
            Stage::Additive => "ui.cam_stage_additive",
            Stage::Subtractive => "ui.cam_stage_subtractive",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "prepare" => Some(Stage::Prepare),
            "material" => Some(Stage::Material),
            "additive" => Some(Stage::Additive),
            "subtractive" => Some(Stage::Subtractive),
            // Legacy stepper id — map to Material (stock / device settings live there now).
            "output" => Some(Stage::Material),
            _ => None,
        }
    }

    /// Op kinds shown / generated in this stage (pipeline slice).
    fn op_kinds(self) -> &'static [&'static str] {
        match self {
            Stage::Prepare => &["prepare", "inspect"],
            Stage::Material => &[],
            Stage::Additive => &["waam_deposit"],
            Stage::Subtractive => &["mill_rough", "mill_finish"],
        }
    }

    fn matches_kind(self, kind: &str) -> bool {
        self.op_kinds().iter().any(|k| *k == kind)
    }

    fn tools(self) -> &'static [RibbonTool] {
        match self {
            Stage::Prepare => &[RibbonTool::LayerSpacing, RibbonTool::Axes, RibbonTool::AutoOrient, RibbonTool::FramePlate],
            Stage::Material => &[RibbonTool::Wire, RibbonTool::Stock],
            // Cura-aligned WAAM/FDM categories (Basic + All visibility).
            Stage::Additive => &[
                RibbonTool::Quality,
                RibbonTool::Walls,
                RibbonTool::TopBottom,
                RibbonTool::Infill,
                RibbonTool::WaamMaterial,
                RibbonTool::Speed,
                RibbonTool::Travel,
                RibbonTool::Cooling,
                RibbonTool::Support,
                RibbonTool::Adhesion,
                RibbonTool::DualExtrusion,
                RibbonTool::MeshFixes,
                RibbonTool::SpecialModes,
                RibbonTool::Experimental,
            ],
            // FreeCAD Path / CAM–aligned mill categories.
            Stage::Subtractive => &[
                RibbonTool::Tool,
                RibbonTool::MillOperations,
                RibbonTool::MillHeights,
                RibbonTool::MillFeeds,
                RibbonTool::MillDressup,
                RibbonTool::MillCoolant,
                RibbonTool::Mill3D,
                RibbonTool::MillPost,
                RibbonTool::Other,
            ],
        }
    }

    fn default_tool(self) -> RibbonTool {
        self.tools().first().copied().unwrap_or(RibbonTool::Other)
    }
}

/// Ribbon command under the active Manufacture tab; drives the right property dock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RibbonTool {
    LayerSpacing,
    Axes,
    AutoOrient,
    FramePlate,
    Wire,
    Stock,
    Quality,
    Walls,
    TopBottom,
    Infill,
    WaamMaterial,
    Speed,
    Travel,
    Cooling,
    Support,
    Adhesion,
    DualExtrusion,
    MeshFixes,
    SpecialModes,
    Experimental,
    Tool,
    Process,
    Precision,
    MillOperations,
    MillHeights,
    MillFeeds,
    MillDressup,
    MillCoolant,
    Mill3D,
    MillPost,
    Other,
}

impl RibbonTool {
    fn key(self) -> &'static str {
        match self {
            RibbonTool::LayerSpacing => "layer_spacing",
            RibbonTool::Axes => "axes",
            RibbonTool::AutoOrient => "auto_orient",
            RibbonTool::FramePlate => "frame_plate",
            RibbonTool::Wire => "wire",
            RibbonTool::Stock => "stock",
            RibbonTool::Quality => "quality",
            RibbonTool::Walls => "walls",
            RibbonTool::TopBottom => "top_bottom",
            RibbonTool::Infill => "infill",
            RibbonTool::WaamMaterial => "waam_material",
            RibbonTool::Speed => "speed",
            RibbonTool::Travel => "travel",
            RibbonTool::Cooling => "cooling",
            RibbonTool::Support => "support",
            RibbonTool::Adhesion => "adhesion",
            RibbonTool::DualExtrusion => "dual_extrusion",
            RibbonTool::MeshFixes => "mesh_fixes",
            RibbonTool::SpecialModes => "special_modes",
            RibbonTool::Experimental => "experimental",
            RibbonTool::Tool => "tool",
            RibbonTool::Process => "process",
            RibbonTool::Precision => "precision",
            RibbonTool::MillOperations => "mill_operations",
            RibbonTool::MillHeights => "mill_heights",
            RibbonTool::MillFeeds => "mill_feeds",
            RibbonTool::MillDressup => "mill_dressup",
            RibbonTool::MillCoolant => "mill_coolant",
            RibbonTool::Mill3D => "mill_3d",
            RibbonTool::MillPost => "mill_post",
            RibbonTool::Other => "other",
        }
    }

    fn label(self) -> &'static str {
        match self {
            RibbonTool::LayerSpacing => "ui.cam_ribbon_layer_spacing",
            RibbonTool::Axes => "ui.cam_ribbon_axes",
            RibbonTool::AutoOrient => "ui.cam_auto_orient",
            RibbonTool::FramePlate => "ui.cam_frame_plate",
            RibbonTool::Wire => "ui.cam_ribbon_wire",
            RibbonTool::Stock => "ui.cam_ribbon_stock",
            RibbonTool::Quality => "ui.cam_ribbon_quality",
            RibbonTool::Walls => "ui.cam_ribbon_walls",
            RibbonTool::TopBottom => "ui.cam_ribbon_top_bottom",
            RibbonTool::Infill => "ui.cam_ribbon_infill",
            RibbonTool::WaamMaterial => "ui.cam_ribbon_waam_material",
            RibbonTool::Speed => "ui.cam_ribbon_speed",
            RibbonTool::Travel => "ui.cam_ribbon_travel",
            RibbonTool::Cooling => "ui.cam_ribbon_cooling",
            RibbonTool::Support => "ui.cam_ribbon_support",
            RibbonTool::Adhesion => "ui.cam_ribbon_adhesion",
            RibbonTool::DualExtrusion => "ui.cam_ribbon_dual",
            RibbonTool::MeshFixes => "ui.cam_ribbon_mesh_fixes",
            RibbonTool::SpecialModes => "ui.cam_ribbon_special",
            RibbonTool::Experimental => "ui.cam_ribbon_experimental",
            RibbonTool::Tool => "ui.cam_ribbon_tool",
            RibbonTool::Process => "ui.cam_ribbon_process",
            RibbonTool::Precision => "ui.cam_ribbon_precision",
            RibbonTool::MillOperations => "ui.cam_ribbon_mill_ops",
            RibbonTool::MillHeights => "ui.cam_ribbon_mill_heights",
            RibbonTool::MillFeeds => "ui.cam_ribbon_mill_feeds",
            RibbonTool::MillDressup => "ui.cam_ribbon_mill_dressup",
            RibbonTool::MillCoolant => "ui.cam_ribbon_mill_coolant",
            RibbonTool::Mill3D => "ui.cam_ribbon_mill_3d",
            RibbonTool::MillPost => "ui.cam_ribbon_mill_post",
            RibbonTool::Other => "ui.cam_ribbon_other",
        }
    }

    fn icon(self) -> &'static str {
        match self {
            RibbonTool::LayerSpacing => "extrude",
            RibbonTool::Axes => "axis_two_planes",
            RibbonTool::AutoOrient => "align",
            RibbonTool::FramePlate => "fit",
            RibbonTool::Wire => "style_wireframe",
            RibbonTool::Stock => "box",
            RibbonTool::Quality => "render_quality",
            RibbonTool::Walls => "extrude",
            RibbonTool::TopBottom => "box",
            RibbonTool::Infill => "rib",
            RibbonTool::WaamMaterial => "style_wireframe",
            RibbonTool::Speed => "play",
            RibbonTool::Travel => "export",
            RibbonTool::Cooling => "render_quality",
            RibbonTool::Support => "ground",
            RibbonTool::Adhesion => "align",
            RibbonTool::DualExtrusion => "axis_two_planes",
            RibbonTool::MeshFixes => "inspect",
            RibbonTool::SpecialModes => "settings",
            RibbonTool::Experimental => "section",
            RibbonTool::Tool => "hole",
            RibbonTool::Process => "settings",
            RibbonTool::Precision => "inspect",
            RibbonTool::MillOperations => "settings",
            RibbonTool::MillHeights => "extrude",
            RibbonTool::MillFeeds => "play",
            RibbonTool::MillDressup => "align",
            RibbonTool::MillCoolant => "ground",
            RibbonTool::Mill3D => "box",
            RibbonTool::MillPost => "export",
            RibbonTool::Other => "section",
        }
    }
}

#[derive(Clone, Debug)]
pub struct State {
    pub stage: Stage,
    pub ribbon_tool: RibbonTool,
    pub design_tab: String,
    pub axes_choice: u8,
    pub tool_axis: [f64; 3],
    pub stock_min: [f64; 3],
    pub stock_max: [f64; 3],
    pub machine_min: [f64; 3],
    pub machine_max: [f64; 3],
    pub edit_feed: f64,
    pub edit_layer_height: f64,
    pub edit_max_layers: u32,
    pub edit_bead_width: f64,
    pub edit_tool_diameter: f64,
    pub edit_stepover: f64,
    pub edit_stepdown: f64,
    pub edit_allowance: f64,
    pub edit_spindle: f64,
    pub edit_clear_z: f64,
    pub edit_pattern: String,
    pub edit_mill_strategy: String,
    pub edit_wall_line_count: u32,
    pub edit_wall_thickness: f64,
    pub edit_z_seam: String,
    pub edit_outer_before_inner: bool,
    pub edit_horizontal_expansion: f64,
    pub edit_top_layers: u32,
    pub edit_bottom_layers: u32,
    pub edit_ironing: bool,
    pub edit_infill_density: f64,
    pub edit_infill_overlap: f64,
    pub edit_infill_before_walls: bool,
    pub edit_wfs: f64,
    pub edit_voltage: f64,
    pub edit_print_temperature: f64,
    pub edit_bed_temperature: f64,
    pub edit_retraction_enable: bool,
    pub edit_retraction_distance: f64,
    pub edit_retraction_speed: f64,
    pub edit_wall_feed: f64,
    pub edit_infill_feed: f64,
    pub edit_travel_feed: f64,
    pub edit_initial_layer_feed: f64,
    pub edit_combing: bool,
    pub edit_z_hop: f64,
    pub edit_avoid_printed: bool,
    pub edit_cooling_enable: bool,
    pub edit_interpass_wait_s: f64,
    pub edit_fan_speed: f64,
    pub edit_support_enable: bool,
    pub edit_support_angle: f64,
    pub edit_support_density: f64,
    pub edit_support_pattern: String,
    pub edit_adhesion_type: String,
    pub edit_brim_width: f64,
    pub edit_skirt_distance: f64,
    pub edit_dual_extrusion: bool,
    pub edit_extruder_count: u32,
    pub edit_remove_all_holes: bool,
    pub edit_union_overlapping: bool,
    pub edit_max_resolution: f64,
    pub edit_spiralize: bool,
    pub edit_fuzzy_skin: bool,
    pub edit_draft_shield: bool,
    pub edit_plunge_feed: f64,
    pub edit_safe_z: f64,
    pub edit_climb_mill: bool,
    pub edit_coolant_enable: bool,
    pub edit_coolant_mode: String,
    pub edit_lead_in: f64,
    pub edit_lead_out: f64,
    pub edit_ramp_angle: f64,
    pub edit_holding_tags: bool,
    pub edit_tag_height: f64,
    pub edit_tag_width: f64,
    pub edit_dogbone: bool,
    pub edit_finishing_passes: u32,
    pub edit_peck_depth: f64,
    pub edit_helix_angle: f64,
    pub edit_post_processor: String,
    pub edit_tool_length: f64,
    pub edit_tool_flute_length: f64,
    pub edit_spindle_dir: String,
    pub edit_tool_id: String,
    pub edit_tool_number: u32,
    pub edit_stock_mode: bool,
    pub schedule_layers: u32,
    pub process_choice: String,
    pub synced_op: Option<u64>,
    pub generate_selected_only: bool,
    /// Editable plate title shown on the Creality-like tray chrome.
    pub plate_name: String,
    /// Continuous Creality-style Z scrubber height above the bed (`None` = full / Zmax).
    pub preview_z: Option<f64>,
    /// When true, Manufacture plate clips the solid / toolpath to [`Self::preview_z`].
    pub clip_preview: bool,
}

impl Default for State {
    fn default() -> Self {
        State {
            stage: Stage::Prepare,
            ribbon_tool: RibbonTool::LayerSpacing,
            design_tab: "MODEL".into(),
            axes_choice: 3,
            tool_axis: [0.0, 0.0, 1.0],
            stock_min: [0.0, 0.0, 0.0],
            stock_max: [40.0, 30.0, 10.0],
            machine_min: [-500.0, -500.0, 0.0],
            machine_max: [500.0, 500.0, 400.0],
            edit_feed: 400.0,
            edit_layer_height: 2.0,
            edit_max_layers: 5,
            edit_bead_width: 3.0,
            edit_tool_diameter: 6.0,
            edit_stepover: 0.4,
            edit_stepdown: 2.0,
            edit_allowance: 0.5,
            edit_spindle: 6000.0,
            edit_clear_z: 5.0,
            edit_pattern: "zigzag".into(),
            edit_mill_strategy: "rest".into(),
            edit_wall_line_count: 2,
            edit_wall_thickness: 0.0,
            edit_z_seam: "shortest".into(),
            edit_outer_before_inner: false,
            edit_horizontal_expansion: 0.0,
            edit_top_layers: 4,
            edit_bottom_layers: 3,
            edit_ironing: false,
            edit_infill_density: 0.2,
            edit_infill_overlap: 0.0,
            edit_infill_before_walls: false,
            edit_wfs: 4000.0,
            edit_voltage: 22.0,
            edit_print_temperature: 0.0,
            edit_bed_temperature: 0.0,
            edit_retraction_enable: true,
            edit_retraction_distance: 1.0,
            edit_retraction_speed: 1200.0,
            edit_wall_feed: 0.0,
            edit_infill_feed: 0.0,
            edit_travel_feed: 0.0,
            edit_initial_layer_feed: 0.0,
            edit_combing: true,
            edit_z_hop: 2.0,
            edit_avoid_printed: true,
            edit_cooling_enable: false,
            edit_interpass_wait_s: 0.0,
            edit_fan_speed: 0.0,
            edit_support_enable: false,
            edit_support_angle: 45.0,
            edit_support_density: 0.15,
            edit_support_pattern: "lines".into(),
            edit_adhesion_type: "none".into(),
            edit_brim_width: 8.0,
            edit_skirt_distance: 3.0,
            edit_dual_extrusion: false,
            edit_extruder_count: 1,
            edit_remove_all_holes: false,
            edit_union_overlapping: false,
            edit_max_resolution: 0.5,
            edit_spiralize: false,
            edit_fuzzy_skin: false,
            edit_draft_shield: false,
            edit_plunge_feed: 0.0,
            edit_safe_z: 0.0,
            edit_climb_mill: true,
            edit_coolant_enable: false,
            edit_coolant_mode: "none".into(),
            edit_lead_in: 0.0,
            edit_lead_out: 0.0,
            edit_ramp_angle: 0.0,
            edit_holding_tags: false,
            edit_tag_height: 1.0,
            edit_tag_width: 3.0,
            edit_dogbone: false,
            edit_finishing_passes: 0,
            edit_peck_depth: 0.0,
            edit_helix_angle: 5.0,
            edit_post_processor: "linuxcnc".into(),
            edit_tool_length: 50.0,
            edit_tool_flute_length: 20.0,
            edit_spindle_dir: "cw".into(),
            edit_tool_id: String::new(),
            edit_tool_number: 0,
            edit_stock_mode: false,
            schedule_layers: 5,
            process_choice: "steel-waam-2mm".into(),
            synced_op: None,
            generate_selected_only: false,
            plate_name: crate::cam_plate::default_plate_name().into(),
            preview_z: None,
            clip_preview: true,
        }
    }
}

pub fn active(app: &SolveApp) -> bool {
    app.ui.tab == TAB
}

/// Bed Z and model height for the Creality Z scrubber: relative Z runs `0 ..= height`.
pub fn preview_z_extent(app: &SolveApp) -> (f64, f64) {
    if let Some(setup) = app.session.cam.setup.as_ref() {
        let s = &setup.stock;
        if !s.is_empty() {
            let h = (s.max.z - s.min.z).abs().max(0.01);
            return (s.min.z, h);
        }
    }
    let b = crate::viewport::scene_bounds(app);
    if !b.is_empty() {
        let h = (b.max.z - b.min.z).abs().max(0.01);
        return (b.min.z, h);
    }
    (0.0, 24.0)
}

/// Current scrubber Z above the bed (`0 ..= Zmax`). `None` preview means full height.
pub fn preview_z_value(app: &SolveApp) -> f64 {
    let (_, h) = preview_z_extent(app);
    app.manufacture_workspace.preview_z.unwrap_or(h).clamp(0.0, h)
}

/// Absolute world Z of the clip plane.
pub fn preview_world_z(app: &SolveApp) -> f64 {
    let (z0, _) = preview_z_extent(app);
    z0 + preview_z_value(app)
}

/// GPU section clip for Creality-like Z preview: keep geometry with `z <= z_cut`.
/// Returns `None` at the top of the scrubber (full model) or when clip is off.
pub fn layer_preview_clip(app: &SolveApp) -> Option<[f32; 4]> {
    if !active(app) || !app.manufacture_workspace.clip_preview {
        return None;
    }
    let (_, h) = preview_z_extent(app);
    let z_rel = app.manufacture_workspace.preview_z?;
    if z_rel >= h - 1e-6 {
        return None;
    }
    let z_cut = preview_world_z(app);
    // Shader discards when `dot(n, p) > d` — keep z ≤ z_cut.
    Some([0.0, 0.0, 1.0, z_cut as f32])
}

pub fn enter(app: &mut SolveApp, on: bool) -> Result<(), String> {
    if on {
        if app.session.active_sketch.is_some() || app.tool.is_some() || app.dialog.is_some() || app.file_load.busy() {
            return Err(crate::i18n::tr("render.error_finish_operation").into());
        }
        if crate::render_workspace::active(app) {
            crate::render_workspace::enter(app, false)?;
        }
        if crate::simulation_workspace::active(app) {
            crate::simulation_workspace::enter(app, false)?;
        }
        if crate::online_model_workspace::active(app) {
            crate::online_model_workspace::enter(app, false)?;
        }
        sync_devices_from_prefs(app);
        if !active(app) {
            if !crate::workspace::render_tab(&app.ui.tab)
                && app.ui.tab != crate::simulation_workspace::TAB
                && app.ui.tab != crate::online_model_workspace::TAB
            {
                app.manufacture_workspace.design_tab = app.ui.tab.clone();
            }
            app.ui.tab = TAB.into();
        }
        sync_prepare_from_setup(app);
        sync_machine_from_session(app);
        if let Some(setup) = app.session.cam.setup.as_ref() {
            if !setup.name.trim().is_empty() {
                app.manufacture_workspace.plate_name = setup.name.clone();
            }
        }
        select_first_op_for_stage(app);
        crate::cam_workspace::enter_plate(app);
    } else if active(app) {
        app.ui.tab = app.manufacture_workspace.design_tab.clone();
        if app.ui.tab.is_empty()
            || crate::workspace::render_tab(&app.ui.tab)
            || app.ui.tab == crate::simulation_workspace::TAB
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

pub(crate) fn after_setup_changed(app: &mut SolveApp) {
    sync_prepare_from_setup(app);
}

/// Dedicated Manufacture page (not Design CAD).
pub fn show(app: &mut SolveApp, ui: &mut egui::Ui) {
    ensure_ribbon_tool(app);
    crate::cam_workspace::show_page(
        app,
        ui,
        |app, ui| crate::cam_workspace::machine_dock(app, ui),
        |app, ui| panel(app, ui),
    );
    // Floating actions stay over the plate area via host chrome.
}

pub fn select_stage(app: &mut SolveApp, key: &str) {
    if let Some(stage) = Stage::from_key(key) {
        app.manufacture_workspace.stage = stage;
        app.manufacture_workspace.ribbon_tool = stage.default_tool();
        select_first_op_for_stage(app);
    }
}

fn ensure_ribbon_tool(app: &mut SolveApp) {
    let stage = app.manufacture_workspace.stage;
    if !stage.tools().contains(&app.manufacture_workspace.ribbon_tool) {
        app.manufacture_workspace.ribbon_tool = stage.default_tool();
    }
}

fn select_ribbon_tool(app: &mut SolveApp, tool: RibbonTool) {
    app.manufacture_workspace.ribbon_tool = tool;
    if matches!(app.manufacture_workspace.stage, Stage::Additive | Stage::Subtractive) {
        select_first_op_for_stage(app);
    }
}

fn select_first_op_for_stage(app: &mut SolveApp) {
    let stage = app.manufacture_workspace.stage;
    if matches!(stage, Stage::Material) {
        return;
    }
    let id = app.session.cam.ops.iter().find(|o| stage.matches_kind(o.kind.as_str())).map(|o| o.id);
    if let Some(id) = id {
        let _ = app.run("cam.op.select", json!({"id": id}));
        app.manufacture_workspace.synced_op = None;
    }
}

pub(crate) fn sync_devices_from_prefs(app: &mut SolveApp) {
    let drop = app.preferences.cam_device_drop.trim();
    if drop.is_empty() {
        return;
    }
    let id = if app.preferences.cam_device_id.trim().is_empty() { "linuxcnc" } else { app.preferences.cam_device_id.trim() };
    let name = if app.preferences.cam_device_name.trim().is_empty() { "LinuxCNC" } else { app.preferences.cam_device_name.trim() };
    let axes = app.preferences.cam_device_axes.clamp(3, 5);
    let _ = app.run(
        "cam.device.upsert",
        json!({"id": id, "name": name, "drop_dir": drop, "axes": axes, "kind": "linux_cnc"}),
    );
}

fn sync_prepare_from_setup(app: &mut SolveApp) {
    let Some(setup) = app.session.cam.setup.as_ref() else { return };
    app.manufacture_workspace.axes_choice = match setup.axes.as_str() {
        "4" => 4,
        "5" => 5,
        _ => 3,
    };
    app.manufacture_workspace.tool_axis = [setup.tool_axis.x, setup.tool_axis.y, setup.tool_axis.z];
    app.manufacture_workspace.stock_min = [setup.stock.min.x, setup.stock.min.y, setup.stock.min.z];
    app.manufacture_workspace.stock_max = [setup.stock.max.x, setup.stock.max.y, setup.stock.max.z];
}

fn sync_machine_from_session(app: &mut SolveApp) {
    let m = &app.session.cam.machine.work_volume;
    if !m.is_empty() {
        app.manufacture_workspace.machine_min = [m.min.x, m.min.y, m.min.z];
        app.manufacture_workspace.machine_max = [m.max.x, m.max.y, m.max.z];
    }
}

pub(crate) fn generate_for_stage(app: &mut SolveApp) {
    if app.session.cam.setup.is_none() {
        let _ = app.run("cam.setup.create", json!({"template": true, "from_mesh": true}));
        sync_prepare_from_setup(app);
    }
    // Ensure hybrid WAAM↔CNC ops exist before generating paths.
    if app.session.cam.ops.iter().filter(|o| matches!(o.kind, solidcraft_engine::cam_lib::OpKind::WaamDeposit)).count() < 1 {
        let _ = app.run("cam.template.hybrid", json!({}));
        sync_prepare_from_setup(app);
    }
    let payload = if app.manufacture_workspace.generate_selected_only {
        if let Some(id) = app.session.cam.selected_op {
            json!({"id": id})
        } else {
            app.set_status(app.tr("ui.cam_select_op_first"), true);
            return;
        }
    } else {
        // Full alternating pipeline (Prepare → WAAM → Mill → WAAM → Finish) — not stage-scoped.
        json!({})
    };
    match app.run("cam.op.generate", payload) {
        Ok(v) => {
            let n = v.get("generated").and_then(Value::as_array).map(|a| a.len()).unwrap_or(0);
            let pts = app.session.cam.merged_toolpath().len();
            app.set_status(format!("{} ({n} ops, {pts} pts)", app.tr("ui.cam_generated")), false);
            let (_, h) = preview_z_extent(app);
            app.manufacture_workspace.preview_z = Some(h);
            app.manufacture_workspace.clip_preview = true;
        }
        Err(e) => app.set_status(e, true),
    }
}

pub(crate) fn stage_bar(app: &mut SolveApp, ui: &mut egui::Ui, rect: Rect) {
    ensure_ribbon_tool(app);
    crate::scenario::publish_rect("manufacture:stage_bar", rect);
    let labels: Vec<_> = Stage::ALL.iter().map(|s| app.tr(s.label()).to_string()).collect();
    let selected = Stage::ALL.iter().position(|s| *s == app.manufacture_workspace.stage).unwrap_or(0);
    let gen_label = app.tr_label("Generate All");
    let preview_label = app.tr("ui.cam_preview");
    let actions = [
        StageAction { icon: Some("play"), label: gen_label, enabled: true, primary: true, reason: None },
        StageAction { icon: Some("export"), label: preview_label, enabled: true, primary: false, reason: None },
    ];
    let choice = ui_kit::StageBar::row(ui, rect, false, |ui| {
        ui_kit::StageBar::tabs(ui, selected, &labels.iter().map(String::as_str).collect::<Vec<_>>(), &actions)
    });
    if let Some(choice) = choice {
        for (stage, chip) in Stage::ALL.iter().zip(choice.chips.iter()).filter(|(_, r)| r.is_positive()) {
            crate::scenario::publish_target(&format!("manufacture:stage:{}", stage.key()), *chip);
        }
        if let Some(stage) = choice.stage.and_then(|i| Stage::ALL.get(i)) {
            select_stage(app, stage.key());
        }
        if choice.action == Some(0) {
            generate_for_stage(app);
        }
        if choice.action == Some(1) {
            if let Err(e) = crate::simulation_workspace::enter(app, true) {
                app.set_status(e, true);
            }
        }
    }
    let split = (rect.top() + ui_kit::StageBar::HEADER_HEIGHT).min(rect.bottom());
    crate::scenario::publish_rect("manufacture:stage_header", Rect::from_min_max(rect.min, egui::pos2(rect.right(), split)));
    crate::scenario::publish_rect("manufacture:stage_tools", Rect::from_min_max(egui::pos2(rect.left(), split), rect.max));
    let tools = app.manufacture_workspace.stage.tools();
    let active_tool = app.manufacture_workspace.ribbon_tool;
    // Pass the full stage-bar card: StageBar::row(tools=true) already insets below HEADER_HEIGHT.
    // Passing a pre-split rect double-counts that inset and leaves too little height for tools.
    ui_kit::StageBar::row(ui, rect, true, |ui| {
        let mut picked = None;
        let t = crate::theme::Tokens::get();
        let accent = crate::theme::TabAccent::current(ui.ctx());
        for (i, tool) in tools.iter().enumerate() {
            if i > 0 {
                ui_kit::StageBar::separator(ui);
            }
            let label = app.tr(tool.label());
            let selected = *tool == active_tool;
            let response = ribbon_tool_button(ui, label, tool.icon(), selected, accent.soft, accent.color, t);
            crate::scenario::publish_target(&format!("manufacture:tool:{}", tool.key()), response.rect);
            if response.clicked() {
                picked = Some(*tool);
            }
        }
        if let Some(tool) = picked {
            select_ribbon_tool(app, tool);
            match tool {
                RibbonTool::AutoOrient => auto_orient_on_plate(app),
                RibbonTool::FramePlate => crate::cam_workspace::frame_plate(app),
                _ => {}
            }
        }
    });
}

/// Design-like ribbon tool: icon above label, selection fill centered in the tools row.
fn ribbon_tool_button(
    ui: &mut egui::Ui,
    label: &str,
    icon: &str,
    selected: bool,
    soft: Color32,
    accent: Color32,
    t: crate::theme::Tokens,
) -> egui::Response {
    let font = egui::FontId::proportional(t.font_small);
    let text_w = ui.painter().layout_no_wrap(label.to_string(), font.clone(), t.text).size().x.ceil();
    let icon_side = t.space_16 + t.space_4;
    let width = text_w.max(icon_side) + t.space_12 * 2.0;
    let height = (ui.available_height() - 2.0).max(t.control_height);
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    if selected || response.hovered() {
        ui.painter().rect_filled(rect, t.control_radius, if selected { soft } else { t.hover });
    }
    if selected {
        // Inside stroke stays within the chip so the first tool is not clipped by the row edge.
        ui.painter().rect_stroke(rect, t.control_radius, Stroke::new(1.5, accent), egui::StrokeKind::Inside);
    }
    let icon_rect = Rect::from_center_size(pos2(rect.center().x, rect.top() + t.space_4 + icon_side * 0.5), vec2(icon_side, icon_side));
    crate::icons::paint_icon(ui.painter(), icon_rect, icon, 1.0);
    let text_top = icon_rect.bottom() + t.space_2;
    let text_rect = Rect::from_min_max(pos2(rect.left() + t.space_4, text_top), pos2(rect.right() - t.space_4, rect.bottom() - t.space_2));
    let galley = ui.painter().layout_no_wrap(label.to_string(), font, if selected { accent } else { t.text });
    let at = pos2(text_rect.center().x - galley.size().x * 0.5, text_rect.center().y - galley.size().y * 0.5);
    ui.painter().galley(at, galley, if selected { accent } else { t.text });
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, label));
    response
}

/// Floating Creality-style plate chrome: plate name, AUTO orient, layer progress, actions.
pub(crate) fn viewport_chrome(app: &mut SolveApp, ui: &mut egui::Ui, rect: Rect) {
    if !active(app) {
        return;
    }
    sync_plate_name_from_setup(app);
    let t = crate::theme::Tokens::get();

    // Top-left plate name tab (Creality "A Plate").
    let name_w = 168.0_f32;
    let name_h = 28.0_f32;
    let name_rect = Rect::from_min_size(pos2(rect.left() + 14.0, rect.top() + 12.0), vec2(name_w, name_h));
    ui.painter().rect_filled(name_rect, t.radius_sm, t.panel.gamma_multiply(0.94));
    ui.painter().rect_stroke(name_rect, t.radius_sm, Stroke::new(1.0, t.border), egui::StrokeKind::Outside);
    let mut name_ui = ui.new_child(egui::UiBuilder::new().max_rect(name_rect.shrink2(vec2(8.0, 4.0))).id_salt("cam_plate_name"));
    let mut name = app.manufacture_workspace.plate_name.clone();
    let resp = name_ui.add(egui::TextEdit::singleline(&mut name).desired_width(name_w - 20.0).frame(egui::Frame::NONE));
    if resp.changed() || resp.lost_focus() {
        let trimmed = name.trim();
        app.manufacture_workspace.plate_name = if trimmed.is_empty() {
            crate::cam_plate::default_plate_name().into()
        } else {
            trimmed.to_string()
        };
        apply_plate_name(app);
    }
    crate::scenario::publish_rect("manufacture:plate_name", name_rect);

    // Plate type label under the name tab.
    let type_label = app.tr("ui.cam_plate_type");
    let galley = ui.painter().layout_no_wrap(type_label.to_string(), egui::FontId::proportional(t.font_small), t.text_dim);
    ui.painter().galley(pos2(name_rect.left(), name_rect.bottom() + 4.0), galley, t.text_dim);

    // Creality-style continuous Z scrubber: 0 ..= Zmax, stepless, tooltip "Z:x.xx".
    let path = app.session.cam.merged_toolpath();
    let (_, z_max) = preview_z_extent(app);
    let z_cur = preview_z_value(app);
    let panel_w = 28.0;
    let rail_inner_w = 4.0;
    let panel = Rect::from_min_max(
        pos2(rect.right() - 22.0 - panel_w, rect.top() + crate::viewport::AXIS_VIEW_CLEARANCE + 8.0),
        pos2(rect.right() - 22.0, rect.bottom() - 88.0),
    );
    if panel.height() > 40.0 {
        let green = Color32::from_rgb(0x00, 0xae, 0x42);
        ui.painter().rect_filled(panel, 10.0, t.panel_header.gamma_multiply(0.92));
        ui.painter().rect_stroke(panel, 10.0, Stroke::new(1.0, t.border), egui::StrokeKind::Outside);
        let track = Rect::from_center_size(panel.center(), vec2(rail_inner_w, panel.height() - 24.0));
        ui.painter().rect_filled(track, rail_inner_w * 0.5, t.panel);
        let t_norm = (z_cur / z_max.max(1e-9)) as f32;
        let t_norm = t_norm.clamp(0.0, 1.0);
        let fill = Rect::from_min_max(pos2(track.left(), track.bottom() - t_norm * track.height()), track.max);
        ui.painter().rect_filled(fill, rail_inner_w * 0.5, green);
        let knob_y = track.bottom() - t_norm * track.height();
        let knob_c = pos2(track.center().x, knob_y);
        ui.painter().circle_filled(pos2(track.center().x, track.bottom()), 7.0, green);
        ui.painter().circle_stroke(pos2(track.center().x, track.bottom()), 7.0, Stroke::new(1.5, Color32::from_rgb(0x3d, 0xd1, 0x6e)));
        ui.painter().circle_filled(knob_c, 7.0, green);
        ui.painter().circle_stroke(knob_c, 7.0, Stroke::new(1.5, Color32::from_rgb(0x3d, 0xd1, 0x6e)));

        let hit = panel.expand2(vec2(10.0, 4.0));
        let resp = ui.interact(hit, ui.scope_id().with("cam_mfg_z_rail"), Sense::click_and_drag());
        if resp.dragged() || resp.clicked() {
            if let Some(p) = resp.interact_pointer_pos() {
                let n = ((track.bottom() - p.y) / track.height()).clamp(0.0, 1.0) as f64;
                app.manufacture_workspace.clip_preview = true;
                app.manufacture_workspace.preview_z = Some((n * z_max).clamp(0.0, z_max));
                if path.points.len() >= 2 {
                    seek_preview_z(app, app.manufacture_workspace.preview_z);
                }
                ui.ctx().request_repaint();
            }
        }
        if resp.hovered() || resp.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
        }

        // Creality callout: "Z:2.46" to the left of the knob.
        let tip = format!("Z:{:.2}", preview_z_value(app));
        let galley = ui.painter().layout_no_wrap(tip, egui::FontId::proportional(t.font_small), Color32::WHITE);
        let tip_pad = vec2(8.0, 5.0);
        let tip_size = galley.size() + tip_pad * 2.0;
        let tip_rect = Rect::from_min_size(
            pos2(panel.left() - tip_size.x - 10.0, knob_y - tip_size.y * 0.5),
            tip_size,
        );
        ui.painter().rect_filled(tip_rect, 6.0, t.panel_header);
        ui.painter().rect_stroke(tip_rect, 6.0, Stroke::new(1.0, t.border), egui::StrokeKind::Outside);
        // Small triangle pointing at the knob.
        let tip_mid = tip_rect.right();
        ui.painter().add(egui::Shape::convex_polygon(
            vec![
                pos2(tip_mid, knob_y - 5.0),
                pos2(tip_mid + 6.0, knob_y),
                pos2(tip_mid, knob_y + 5.0),
            ],
            t.panel_header,
            Stroke::NONE,
        ));
        ui.painter().galley(tip_rect.min + tip_pad, galley, Color32::WHITE);
        crate::scenario::publish_rect("manufacture:layer_rail", panel);
    }

    // AUTO / frame live under Prepare tab (setup_quick_actions) — not over the CAD plate.

    // Bottom-right slice / preview / send.
    let btn_h = 36.0;
    let gap = 8.0;
    let labels = [
        (app.tr("ui.cam_slice_plate"), true, "slice"),
        (app.tr("ui.cam_preview"), false, "preview"),
        (app.tr("ui.cam_send_print"), false, "send"),
    ];
    let widths: Vec<f32> = labels
        .iter()
        .map(|(l, _, _)| {
            ui.painter().layout_no_wrap(l.to_string(), egui::FontId::proportional(t.font_body), Color32::WHITE).size().x + 28.0
        })
        .collect();
    let total_w: f32 = widths.iter().sum::<f32>() + gap * (labels.len() as f32 - 1.0);
    let mut x = rect.right() - total_w - 16.0;
    let y = rect.bottom() - btn_h - 16.0;
    for (i, ((label, primary, id), w)) in labels.iter().zip(widths.iter()).enumerate() {
        let r = Rect::from_min_size(pos2(x, y), vec2(*w, btn_h));
        let resp = ui.interact(r, ui.scope_id().with(("cam_mfg_action", *id)), Sense::click());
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
                0 => {
                    generate_for_stage(app);
                    let (_, h) = preview_z_extent(app);
                    app.manufacture_workspace.preview_z = Some(h);
                }
                1 => {
                    if let Err(e) = crate::simulation_workspace::enter(app, true) {
                        app.set_status(e, true);
                    }
                }
                _ => send_to_device(app),
            }
        }
        crate::scenario::publish_rect(&format!("manufacture:action:{id}"), r);
        x += *w + gap;
    }

    // Bottom-left stock / plate card.
    if let Some(setup) = app.session.cam.setup.as_ref() {
        let s = &setup.stock;
        let size = [(s.max.x - s.min.x).abs(), (s.max.y - s.min.y).abs(), (s.max.z - s.min.z).abs()];
        let text = format!(
            "{}\n{} {:.2} × {:.2} × {:.2} mm",
            app.manufacture_workspace.plate_name,
            app.tr("ui.cam_size"),
            size[0],
            size[1],
            size[2]
        );
        let galley = ui.painter().layout(text, egui::FontId::proportional(t.font_small), t.text, 220.0);
        let card = Rect::from_min_size(pos2(rect.left() + 12.0, rect.bottom() - galley.size().y - 28.0), galley.size() + vec2(16.0, 12.0));
        ui.painter().rect_filled(card, t.radius_sm, t.panel.gamma_multiply(0.9));
        ui.painter().rect_stroke(card, t.radius_sm, Stroke::new(1.0, t.border), egui::StrokeKind::Outside);
        ui.painter().galley(card.min + vec2(8.0, 6.0), galley, t.text);
        crate::scenario::publish_rect("manufacture:stock_card", card);
    }
}

fn sync_plate_name_from_setup(app: &mut SolveApp) {
    if let Some(setup) = app.session.cam.setup.as_ref() {
        let n = setup.name.trim();
        if !n.is_empty() && app.manufacture_workspace.plate_name != n {
            // Prefer the session name once a setup exists, unless the user is mid-edit (same string).
            if app.manufacture_workspace.plate_name == crate::cam_plate::default_plate_name() || setup.name == app.manufacture_workspace.plate_name {
                app.manufacture_workspace.plate_name = setup.name.clone();
            }
        }
    }
}

fn apply_plate_name(app: &mut SolveApp) {
    if app.session.cam.setup.is_none() {
        let _ = app.run("cam.setup.create", json!({"template": false, "from_mesh": true, "name": app.manufacture_workspace.plate_name}));
        sync_prepare_from_setup(app);
        return;
    }
    let name = app.manufacture_workspace.plate_name.clone();
    match app.run("cam.setup.update", json!({"name": name})) {
        Ok(_) => {}
        Err(e) => app.set_status(e, true),
    }
}

fn seek_preview_z(app: &mut SolveApp, z_rel: Option<f64>) {
    let path = app.session.cam.merged_toolpath();
    if path.points.is_empty() {
        return;
    }
    let cum = path.cumulative_lengths();
    let mut s = 0.0;
    if let Some(z_rel) = z_rel {
        let (z0, _) = preview_z_extent(app);
        let z_cut = z0 + z_rel;
        for (i, w) in path.points.iter().enumerate() {
            if w.p.z <= z_cut + 1e-6 {
                s = cum[i];
            }
        }
    }
    let _ = app.run("cam.sim.seek", json!({"s": s}));
}

/// Lay the part flat on the plate: rotate thinnest AABB axis to Z, then sit on stock Z.
fn auto_orient_on_plate(app: &mut SolveApp) {
    if app.session.cam.setup.is_none() {
        let _ = app.run(
            "cam.setup.create",
            json!({"template": false, "from_mesh": true, "name": app.manufacture_workspace.plate_name}),
        );
        sync_prepare_from_setup(app);
    }
    let Some(occ) = app.session.doc.occurrences.first().map(|o| o.id) else {
        app.set_status(app.tr("ui.cam_auto_orient_no_part"), true);
        return;
    };
    let bounds = crate::viewport::scene_bounds(app);
    if bounds.is_empty() {
        app.set_status(app.tr("ui.cam_auto_orient_no_part"), true);
        return;
    }
    let ext = [(bounds.max.x - bounds.min.x).abs(), (bounds.max.y - bounds.min.y).abs(), (bounds.max.z - bounds.min.z).abs()];
    let mut thinnest = 2usize;
    for i in 0..3 {
        if ext[i] < ext[thinnest] {
            thinnest = i;
        }
    }
    match thinnest {
        0 => {
            let _ = app.run("occurrence.move", json!({"occurrence": occ, "axis": [0.0, 1.0, 0.0], "angle": "90 deg", "capture": false}));
        }
        1 => {
            let _ = app.run("occurrence.move", json!({"occurrence": occ, "axis": [1.0, 0.0, 0.0], "angle": "90 deg", "capture": false}));
        }
        _ => {}
    }
    let bounds = crate::viewport::scene_bounds(app);
    let plate_z = app.session.cam.setup.as_ref().map(|s| s.stock.min.z).unwrap_or(0.0);
    if !bounds.is_empty() {
        let dz = plate_z - bounds.min.z;
        if dz.abs() > 1e-4 {
            let _ = app.run("occurrence.move", json!({"occurrence": occ, "translate": [0.0, 0.0, dz], "capture": false}));
        }
    }
    match app.run("cam.setup.update", json!({"from_mesh": true})) {
        Ok(_) => {
            sync_prepare_from_setup(app);
            crate::cam_workspace::frame_plate(app);
            app.set_status(app.tr("ui.cam_auto_orient_done"), false);
        }
        Err(e) => app.set_status(e, true),
    }
}

pub(crate) fn send_to_device(app: &mut SolveApp) {
    sync_devices_from_prefs(app);
    let id = if app.preferences.cam_device_id.trim().is_empty() {
        "linuxcnc".to_string()
    } else {
        app.preferences.cam_device_id.trim().to_string()
    };
    match app.run("cam.device.send", json!({"device": id, "file_name": "solidcraft.ngc"})) {
        Ok(v) => app.set_status(format!("{}: {}", app.tr("ui.cam_sent"), v.get("path").and_then(Value::as_str).unwrap_or("?")), false),
        Err(e) => app.set_status(e, true),
    }
}

fn pipeline_strip(app: &mut SolveApp, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(app.tr("ui.cam_pipeline")).strong());
        let steps = [
            ("prepare", "①"),
            ("waam_deposit", "②WAAM"),
            ("mill_rough", "③Mill"),
            ("waam_deposit", "④+WAAM"),
            ("mill_finish", "⑤Finish"),
        ];
        // Show status from ops in order (first match per slot by walking ops).
        let ops = &app.session.cam.ops;
        let mut used = vec![false; ops.len()];
        for (kind, label) in steps {
            let mut pts = 0u64;
            let mut found = false;
            for (i, op) in ops.iter().enumerate() {
                if used[i] {
                    continue;
                }
                if op.kind.as_str() == kind {
                    used[i] = true;
                    found = true;
                    pts = op.toolpath.as_ref().map(|t| t.len() as u64).unwrap_or(0);
                    break;
                }
            }
            let ok = found && pts > 0;
            let text = if found { format!("{label}:{pts}") } else { format!("{label}:—") };
            let color = if ok {
                egui::Color32::from_rgb(0x2e, 0x9b, 0x5e)
            } else if found {
                egui::Color32::from_rgb(0xb0, 0x86, 0x2c)
            } else {
                egui::Color32::GRAY
            };
            ui.colored_label(color, text);
        }
    });
    ui.add_space(4.0);
}

fn export_ngc(app: &mut SolveApp) {
    let path = std::env::temp_dir().join("solidcraft-cam-export.ngc");
    match app.run("cam.toolpath.export_gcode", json!({"path": path.to_string_lossy()})) {
        Ok(_) => app.set_status(format!("{}: {}", app.tr("ui.cam_exported"), path.display()), false),
        Err(e) => app.set_status(e, true),
    }
}

fn panel(app: &mut SolveApp, ui: &mut egui::Ui) {
    ensure_ribbon_tool(app);
    ui.add_space(4.0);
    let title = app.tr(app.manufacture_workspace.ribbon_tool.label()).to_string();
    ui.label(egui::RichText::new(title).strong().size(crate::theme::Tokens::get().font_body));
    ui.add_space(4.0);
    match (app.manufacture_workspace.stage, app.manufacture_workspace.ribbon_tool) {
        (Stage::Prepare, RibbonTool::LayerSpacing) => layer_spacing_panel(app, ui),
        (Stage::Prepare, RibbonTool::Axes) => axes_panel(app, ui),
        (Stage::Prepare, RibbonTool::AutoOrient) => auto_orient_panel(app, ui),
        (Stage::Prepare, RibbonTool::FramePlate) => frame_plate_panel(app, ui),
        (Stage::Material, RibbonTool::Wire) => wire_panel(app, ui),
        (Stage::Material, RibbonTool::Stock) => stock_panel(app, ui),
        (Stage::Additive, RibbonTool::Quality) => additive_quality_panel(app, ui),
        (Stage::Additive, RibbonTool::Walls) => additive_walls_panel(app, ui),
        (Stage::Additive, RibbonTool::TopBottom) => additive_top_bottom_panel(app, ui),
        (Stage::Additive, RibbonTool::Infill) => additive_infill_panel(app, ui),
        (Stage::Additive, RibbonTool::WaamMaterial) => additive_material_panel(app, ui),
        (Stage::Additive, RibbonTool::Speed) => additive_speed_panel(app, ui),
        (Stage::Additive, RibbonTool::Travel) => additive_travel_panel(app, ui),
        (Stage::Additive, RibbonTool::Cooling) => additive_cooling_panel(app, ui),
        (Stage::Additive, RibbonTool::Support) => additive_support_panel(app, ui),
        (Stage::Additive, RibbonTool::Adhesion) => additive_adhesion_panel(app, ui),
        (Stage::Additive, RibbonTool::DualExtrusion) => additive_dual_panel(app, ui),
        (Stage::Additive, RibbonTool::MeshFixes) => additive_mesh_fixes_panel(app, ui),
        (Stage::Additive, RibbonTool::SpecialModes) => additive_special_panel(app, ui),
        (Stage::Additive, RibbonTool::Experimental) => additive_experimental_panel(app, ui),
        (Stage::Subtractive, RibbonTool::Tool) => mill_tool_panel(app, ui),
        (Stage::Subtractive, RibbonTool::Process | RibbonTool::MillOperations) => mill_operations_panel(app, ui),
        (Stage::Subtractive, RibbonTool::Precision | RibbonTool::MillHeights) => mill_heights_panel(app, ui),
        (Stage::Subtractive, RibbonTool::MillFeeds) => mill_feeds_panel(app, ui),
        (Stage::Subtractive, RibbonTool::MillDressup) => mill_dressup_panel(app, ui),
        (Stage::Subtractive, RibbonTool::MillCoolant) => mill_coolant_panel(app, ui),
        (Stage::Subtractive, RibbonTool::Mill3D) => mill_3d_panel(app, ui),
        (Stage::Subtractive, RibbonTool::MillPost) => mill_post_panel(app, ui),
        (Stage::Subtractive, RibbonTool::Other) => mill_other_panel(app, ui),
        _ => {
            ui.label(app.tr("ui.cam_prepare_hint"));
        }
    }
}

fn auto_orient_panel(app: &mut SolveApp, ui: &mut egui::Ui) {
    ui.label(app.tr("ui.cam_ribbon_auto_orient_hint"));
    ui.add_space(6.0);
    if ui.button(app.tr("ui.cam_auto_orient")).clicked() {
        auto_orient_on_plate(app);
    }
}

fn frame_plate_panel(app: &mut SolveApp, ui: &mut egui::Ui) {
    ui.label(app.tr("ui.cam_ribbon_frame_plate_hint"));
    ui.add_space(6.0);
    if ui.button(app.tr("ui.cam_frame_plate")).clicked() {
        crate::cam_workspace::frame_plate(app);
    }
}

fn layer_spacing_panel(app: &mut SolveApp, ui: &mut egui::Ui) {
    ui.label(app.tr("ui.cam_ribbon_layer_spacing_hint"));
    setup_quick_actions(app, ui);
    ui.add_space(6.0);
    sync_selected_op_edits(app);
    egui::Grid::new("cam_layer_spacing").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
        ui.label(app.tr("ui.cam_param_layer_height"));
        ui.add(egui::DragValue::new(&mut app.manufacture_workspace.edit_layer_height).speed(0.05).suffix(" mm"));
        ui.end_row();
        ui.label(app.tr("ui.cam_param_stepdown"));
        ui.add(egui::DragValue::new(&mut app.manufacture_workspace.edit_stepdown).speed(0.1).suffix(" mm"));
        ui.end_row();
        ui.label(app.tr("ui.cam_param_clear_z"));
        ui.add(egui::DragValue::new(&mut app.manufacture_workspace.edit_clear_z).speed(0.5).suffix(" mm"));
        ui.end_row();
    });
    apply_params_button(app, ui);
}

fn axes_panel(app: &mut SolveApp, ui: &mut egui::Ui) {
    ui.label(app.tr("ui.cam_ribbon_axes_hint"));
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        if ui.button(app.tr("ui.cam_auto_orient")).clicked() {
            auto_orient_on_plate(app);
        }
        if ui.button(app.tr("ui.cam_frame_plate")).clicked() {
            crate::cam_workspace::frame_plate(app);
        }
    });
    ui.add_space(4.0);
    ui.label(egui::RichText::new(app.tr("ui.cam_setup_params")).strong());
    ui.horizontal(|ui| {
        ui.label(app.tr("ui.cam_axes"));
        ui.add(egui::DragValue::new(&mut app.manufacture_workspace.axes_choice).range(3..=5));
    });
    ui.horizontal(|ui| {
        ui.label(app.tr("ui.cam_tool_axis"));
        for v in &mut app.manufacture_workspace.tool_axis {
            ui.add(egui::DragValue::new(v).speed(0.01).range(-1.0..=1.0));
        }
    });
    if ui.button(app.tr_label("Apply Setup")).clicked() {
        apply_setup(app, false);
    }
}

fn wire_panel(app: &mut SolveApp, ui: &mut egui::Ui) {
    ui.label(app.tr("ui.cam_ribbon_wire_hint"));
    ui.add_space(4.0);
    process_picker(app, ui, Some("waam_deposit"));
    sync_selected_op_edits(app);
    egui::Grid::new("cam_wire").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
        ui.label(app.tr("ui.cam_param_tool_diameter"));
        ui.add(egui::DragValue::new(&mut app.manufacture_workspace.edit_tool_diameter).speed(0.1).suffix(" mm"));
        ui.end_row();
        ui.label(app.tr("ui.cam_param_layer_height"));
        ui.add(egui::DragValue::new(&mut app.manufacture_workspace.edit_layer_height).speed(0.05).suffix(" mm"));
        ui.end_row();
    });
    apply_params_button(app, ui);
}

fn stock_panel(app: &mut SolveApp, ui: &mut egui::Ui) {
    ui.label(app.tr("ui.cam_ribbon_stock_hint"));
    ui.horizontal(|ui| {
        if ui.button(app.tr_label("Stock from Mesh")).clicked() {
            if app.session.cam.setup.is_none() {
                let _ = app.run("cam.setup.create", json!({"from_mesh": true, "template": false}));
            } else {
                let _ = app.run("cam.setup.update", json!({"from_mesh": true}));
            }
            sync_prepare_from_setup(app);
            app.set_status(app.tr("ui.cam_stock_from_mesh"), false);
        }
        if ui.button(app.tr_label("Add Fixture")).clicked() {
            if app.session.cam.setup.is_none() {
                let _ = app.run("cam.setup.create", json!({"template": false}));
            }
            let _ = app.run("cam.setup.update", json!({"add_fixture": true}));
            app.set_status(app.tr("ui.cam_fixture_added"), false);
        }
    });
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.label("stock min");
        for v in &mut app.manufacture_workspace.stock_min {
            ui.add(egui::DragValue::new(v).speed(0.5));
        }
    });
    ui.horizontal(|ui| {
        ui.label("stock max");
        for v in &mut app.manufacture_workspace.stock_max {
            ui.add(egui::DragValue::new(v).speed(0.5));
        }
    });
    if ui.button(app.tr_label("Apply Setup")).clicked() {
        apply_setup(app, true);
    }
    ui.add_space(8.0);
    machine_device_block(app, ui);
}

fn additive_quality_panel(app: &mut SolveApp, ui: &mut egui::Ui) {
    ui.label(egui::RichText::new(app.tr("ui.cam_ops_waam")).strong());
    ops_list_and_params(app, ui, false);
    sync_selected_op_edits(app);
    egui::CollapsingHeader::new(app.tr("ui.cam_group_layer")).default_open(true).show(ui, |ui| {
        egui::Grid::new("cam_add_quality").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
            ui.label(app.tr("ui.cam_param_layer_height"));
            ui.add(egui::DragValue::new(&mut app.manufacture_workspace.edit_layer_height).speed(0.05).suffix(" mm"));
            ui.end_row();
            ui.label(app.tr("ui.cam_param_max_layers"));
            ui.add(egui::DragValue::new(&mut app.manufacture_workspace.edit_max_layers).range(1..=500));
            ui.end_row();
            ui.label(app.tr("ui.cam_param_bead_width"));
            ui.add(egui::DragValue::new(&mut app.manufacture_workspace.edit_bead_width).speed(0.1).suffix(" mm"));
            ui.end_row();
            ui.label(app.tr("ui.cam_param_pattern"));
            egui::ComboBox::from_id_salt("cam_waam_pattern")
                .selected_text(app.manufacture_workspace.edit_pattern.clone())
                .show_ui(ui, |ui| {
                    for p in ["zigzag", "weave", "contour"] {
                        if ui.selectable_label(app.manufacture_workspace.edit_pattern == p, p).clicked() {
                            app.manufacture_workspace.edit_pattern = p.into();
                        }
                    }
                });
            ui.end_row();
        });
    });
    ui.horizontal(|ui| {
        ui.label(app.tr("ui.cam_schedule_layers"));
        ui.add(egui::DragValue::new(&mut app.manufacture_workspace.schedule_layers).range(1..=200));
        if ui.button(app.tr_label("Apply Schedule")).clicked() {
            let n = app.manufacture_workspace.schedule_layers;
            match app.run("cam.schedule.set", json!({"layers": n})) {
                Ok(_) => app.set_status(app.tr("ui.cam_schedule_applied"), false),
                Err(e) => app.set_status(e, true),
            }
        }
    });
    apply_params_button(app, ui);
}

fn additive_walls_panel(app: &mut SolveApp, ui: &mut egui::Ui) {
    ui.label(app.tr("ui.cam_ribbon_walls_hint"));
    sync_selected_op_edits(app);
    egui::Grid::new("cam_add_walls").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
        ui.label(app.tr("ui.cam_param_wall_line_count"));
        ui.add(egui::DragValue::new(&mut app.manufacture_workspace.edit_wall_line_count).range(0..=20));
        ui.end_row();
        ui.label(app.tr("ui.cam_param_wall_thickness"));
        ui.add(egui::DragValue::new(&mut app.manufacture_workspace.edit_wall_thickness).speed(0.1).suffix(" mm"));
        ui.end_row();
        ui.label(app.tr("ui.cam_param_bead_width"));
        ui.add(egui::DragValue::new(&mut app.manufacture_workspace.edit_bead_width).speed(0.1).suffix(" mm"));
        ui.end_row();
        ui.label(app.tr("ui.cam_param_z_seam"));
        egui::ComboBox::from_id_salt("cam_z_seam")
            .selected_text(app.manufacture_workspace.edit_z_seam.clone())
            .show_ui(ui, |ui| {
                for s in ["shortest", "random", "sharpest_corner", "user_specified"] {
                    if ui.selectable_label(app.manufacture_workspace.edit_z_seam == s, s).clicked() {
                        app.manufacture_workspace.edit_z_seam = s.into();
                    }
                }
            });
        ui.end_row();
        ui.label(app.tr("ui.cam_param_horizontal_expansion"));
        ui.add(egui::DragValue::new(&mut app.manufacture_workspace.edit_horizontal_expansion).speed(0.05).suffix(" mm"));
        ui.end_row();
    });
    { let label = app.tr("ui.cam_param_outer_before_inner").to_string(); ui.checkbox(&mut app.manufacture_workspace.edit_outer_before_inner, label); }
    apply_params_button(app, ui);
}

fn additive_top_bottom_panel(app: &mut SolveApp, ui: &mut egui::Ui) {
    ui.label(app.tr("ui.cam_ribbon_top_bottom_hint"));
    sync_selected_op_edits(app);
    egui::Grid::new("cam_add_top_bottom").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
        ui.label(app.tr("ui.cam_param_top_layers"));
        ui.add(egui::DragValue::new(&mut app.manufacture_workspace.edit_top_layers).range(0..=100));
        ui.end_row();
        ui.label(app.tr("ui.cam_param_bottom_layers"));
        ui.add(egui::DragValue::new(&mut app.manufacture_workspace.edit_bottom_layers).range(0..=100));
        ui.end_row();
    });
    { let label = app.tr("ui.cam_param_ironing").to_string(); ui.checkbox(&mut app.manufacture_workspace.edit_ironing, label); }
    apply_params_button(app, ui);
}

fn additive_infill_panel(app: &mut SolveApp, ui: &mut egui::Ui) {
    ui.label(app.tr("ui.cam_ribbon_infill_hint"));
    sync_selected_op_edits(app);
    egui::Grid::new("cam_add_infill").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
        ui.label(app.tr("ui.cam_param_infill_density"));
        ui.add(egui::DragValue::new(&mut app.manufacture_workspace.edit_infill_density).speed(0.01).range(0.0..=1.0).suffix(" ×"));
        ui.end_row();
        ui.label(app.tr("ui.cam_param_pattern"));
        egui::ComboBox::from_id_salt("cam_infill_pattern")
            .selected_text(app.manufacture_workspace.edit_pattern.clone())
            .show_ui(ui, |ui| {
                for p in ["zigzag", "weave", "contour"] {
                    if ui.selectable_label(app.manufacture_workspace.edit_pattern == p, p).clicked() {
                        app.manufacture_workspace.edit_pattern = p.into();
                    }
                }
            });
        ui.end_row();
        ui.label(app.tr("ui.cam_param_infill_overlap"));
        ui.add(egui::DragValue::new(&mut app.manufacture_workspace.edit_infill_overlap).speed(0.05).suffix(" mm"));
        ui.end_row();
        ui.label(app.tr("ui.cam_param_stepover"));
        ui.add(egui::DragValue::new(&mut app.manufacture_workspace.edit_stepover).speed(0.01).range(0.05..=1.0));
        ui.end_row();
        ui.label(app.tr("ui.cam_param_allowance"));
        ui.add(egui::DragValue::new(&mut app.manufacture_workspace.edit_allowance).speed(0.05).suffix(" mm"));
        ui.end_row();
    });
    { let label = app.tr("ui.cam_param_infill_before_walls").to_string(); ui.checkbox(&mut app.manufacture_workspace.edit_infill_before_walls, label); }
    apply_params_button(app, ui);
}

fn additive_material_panel(app: &mut SolveApp, ui: &mut egui::Ui) {
    ui.label(app.tr("ui.cam_ribbon_waam_material_hint"));
    process_picker(app, ui, Some("waam_deposit"));
    sync_selected_op_edits(app);
    egui::Grid::new("cam_add_material").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
        ui.label(app.tr("ui.cam_param_wfs"));
        ui.add(egui::DragValue::new(&mut app.manufacture_workspace.edit_wfs).speed(50.0).suffix(" mm/min"));
        ui.end_row();
        ui.label(app.tr("ui.cam_param_voltage"));
        ui.add(egui::DragValue::new(&mut app.manufacture_workspace.edit_voltage).speed(0.5).suffix(" V"));
        ui.end_row();
        ui.label(app.tr("ui.cam_param_print_temperature"));
        ui.add(egui::DragValue::new(&mut app.manufacture_workspace.edit_print_temperature).speed(1.0).suffix(" °C"));
        ui.end_row();
        ui.label(app.tr("ui.cam_param_bed_temperature"));
        ui.add(egui::DragValue::new(&mut app.manufacture_workspace.edit_bed_temperature).speed(1.0).suffix(" °C"));
        ui.end_row();
        ui.label(app.tr("ui.cam_param_retraction_distance"));
        ui.add(egui::DragValue::new(&mut app.manufacture_workspace.edit_retraction_distance).speed(0.1).suffix(" mm"));
        ui.end_row();
        ui.label(app.tr("ui.cam_param_retraction_speed"));
        ui.add(egui::DragValue::new(&mut app.manufacture_workspace.edit_retraction_speed).speed(10.0).suffix(" mm/min"));
        ui.end_row();
    });
    { let label = app.tr("ui.cam_param_retraction_enable").to_string(); ui.checkbox(&mut app.manufacture_workspace.edit_retraction_enable, label); }
    apply_params_button(app, ui);
}

fn additive_speed_panel(app: &mut SolveApp, ui: &mut egui::Ui) {
    ui.label(app.tr("ui.cam_ribbon_speed_hint"));
    sync_selected_op_edits(app);
    egui::Grid::new("cam_add_speed").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
        ui.label(app.tr("ui.cam_param_feed"));
        ui.add(egui::DragValue::new(&mut app.manufacture_workspace.edit_feed).speed(10.0).suffix(" mm/min"));
        ui.end_row();
        ui.label(app.tr("ui.cam_param_wall_feed"));
        ui.add(egui::DragValue::new(&mut app.manufacture_workspace.edit_wall_feed).speed(10.0).suffix(" mm/min"));
        ui.end_row();
        ui.label(app.tr("ui.cam_param_infill_feed"));
        ui.add(egui::DragValue::new(&mut app.manufacture_workspace.edit_infill_feed).speed(10.0).suffix(" mm/min"));
        ui.end_row();
        ui.label(app.tr("ui.cam_param_travel_feed"));
        ui.add(egui::DragValue::new(&mut app.manufacture_workspace.edit_travel_feed).speed(10.0).suffix(" mm/min"));
        ui.end_row();
        ui.label(app.tr("ui.cam_param_initial_layer_feed"));
        ui.add(egui::DragValue::new(&mut app.manufacture_workspace.edit_initial_layer_feed).speed(10.0).suffix(" mm/min"));
        ui.end_row();
        ui.label(app.tr("ui.cam_param_spindle"));
        ui.add(egui::DragValue::new(&mut app.manufacture_workspace.edit_spindle).speed(100.0).suffix(" rpm"));
        ui.end_row();
    });
    apply_params_button(app, ui);
}

fn additive_travel_panel(app: &mut SolveApp, ui: &mut egui::Ui) {
    ui.label(app.tr("ui.cam_ribbon_travel_hint"));
    sync_selected_op_edits(app);
    egui::Grid::new("cam_add_travel").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
        ui.label(app.tr("ui.cam_param_z_hop"));
        ui.add(egui::DragValue::new(&mut app.manufacture_workspace.edit_z_hop).speed(0.1).suffix(" mm"));
        ui.end_row();
        ui.label(app.tr("ui.cam_param_clear_z"));
        ui.add(egui::DragValue::new(&mut app.manufacture_workspace.edit_clear_z).speed(0.5).suffix(" mm"));
        ui.end_row();
        ui.label(app.tr("ui.cam_param_travel_feed"));
        ui.add(egui::DragValue::new(&mut app.manufacture_workspace.edit_travel_feed).speed(10.0).suffix(" mm/min"));
        ui.end_row();
    });
    { let label = app.tr("ui.cam_param_combing").to_string(); ui.checkbox(&mut app.manufacture_workspace.edit_combing, label); }
    { let label = app.tr("ui.cam_param_avoid_printed").to_string(); ui.checkbox(&mut app.manufacture_workspace.edit_avoid_printed, label); }
    apply_params_button(app, ui);
}

fn additive_cooling_panel(app: &mut SolveApp, ui: &mut egui::Ui) {
    ui.label(app.tr("ui.cam_ribbon_cooling_hint"));
    sync_selected_op_edits(app);
    { let label = app.tr("ui.cam_param_cooling_enable").to_string(); ui.checkbox(&mut app.manufacture_workspace.edit_cooling_enable, label); }
    egui::Grid::new("cam_add_cooling").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
        ui.label(app.tr("ui.cam_param_interpass_wait"));
        ui.add(egui::DragValue::new(&mut app.manufacture_workspace.edit_interpass_wait_s).speed(0.5).suffix(" s"));
        ui.end_row();
        ui.label(app.tr("ui.cam_param_fan_speed"));
        ui.add(egui::DragValue::new(&mut app.manufacture_workspace.edit_fan_speed).speed(1.0).range(0.0..=100.0).suffix(" %"));
        ui.end_row();
    });
    apply_params_button(app, ui);
}

fn additive_support_panel(app: &mut SolveApp, ui: &mut egui::Ui) {
    ui.label(app.tr("ui.cam_ribbon_support_hint"));
    ui.horizontal(|ui| {
        if ui.button(app.tr_label("Add Fixture")).clicked() {
            if app.session.cam.setup.is_none() {
                let _ = app.run("cam.setup.create", json!({"template": false}));
            }
            let _ = app.run("cam.setup.update", json!({"add_fixture": true}));
            app.set_status(app.tr("ui.cam_fixture_added"), false);
        }
    });
    sync_selected_op_edits(app);
    { let label = app.tr("ui.cam_param_support_enable").to_string(); ui.checkbox(&mut app.manufacture_workspace.edit_support_enable, label); }
    egui::Grid::new("cam_add_support").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
        ui.label(app.tr("ui.cam_param_support_angle"));
        ui.add(egui::DragValue::new(&mut app.manufacture_workspace.edit_support_angle).speed(1.0).range(0.0..=90.0).suffix(" °"));
        ui.end_row();
        ui.label(app.tr("ui.cam_param_support_density"));
        ui.add(egui::DragValue::new(&mut app.manufacture_workspace.edit_support_density).speed(0.01).range(0.0..=1.0));
        ui.end_row();
        ui.label(app.tr("ui.cam_param_support_pattern"));
        egui::ComboBox::from_id_salt("cam_support_pattern")
            .selected_text(app.manufacture_workspace.edit_support_pattern.clone())
            .show_ui(ui, |ui| {
                for p in ["lines", "grid", "triangles", "concentric", "zigzag"] {
                    if ui.selectable_label(app.manufacture_workspace.edit_support_pattern == p, p).clicked() {
                        app.manufacture_workspace.edit_support_pattern = p.into();
                    }
                }
            });
        ui.end_row();
        ui.label(app.tr("ui.cam_param_clear_z"));
        ui.add(egui::DragValue::new(&mut app.manufacture_workspace.edit_clear_z).speed(0.5).suffix(" mm"));
        ui.end_row();
    });
    apply_params_button(app, ui);
}

fn additive_adhesion_panel(app: &mut SolveApp, ui: &mut egui::Ui) {
    ui.label(app.tr("ui.cam_ribbon_adhesion_hint"));
    sync_selected_op_edits(app);
    egui::Grid::new("cam_add_adhesion").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
        ui.label(app.tr("ui.cam_param_adhesion_type"));
        egui::ComboBox::from_id_salt("cam_adhesion_type")
            .selected_text(app.manufacture_workspace.edit_adhesion_type.clone())
            .show_ui(ui, |ui| {
                for t in ["none", "skirt", "brim", "raft"] {
                    if ui.selectable_label(app.manufacture_workspace.edit_adhesion_type == t, t).clicked() {
                        app.manufacture_workspace.edit_adhesion_type = t.into();
                    }
                }
            });
        ui.end_row();
        ui.label(app.tr("ui.cam_param_brim_width"));
        ui.add(egui::DragValue::new(&mut app.manufacture_workspace.edit_brim_width).speed(0.5).suffix(" mm"));
        ui.end_row();
        ui.label(app.tr("ui.cam_param_skirt_distance"));
        ui.add(egui::DragValue::new(&mut app.manufacture_workspace.edit_skirt_distance).speed(0.5).suffix(" mm"));
        ui.end_row();
    });
    apply_params_button(app, ui);
}

fn additive_dual_panel(app: &mut SolveApp, ui: &mut egui::Ui) {
    ui.label(app.tr("ui.cam_ribbon_dual_hint"));
    sync_selected_op_edits(app);
    { let label = app.tr("ui.cam_param_dual_extrusion").to_string(); ui.checkbox(&mut app.manufacture_workspace.edit_dual_extrusion, label); }
    egui::Grid::new("cam_add_dual").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
        ui.label(app.tr("ui.cam_param_extruder_count"));
        ui.add(egui::DragValue::new(&mut app.manufacture_workspace.edit_extruder_count).range(1..=4));
        ui.end_row();
    });
    apply_params_button(app, ui);
}

fn additive_mesh_fixes_panel(app: &mut SolveApp, ui: &mut egui::Ui) {
    ui.label(app.tr("ui.cam_ribbon_mesh_fixes_hint"));
    sync_selected_op_edits(app);
    { let label = app.tr("ui.cam_param_remove_all_holes").to_string(); ui.checkbox(&mut app.manufacture_workspace.edit_remove_all_holes, label); }
    { let label = app.tr("ui.cam_param_union_overlapping").to_string(); ui.checkbox(&mut app.manufacture_workspace.edit_union_overlapping, label); }
    egui::Grid::new("cam_add_mesh_fixes").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
        ui.label(app.tr("ui.cam_param_max_resolution"));
        ui.add(egui::DragValue::new(&mut app.manufacture_workspace.edit_max_resolution).speed(0.05).suffix(" mm"));
        ui.end_row();
    });
    apply_params_button(app, ui);
}

fn additive_special_panel(app: &mut SolveApp, ui: &mut egui::Ui) {
    ui.label(app.tr("ui.cam_ribbon_special_hint"));
    sync_selected_op_edits(app);
    { let label = app.tr("ui.cam_param_spiralize").to_string(); ui.checkbox(&mut app.manufacture_workspace.edit_spiralize, label); }
    { let label = app.tr("ui.cam_param_draft_shield").to_string(); ui.checkbox(&mut app.manufacture_workspace.edit_draft_shield, label); }
    apply_params_button(app, ui);
    ui.add_space(10.0);
    pipeline_strip(app, ui);
    ui.label(egui::RichText::new(app.tr("ui.cam_ops_waam")).strong());
    let gen_sel = app.tr("ui.cam_gen_selected").to_string();
    ui.checkbox(&mut app.manufacture_workspace.generate_selected_only, gen_sel);
    ops_list_and_params(app, ui, false);
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        if ui.button(app.tr_label("Add WAAM")).clicked() {
            let _ = app.run("cam.op.add", json!({"kind": "waam_deposit", "process": "steel-waam-2mm"}));
        }
        if ui.button(app.tr_label("Generate Stage")).clicked() {
            app.manufacture_workspace.generate_selected_only = false;
            generate_for_stage(app);
        }
        if ui.button(app.tr_label("Generate All")).clicked() {
            match app.run("cam.op.generate", json!({})) {
                Ok(_) => app.set_status(app.tr("ui.cam_generated"), false),
                Err(e) => app.set_status(e, true),
            }
        }
    });
    ui.add_space(8.0);
    output_actions(app, ui);
}

fn additive_experimental_panel(app: &mut SolveApp, ui: &mut egui::Ui) {
    ui.label(app.tr("ui.cam_ribbon_experimental_hint"));
    sync_selected_op_edits(app);
    { let label = app.tr("ui.cam_param_fuzzy_skin").to_string(); ui.checkbox(&mut app.manufacture_workspace.edit_fuzzy_skin, label); }
    { let label = app.tr("ui.cam_param_ironing").to_string(); ui.checkbox(&mut app.manufacture_workspace.edit_ironing, label); }
    apply_params_button(app, ui);
}

fn mill_tool_panel(app: &mut SolveApp, ui: &mut egui::Ui) {
    ui.label(app.tr("ui.cam_ribbon_mill_tool_hint"));
    ui.label(egui::RichText::new(app.tr("ui.cam_ops_mill")).strong());
    ops_list_and_params(app, ui, false);
    sync_selected_op_edits(app);
    egui::Grid::new("cam_mill_tool").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
        ui.label(app.tr("ui.cam_param_tool_id"));
        ui.text_edit_singleline(&mut app.manufacture_workspace.edit_tool_id);
        ui.end_row();
        ui.label(app.tr("ui.cam_param_tool_number"));
        ui.add(egui::DragValue::new(&mut app.manufacture_workspace.edit_tool_number).range(0..=99));
        ui.end_row();
        ui.label(app.tr("ui.cam_param_tool_diameter"));
        ui.add(egui::DragValue::new(&mut app.manufacture_workspace.edit_tool_diameter).speed(0.1).suffix(" mm"));
        ui.end_row();
        ui.label(app.tr("ui.cam_param_tool_length"));
        ui.add(egui::DragValue::new(&mut app.manufacture_workspace.edit_tool_length).speed(0.5).suffix(" mm"));
        ui.end_row();
        ui.label(app.tr("ui.cam_param_tool_flute_length"));
        ui.add(egui::DragValue::new(&mut app.manufacture_workspace.edit_tool_flute_length).speed(0.5).suffix(" mm"));
        ui.end_row();
        ui.label(app.tr("ui.cam_param_spindle"));
        ui.add(egui::DragValue::new(&mut app.manufacture_workspace.edit_spindle).speed(100.0).suffix(" rpm"));
        ui.end_row();
        ui.label(app.tr("ui.cam_param_spindle_dir"));
        egui::ComboBox::from_id_salt("cam_spindle_dir")
            .selected_text(app.manufacture_workspace.edit_spindle_dir.clone())
            .show_ui(ui, |ui| {
                for d in ["cw", "ccw"] {
                    if ui.selectable_label(app.manufacture_workspace.edit_spindle_dir == d, d).clicked() {
                        app.manufacture_workspace.edit_spindle_dir = d.into();
                    }
                }
            });
        ui.end_row();
    });
    apply_params_button(app, ui);
}

fn mill_operations_panel(app: &mut SolveApp, ui: &mut egui::Ui) {
    ui.label(app.tr("ui.cam_ribbon_mill_ops_hint"));
    process_picker(app, ui, Some("mill_rough"));
    ops_list_and_params(app, ui, false);
    sync_selected_op_edits(app);
    egui::Grid::new("cam_mill_ops").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
        ui.label(app.tr("ui.cam_param_mill_strategy"));
        egui::ComboBox::from_id_salt("cam_mill_strategy")
            .selected_text(app.manufacture_workspace.edit_mill_strategy.clone())
            .show_ui(ui, |ui| {
                for s in [
                    "pocket",
                    "profile",
                    "face",
                    "rest",
                    "drilling",
                    "helix",
                    "adaptive",
                    "engrave",
                    "pocket_3d",
                    "surface_3d",
                ] {
                    if ui.selectable_label(app.manufacture_workspace.edit_mill_strategy == s, s).clicked() {
                        app.manufacture_workspace.edit_mill_strategy = s.into();
                    }
                }
            });
        ui.end_row();
        ui.label(app.tr("ui.cam_param_stepover"));
        ui.add(egui::DragValue::new(&mut app.manufacture_workspace.edit_stepover).speed(0.01).range(0.05..=1.0));
        ui.end_row();
        ui.label(app.tr("ui.cam_param_finishing_passes"));
        ui.add(egui::DragValue::new(&mut app.manufacture_workspace.edit_finishing_passes).range(0..=20));
        ui.end_row();
        ui.label(app.tr("ui.cam_param_peck_depth"));
        ui.add(egui::DragValue::new(&mut app.manufacture_workspace.edit_peck_depth).speed(0.1).suffix(" mm"));
        ui.end_row();
        ui.label(app.tr("ui.cam_param_helix_angle"));
        ui.add(egui::DragValue::new(&mut app.manufacture_workspace.edit_helix_angle).speed(0.5).range(0.0..=90.0).suffix(" °"));
        ui.end_row();
    });
    {
        let label = app.tr("ui.cam_param_climb_mill").to_string();
        ui.checkbox(&mut app.manufacture_workspace.edit_climb_mill, label);
    }
    {
        let label = app.tr("ui.cam_param_stock_mode").to_string();
        ui.checkbox(&mut app.manufacture_workspace.edit_stock_mode, label);
    }
    apply_params_button(app, ui);
}

fn mill_heights_panel(app: &mut SolveApp, ui: &mut egui::Ui) {
    ui.label(app.tr("ui.cam_ribbon_mill_heights_hint"));
    sync_selected_op_edits(app);
    egui::Grid::new("cam_mill_heights").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
        ui.label(app.tr("ui.cam_param_clear_z"));
        ui.add(egui::DragValue::new(&mut app.manufacture_workspace.edit_clear_z).speed(0.5).suffix(" mm"));
        ui.end_row();
        ui.label(app.tr("ui.cam_param_safe_z"));
        ui.add(egui::DragValue::new(&mut app.manufacture_workspace.edit_safe_z).speed(0.5).suffix(" mm"));
        ui.end_row();
        ui.label(app.tr("ui.cam_param_stepdown"));
        ui.add(egui::DragValue::new(&mut app.manufacture_workspace.edit_stepdown).speed(0.1).suffix(" mm"));
        ui.end_row();
        ui.label(app.tr("ui.cam_param_allowance"));
        ui.add(egui::DragValue::new(&mut app.manufacture_workspace.edit_allowance).speed(0.05).suffix(" mm"));
        ui.end_row();
        ui.label(app.tr("ui.cam_param_z_hop"));
        ui.add(egui::DragValue::new(&mut app.manufacture_workspace.edit_z_hop).speed(0.1).suffix(" mm"));
        ui.end_row();
    });
    apply_params_button(app, ui);
}

fn mill_feeds_panel(app: &mut SolveApp, ui: &mut egui::Ui) {
    ui.label(app.tr("ui.cam_ribbon_mill_feeds_hint"));
    sync_selected_op_edits(app);
    egui::Grid::new("cam_mill_feeds").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
        ui.label(app.tr("ui.cam_param_feed"));
        ui.add(egui::DragValue::new(&mut app.manufacture_workspace.edit_feed).speed(10.0).suffix(" mm/min"));
        ui.end_row();
        ui.label(app.tr("ui.cam_param_plunge_feed"));
        ui.add(egui::DragValue::new(&mut app.manufacture_workspace.edit_plunge_feed).speed(10.0).suffix(" mm/min"));
        ui.end_row();
        ui.label(app.tr("ui.cam_param_travel_feed"));
        ui.add(egui::DragValue::new(&mut app.manufacture_workspace.edit_travel_feed).speed(10.0).suffix(" mm/min"));
        ui.end_row();
        ui.label(app.tr("ui.cam_param_spindle"));
        ui.add(egui::DragValue::new(&mut app.manufacture_workspace.edit_spindle).speed(100.0).suffix(" rpm"));
        ui.end_row();
    });
    apply_params_button(app, ui);
}

fn mill_dressup_panel(app: &mut SolveApp, ui: &mut egui::Ui) {
    ui.label(app.tr("ui.cam_ribbon_mill_dressup_hint"));
    sync_selected_op_edits(app);
    egui::Grid::new("cam_mill_dressup").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
        ui.label(app.tr("ui.cam_param_lead_in"));
        ui.add(egui::DragValue::new(&mut app.manufacture_workspace.edit_lead_in).speed(0.1).suffix(" mm"));
        ui.end_row();
        ui.label(app.tr("ui.cam_param_lead_out"));
        ui.add(egui::DragValue::new(&mut app.manufacture_workspace.edit_lead_out).speed(0.1).suffix(" mm"));
        ui.end_row();
        ui.label(app.tr("ui.cam_param_ramp_angle"));
        ui.add(egui::DragValue::new(&mut app.manufacture_workspace.edit_ramp_angle).speed(0.5).range(0.0..=90.0).suffix(" °"));
        ui.end_row();
        ui.label(app.tr("ui.cam_param_tag_height"));
        ui.add(egui::DragValue::new(&mut app.manufacture_workspace.edit_tag_height).speed(0.1).suffix(" mm"));
        ui.end_row();
        ui.label(app.tr("ui.cam_param_tag_width"));
        ui.add(egui::DragValue::new(&mut app.manufacture_workspace.edit_tag_width).speed(0.1).suffix(" mm"));
        ui.end_row();
    });
    {
        let label = app.tr("ui.cam_param_holding_tags").to_string();
        ui.checkbox(&mut app.manufacture_workspace.edit_holding_tags, label);
    }
    {
        let label = app.tr("ui.cam_param_dogbone").to_string();
        ui.checkbox(&mut app.manufacture_workspace.edit_dogbone, label);
    }
    apply_params_button(app, ui);
}

fn mill_coolant_panel(app: &mut SolveApp, ui: &mut egui::Ui) {
    ui.label(app.tr("ui.cam_ribbon_mill_coolant_hint"));
    sync_selected_op_edits(app);
    {
        let label = app.tr("ui.cam_param_coolant_enable").to_string();
        ui.checkbox(&mut app.manufacture_workspace.edit_coolant_enable, label);
    }
    egui::Grid::new("cam_mill_coolant").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
        ui.label(app.tr("ui.cam_param_coolant_mode"));
        egui::ComboBox::from_id_salt("cam_coolant_mode")
            .selected_text(app.manufacture_workspace.edit_coolant_mode.clone())
            .show_ui(ui, |ui| {
                for m in ["none", "mist", "flood", "air", "through"] {
                    if ui.selectable_label(app.manufacture_workspace.edit_coolant_mode == m, m).clicked() {
                        app.manufacture_workspace.edit_coolant_mode = m.into();
                    }
                }
            });
        ui.end_row();
    });
    apply_params_button(app, ui);
}

fn mill_3d_panel(app: &mut SolveApp, ui: &mut egui::Ui) {
    ui.label(app.tr("ui.cam_ribbon_mill_3d_hint"));
    sync_selected_op_edits(app);
    egui::Grid::new("cam_mill_3d").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
        ui.label(app.tr("ui.cam_param_mill_strategy"));
        egui::ComboBox::from_id_salt("cam_mill_3d_strategy")
            .selected_text(app.manufacture_workspace.edit_mill_strategy.clone())
            .show_ui(ui, |ui| {
                for s in ["pocket_3d", "surface_3d", "adaptive", "pocket"] {
                    if ui.selectable_label(app.manufacture_workspace.edit_mill_strategy == s, s).clicked() {
                        app.manufacture_workspace.edit_mill_strategy = s.into();
                    }
                }
            });
        ui.end_row();
        ui.label(app.tr("ui.cam_param_stepover"));
        ui.add(egui::DragValue::new(&mut app.manufacture_workspace.edit_stepover).speed(0.01).range(0.05..=1.0));
        ui.end_row();
        ui.label(app.tr("ui.cam_param_stepdown"));
        ui.add(egui::DragValue::new(&mut app.manufacture_workspace.edit_stepdown).speed(0.1).suffix(" mm"));
        ui.end_row();
        ui.label(app.tr("ui.cam_param_max_resolution"));
        ui.add(egui::DragValue::new(&mut app.manufacture_workspace.edit_max_resolution).speed(0.05).suffix(" mm"));
        ui.end_row();
    });
    apply_params_button(app, ui);
}

fn mill_post_panel(app: &mut SolveApp, ui: &mut egui::Ui) {
    ui.label(app.tr("ui.cam_ribbon_mill_post_hint"));
    sync_selected_op_edits(app);
    egui::Grid::new("cam_mill_post").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
        ui.label(app.tr("ui.cam_param_post_processor"));
        egui::ComboBox::from_id_salt("cam_post_processor")
            .selected_text(app.manufacture_workspace.edit_post_processor.clone())
            .show_ui(ui, |ui| {
                for p in ["linuxcnc", "grbl", "mach3", "fanuc", "haas"] {
                    if ui.selectable_label(app.manufacture_workspace.edit_post_processor == p, p).clicked() {
                        app.manufacture_workspace.edit_post_processor = p.into();
                    }
                }
            });
        ui.end_row();
    });
    ui.add_space(6.0);
    output_actions(app, ui);
    apply_params_button(app, ui);
}

fn mill_other_panel(app: &mut SolveApp, ui: &mut egui::Ui) {
    ui.label(app.tr("ui.cam_ribbon_mill_special_hint"));
    pipeline_strip(app, ui);
    ui.label(egui::RichText::new(app.tr("ui.cam_ops_mill")).strong());
    let gen_sel = app.tr("ui.cam_gen_selected").to_string();
    ui.checkbox(&mut app.manufacture_workspace.generate_selected_only, gen_sel);
    ops_list_and_params(app, ui, false);
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        if ui.button(app.tr_label("Add Rough")).clicked() {
            let _ = app.run("cam.op.add", json!({"kind": "mill_rough", "process": "endmill-6-rough"}));
        }
        if ui.button(app.tr_label("Add Finish")).clicked() {
            let _ = app.run("cam.op.add", json!({"kind": "mill_finish", "process": "endmill-6-finish"}));
        }
        if ui.button(app.tr_label("Generate Stage")).clicked() {
            app.manufacture_workspace.generate_selected_only = false;
            generate_for_stage(app);
        }
        if ui.button(app.tr_label("Generate All")).clicked() {
            match app.run("cam.op.generate", json!({})) {
                Ok(_) => app.set_status(app.tr("ui.cam_generated"), false),
                Err(e) => app.set_status(e, true),
            }
        }
    });
    ui.add_space(8.0);
    output_actions(app, ui);
}

fn setup_quick_actions(app: &mut SolveApp, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        if ui.button(app.tr_label("Create Setup")).clicked() {
            let _ = app.run("cam.setup.create", json!({"template": false, "from_mesh": true}));
            sync_prepare_from_setup(app);
        }
        if ui.button(app.tr_label("Hybrid Template")).clicked() {
            if app.session.cam.setup.is_none() {
                let _ = app.run("cam.setup.create", json!({"template": false, "from_mesh": true}));
            }
            // Fill each WAAM band to stock height (no tiny process max_layers=5).
            let _ = app.run("cam.template.hybrid", json!({}));
            sync_prepare_from_setup(app);
            select_first_op_for_stage(app);
            // Immediately generate the full alternating toolpath set.
            generate_for_stage(app);
            app.set_status(app.tr("ui.cam_hybrid_ready"), false);
        }
    });
    ui.horizontal(|ui| {
        if ui.button(app.tr("ui.cam_auto_orient")).clicked() {
            auto_orient_on_plate(app);
        }
        if ui.button(app.tr("ui.cam_frame_plate")).clicked() {
            crate::cam_workspace::frame_plate(app);
        }
    });
    ui.horizontal(|ui| {
        if ui.button(app.tr_label("Save CAM")).clicked() {
            match app.run("cam.session.save", json!({})) {
                Ok(v) => app.set_status(format!("CAM → {}", v.get("path").and_then(Value::as_str).unwrap_or("?")), false),
                Err(e) => app.set_status(e, true),
            }
        }
        if ui.button(app.tr_label("Load CAM")).clicked() {
            match app.run("cam.session.load", json!({})) {
                Ok(_) => {
                    sync_prepare_from_setup(app);
                    sync_machine_from_session(app);
                    app.set_status(app.tr("ui.cam_loaded"), false);
                }
                Err(e) => app.set_status(e, true),
            }
        }
    });
}

fn apply_setup(app: &mut SolveApp, with_stock: bool) {
    if app.session.cam.setup.is_none() {
        let _ = app.run("cam.setup.create", json!({"template": false}));
    }
    let st = &app.manufacture_workspace;
    let mut body = json!({
        "axes": st.axes_choice.to_string(),
        "tool_axis": st.tool_axis,
    });
    if with_stock {
        body["stock"] = json!({"min": st.stock_min, "max": st.stock_max});
    }
    match app.run("cam.setup.update", body) {
        Ok(_) => app.set_status(app.tr("ui.cam_setup_applied"), false),
        Err(e) => app.set_status(e, true),
    }
}

fn sync_selected_op_edits(app: &mut SolveApp) {
    let Some(sel) = app.session.cam.selected_op else { return };
    if app.manufacture_workspace.synced_op == Some(sel) {
        return;
    }
    if let Some(op) = app.session.cam.ops.iter().find(|o| o.id == sel) {
        let p = &op.params;
        let st = &mut app.manufacture_workspace;
        st.edit_feed = p.feed;
        st.edit_layer_height = p.layer_height;
        st.edit_max_layers = p.max_layers.unwrap_or(5);
        st.edit_bead_width = if p.bead_width > 0.0 { p.bead_width } else { p.tool_diameter };
        st.edit_tool_diameter = p.tool_diameter;
        st.edit_stepover = p.stepover;
        st.edit_stepdown = p.stepdown;
        st.edit_allowance = p.allowance;
        st.edit_spindle = p.spindle;
        st.edit_clear_z = p.clear_z;
        st.edit_pattern = p.pattern.as_str().into();
        st.edit_mill_strategy = p.mill_strategy.as_str().into();
        st.edit_wall_line_count = p.wall_line_count;
        st.edit_wall_thickness = p.wall_thickness;
        st.edit_z_seam = if p.z_seam.is_empty() { "shortest".into() } else { p.z_seam.clone() };
        st.edit_outer_before_inner = p.outer_before_inner;
        st.edit_horizontal_expansion = p.horizontal_expansion;
        st.edit_top_layers = p.top_layers;
        st.edit_bottom_layers = p.bottom_layers;
        st.edit_ironing = p.ironing;
        st.edit_infill_density = p.infill_density;
        st.edit_infill_overlap = p.infill_overlap;
        st.edit_infill_before_walls = p.infill_before_walls;
        st.edit_wfs = p.wfs;
        st.edit_voltage = p.voltage;
        st.edit_print_temperature = p.print_temperature;
        st.edit_bed_temperature = p.bed_temperature;
        st.edit_retraction_enable = p.retraction_enable;
        st.edit_retraction_distance = p.retraction_distance;
        st.edit_retraction_speed = p.retraction_speed;
        st.edit_wall_feed = p.wall_feed;
        st.edit_infill_feed = p.infill_feed;
        st.edit_travel_feed = p.travel_feed;
        st.edit_initial_layer_feed = p.initial_layer_feed;
        st.edit_combing = p.combing;
        st.edit_z_hop = p.z_hop;
        st.edit_avoid_printed = p.avoid_printed;
        st.edit_cooling_enable = p.cooling_enable;
        st.edit_interpass_wait_s = p.interpass_wait_s;
        st.edit_fan_speed = p.fan_speed;
        st.edit_support_enable = p.support_enable;
        st.edit_support_angle = p.support_angle;
        st.edit_support_density = p.support_density;
        st.edit_support_pattern = if p.support_pattern.is_empty() { "lines".into() } else { p.support_pattern.clone() };
        st.edit_adhesion_type = if p.adhesion_type.is_empty() { "none".into() } else { p.adhesion_type.clone() };
        st.edit_brim_width = p.brim_width;
        st.edit_skirt_distance = p.skirt_distance;
        st.edit_dual_extrusion = p.dual_extrusion;
        st.edit_extruder_count = p.extruder_count.max(1);
        st.edit_remove_all_holes = p.remove_all_holes;
        st.edit_union_overlapping = p.union_overlapping;
        st.edit_max_resolution = p.max_resolution;
        st.edit_spiralize = p.spiralize;
        st.edit_fuzzy_skin = p.fuzzy_skin;
        st.edit_draft_shield = p.draft_shield;
        st.edit_plunge_feed = p.plunge_feed;
        st.edit_safe_z = p.safe_z;
        st.edit_climb_mill = p.climb_mill;
        st.edit_coolant_enable = p.coolant_enable;
        st.edit_coolant_mode = if p.coolant_mode.is_empty() { "none".into() } else { p.coolant_mode.clone() };
        st.edit_lead_in = p.lead_in;
        st.edit_lead_out = p.lead_out;
        st.edit_ramp_angle = p.ramp_angle;
        st.edit_holding_tags = p.holding_tags;
        st.edit_tag_height = p.tag_height;
        st.edit_tag_width = p.tag_width;
        st.edit_dogbone = p.dogbone;
        st.edit_finishing_passes = p.finishing_passes;
        st.edit_peck_depth = p.peck_depth;
        st.edit_helix_angle = p.helix_angle;
        st.edit_post_processor = if p.post_processor.is_empty() { "linuxcnc".into() } else { p.post_processor.clone() };
        st.edit_tool_length = p.tool_length;
        st.edit_tool_flute_length = p.tool_flute_length;
        st.edit_spindle_dir = if p.spindle_dir.is_empty() { "cw".into() } else { p.spindle_dir.clone() };
        st.edit_tool_id = p.tool_id.clone();
        st.edit_tool_number = p.tool_number;
        st.edit_stock_mode = p.stock_mode;
        if !p.process_id.is_empty() {
            st.process_choice = p.process_id.clone();
        }
        st.synced_op = Some(sel);
    }
}

fn apply_params_button(app: &mut SolveApp, ui: &mut egui::Ui) {
    if ui.button(app.tr_label("Apply Params")).clicked() {
        let Some(sel) = app.session.cam.selected_op else {
            app.set_status(app.tr("ui.cam_select_op_first"), true);
            return;
        };
        let params = waam_edit_params_value(&app.manufacture_workspace);
        match app.run("cam.op.params", json!({"id": sel, "params": params})) {
            Ok(_) => {
                app.manufacture_workspace.synced_op = None;
                app.set_status(app.tr("ui.cam_params_applied"), false);
            }
            Err(e) => app.set_status(e, true),
        }
    }
}

fn waam_edit_params_value(st: &State) -> Value {
    let mut m = serde_json::Map::new();
    let mut put = |k: &str, v: Value| {
        m.insert(k.into(), v);
    };
    put("feed", json!(st.edit_feed));
    put("layer_height", json!(st.edit_layer_height));
    put("max_layers", json!(st.edit_max_layers));
    put("bead_width", json!(st.edit_bead_width));
    put("tool_diameter", json!(st.edit_tool_diameter));
    put("stepover", json!(st.edit_stepover));
    put("stepdown", json!(st.edit_stepdown));
    put("allowance", json!(st.edit_allowance));
    put("spindle", json!(st.edit_spindle));
    put("clear_z", json!(st.edit_clear_z));
    put("pattern", json!(st.edit_pattern));
    put("mill_strategy", json!(st.edit_mill_strategy));
    put("process_id", json!(st.process_choice));
    put("wall_line_count", json!(st.edit_wall_line_count));
    put("wall_thickness", json!(st.edit_wall_thickness));
    put("z_seam", json!(st.edit_z_seam));
    put("outer_before_inner", json!(st.edit_outer_before_inner));
    put("horizontal_expansion", json!(st.edit_horizontal_expansion));
    put("top_layers", json!(st.edit_top_layers));
    put("bottom_layers", json!(st.edit_bottom_layers));
    put("ironing", json!(st.edit_ironing));
    put("infill_density", json!(st.edit_infill_density));
    put("infill_overlap", json!(st.edit_infill_overlap));
    put("infill_before_walls", json!(st.edit_infill_before_walls));
    put("wfs", json!(st.edit_wfs));
    put("voltage", json!(st.edit_voltage));
    put("print_temperature", json!(st.edit_print_temperature));
    put("bed_temperature", json!(st.edit_bed_temperature));
    put("retraction_enable", json!(st.edit_retraction_enable));
    put("retraction_distance", json!(st.edit_retraction_distance));
    put("retraction_speed", json!(st.edit_retraction_speed));
    put("wall_feed", json!(st.edit_wall_feed));
    put("infill_feed", json!(st.edit_infill_feed));
    put("travel_feed", json!(st.edit_travel_feed));
    put("initial_layer_feed", json!(st.edit_initial_layer_feed));
    put("combing", json!(st.edit_combing));
    put("z_hop", json!(st.edit_z_hop));
    put("avoid_printed", json!(st.edit_avoid_printed));
    put("cooling_enable", json!(st.edit_cooling_enable));
    put("interpass_wait_s", json!(st.edit_interpass_wait_s));
    put("fan_speed", json!(st.edit_fan_speed));
    put("support_enable", json!(st.edit_support_enable));
    put("support_angle", json!(st.edit_support_angle));
    put("support_density", json!(st.edit_support_density));
    put("support_pattern", json!(st.edit_support_pattern));
    put("adhesion_type", json!(st.edit_adhesion_type));
    put("brim_width", json!(st.edit_brim_width));
    put("skirt_distance", json!(st.edit_skirt_distance));
    put("dual_extrusion", json!(st.edit_dual_extrusion));
    put("extruder_count", json!(st.edit_extruder_count));
    put("remove_all_holes", json!(st.edit_remove_all_holes));
    put("union_overlapping", json!(st.edit_union_overlapping));
    put("max_resolution", json!(st.edit_max_resolution));
    put("spiralize", json!(st.edit_spiralize));
    put("fuzzy_skin", json!(st.edit_fuzzy_skin));
    put("draft_shield", json!(st.edit_draft_shield));
    put("plunge_feed", json!(st.edit_plunge_feed));
    put("safe_z", json!(st.edit_safe_z));
    put("climb_mill", json!(st.edit_climb_mill));
    put("coolant_enable", json!(st.edit_coolant_enable));
    put("coolant_mode", json!(st.edit_coolant_mode));
    put("lead_in", json!(st.edit_lead_in));
    put("lead_out", json!(st.edit_lead_out));
    put("ramp_angle", json!(st.edit_ramp_angle));
    put("holding_tags", json!(st.edit_holding_tags));
    put("tag_height", json!(st.edit_tag_height));
    put("tag_width", json!(st.edit_tag_width));
    put("dogbone", json!(st.edit_dogbone));
    put("finishing_passes", json!(st.edit_finishing_passes));
    put("peck_depth", json!(st.edit_peck_depth));
    put("helix_angle", json!(st.edit_helix_angle));
    put("post_processor", json!(st.edit_post_processor));
    put("tool_length", json!(st.edit_tool_length));
    put("tool_flute_length", json!(st.edit_tool_flute_length));
    put("spindle_dir", json!(st.edit_spindle_dir));
    put("tool_id", json!(st.edit_tool_id));
    put("tool_number", json!(st.edit_tool_number));
    put("stock_mode", json!(st.edit_stock_mode));
    Value::Object(m)
}

fn process_picker(app: &mut SolveApp, ui: &mut egui::Ui, kind_hint: Option<&str>) {
    ui.label(egui::RichText::new(app.tr("ui.cam_process")).strong());
    let Ok(state) = app.run("cam.state", json!({})) else { return };
    let Some(procs) = state.get("processes").and_then(Value::as_array) else { return };
    egui::ComboBox::from_id_salt("cam_process_ribbon")
        .selected_text(app.manufacture_workspace.process_choice.clone())
        .show_ui(ui, |ui| {
            for p in procs {
                let id = p.get("id").and_then(Value::as_str).unwrap_or("");
                let name = p.get("name").and_then(Value::as_str).unwrap_or(id);
                let kind = p.get("kind").and_then(Value::as_str).unwrap_or("");
                if let Some(hint) = kind_hint {
                    let waam = hint.starts_with("waam");
                    let mill = hint.starts_with("mill");
                    if waam && !kind.contains("waam") {
                        continue;
                    }
                    if mill && !kind.contains("mill") {
                        continue;
                    }
                }
                if ui.selectable_label(app.manufacture_workspace.process_choice == id, format!("{name} ({id})")).clicked() {
                    app.manufacture_workspace.process_choice = id.to_string();
                }
            }
        });
    if ui.button(app.tr_label("Apply Process")).clicked() {
        if let Some(sel) = app.session.cam.selected_op {
            let pid = app.manufacture_workspace.process_choice.clone();
            if let Ok(list) = app.run("cam.process.list", json!({}))
                && let Some(entry) = list
                    .get("processes")
                    .and_then(Value::as_array)
                    .and_then(|a| a.iter().find(|e| e.get("id").and_then(Value::as_str) == Some(pid.as_str())))
                && let Some(params) = entry.get("params")
            {
                let _ = app.run("cam.op.params", json!({"id": sel, "params": params}));
                app.manufacture_workspace.synced_op = None;
                app.set_status(app.tr("ui.cam_process_applied"), false);
            }
        } else {
            app.set_status(app.tr("ui.cam_select_op_first"), true);
        }
    }
}

fn output_actions(app: &mut SolveApp, ui: &mut egui::Ui) {
    ui.label(app.tr("ui.cam_output_hint"));
    ui.horizontal(|ui| {
        if ui.button(app.tr_label("Export NGC")).clicked() {
            export_ngc(app);
        }
        if ui.button(app.tr_label("Preflight")).clicked() {
            match app.run("cam.preflight", json!({})) {
                Ok(v) => {
                    let ok = v.pointer("/preflight/ok").and_then(Value::as_bool).unwrap_or(false);
                    app.set_status(if ok { app.tr("ui.cam_preflight_ok").to_string() } else { format!("{v}") }, !ok);
                }
                Err(e) => app.set_status(e, true),
            }
        }
        if ui.button(app.tr_label("Open Simulation")).clicked() {
            if let Err(e) = crate::simulation_workspace::enter(app, true) {
                app.set_status(e, true);
            }
        }
        if ui.button(app.tr_label("Send to CNC")).clicked() {
            send_to_device(app);
        }
    });
}

fn machine_device_block(app: &mut SolveApp, ui: &mut egui::Ui) {
    ui.label(egui::RichText::new(app.tr("ui.cam_machine_envelope")).strong());
    ui.horizontal(|ui| {
        ui.label("min");
        for v in &mut app.manufacture_workspace.machine_min {
            ui.add(egui::DragValue::new(v).speed(1.0));
        }
    });
    ui.horizontal(|ui| {
        ui.label("max");
        for v in &mut app.manufacture_workspace.machine_max {
            ui.add(egui::DragValue::new(v).speed(1.0));
        }
    });
    if ui.button(app.tr_label("Apply Machine")).clicked() {
        let st = &app.manufacture_workspace;
        match app.run("cam.machine.set", json!({"min": st.machine_min, "max": st.machine_max})) {
            Ok(_) => app.set_status(app.tr("ui.cam_machine_applied"), false),
            Err(e) => app.set_status(e, true),
        }
    }
    ui.add_space(8.0);
    ui.label(egui::RichText::new(app.tr("ui.cam_device_prefs")).strong());
    ui.horizontal(|ui| {
        ui.label("id");
        ui.text_edit_singleline(&mut app.preferences.cam_device_id);
    });
    ui.horizontal(|ui| {
        ui.label("name");
        ui.text_edit_singleline(&mut app.preferences.cam_device_name);
    });
    ui.horizontal(|ui| {
        ui.label("drop_dir");
        ui.text_edit_singleline(&mut app.preferences.cam_device_drop);
    });
    ui.horizontal(|ui| {
        ui.label("axes");
        ui.add(egui::DragValue::new(&mut app.preferences.cam_device_axes).range(3..=5));
        if ui.button(app.tr_label("Apply Device")).clicked() {
            sync_devices_from_prefs(app);
            app.set_status(app.tr("ui.cam_device_saved"), false);
        }
    });
}

fn ops_list_and_params(app: &mut SolveApp, ui: &mut egui::Ui, _prepare_only: bool) {
    let Ok(state) = app.run("cam.state", json!({})) else {
        return;
    };
    let Some(ops) = state.get("ops").and_then(Value::as_array) else {
        return;
    };
    let stage = app.manufacture_workspace.stage;
    let mut select = None;
    let mut remove = None;
    let mut move_up = None;
    let mut move_down = None;
    let filtered: Vec<(usize, &Value)> = ops
        .iter()
        .enumerate()
        .filter(|(_, op)| {
            let kind = op.get("kind").and_then(Value::as_str).unwrap_or("");
            stage.matches_kind(kind)
        })
        .collect();
    let order_all: Vec<u64> = ops.iter().filter_map(|o| o.get("id").and_then(Value::as_u64)).collect();
    if filtered.is_empty() {
        ui.label(app.tr("ui.cam_no_ops_in_stage"));
    }
    for (fi, (global_i, op)) in filtered.iter().enumerate() {
        let id = op.get("id").and_then(Value::as_u64).unwrap_or(0);
        let name = op.get("name").and_then(Value::as_str).unwrap_or("?");
        let kind = op.get("kind").and_then(Value::as_str).unwrap_or("?");
        let points = op.get("points").and_then(Value::as_u64).unwrap_or(0);
        let selected = op.get("selected").and_then(Value::as_bool).unwrap_or(false);
        ui.horizontal(|ui| {
            let label = format!("{name} [{kind}] — {points} pts");
            if ui.selectable_label(selected, label).clicked() {
                select = Some(id);
            }
            if ui.small_button("↑").clicked() {
                move_up = Some(*global_i);
            }
            if ui.small_button("↓").clicked() {
                move_down = Some(*global_i);
            }
            if ui.small_button("×").clicked() {
                remove = Some(id);
            }
            let _ = fi;
        });
    }
    if let Some(id) = select {
        let _ = app.run("cam.op.select", json!({"id": id}));
        app.manufacture_workspace.synced_op = None;
    }
    if let Some(id) = remove {
        let _ = app.run("cam.op.remove", json!({"id": id}));
    }
    if let Some(i) = move_up
        && i > 0
    {
        let mut next = order_all.clone();
        next.swap(i - 1, i);
        let _ = app.run("cam.op.reorder", json!({"order": next}));
    }
    if let Some(i) = move_down
        && i + 1 < order_all.len()
    {
        let mut next = order_all.clone();
        next.swap(i, i + 1);
        let _ = app.run("cam.op.reorder", json!({"order": next}));
    }
}
