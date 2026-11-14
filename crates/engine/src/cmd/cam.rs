//! Hybrid additive/subtractive CAM commands (`cam.*`). Feature `hybrid-cam`.

use serde_json::{Value, json};
use solidcraft_cam::{
    DeviceKind, DeviceTarget, GenerateParams, HybridSchedule, MachineAxes, MillStrategy, OpKind, OpParams, PathPattern, SchedulePhase, Setup,
    SimStatus, append_machine_travel_hits, builtin_library, builtin_tools, check_toolpath_cylinder, check_toolpath_sampled, compute_results,
    deposit_envelope, export_ngc_post, find_process, find_tool, generate_op, load_sidecar, merge_meshes, preflight_ex, save_sidecar, send_gcode,
    validate_params,
};
use solidcore_record::Vec3;
use solidcraft_geom::{Aabb3, Mesh, Vec3Geom};

use super::CommandSpec;
use crate::params::{bad, bool_, num, str_};
use crate::view;
use crate::{EngineError, Result, Session};

pub static COMMANDS: &[CommandSpec] = &[
    CommandSpec::new("cam.setup.create", "CAM Setup", setup_create)
        .icon("box")
        .noundo()
        .params("name?: string; axes?: \"3\"|\"4\"|\"5\"; stock?: {min,max}; tool_axis?: [x,y,z]; post?: string; template?: bool; from_mesh?: bool"),
    CommandSpec::new("cam.setup.update", "Update CAM Setup", setup_update)
        .icon("edit")
        .noundo()
        .params("name?: string; axes?: \"3\"|\"4\"|\"5\"; stock?: {min,max}; tool_axis?: [x,y,z]; post?: string; from_mesh?: bool; add_fixture?: bool"),
    CommandSpec::new("cam.op.add", "Add CAM Operation", op_add)
        .icon("plus")
        .noundo()
        .params("kind: prepare|waam_deposit|mill_rough|mill_finish|inspect; name?: string; params?: object; process?: library id"),
    CommandSpec::new("cam.op.remove", "Remove CAM Operation", op_remove).icon("delete").noundo().params("id: number"),
    CommandSpec::new("cam.op.select", "Select CAM Operation", op_select).icon("list").noundo().params("id: number"),
    CommandSpec::new("cam.op.reorder", "Reorder CAM Operations", op_reorder).icon("list").noundo().params("order: [op id, ...]"),
    CommandSpec::new("cam.op.params", "Set CAM Operation Params", op_params_set).icon("edit").noundo().params("id: number; params: object"),
    CommandSpec::new("cam.op.generate", "Generate Toolpath", op_generate)
        .icon("play")
        .noundo()
        .params("id?: number; ids?: [op id,...]; use_mesh?: bool; use_prior_deposit?: bool"),
    CommandSpec::new("cam.template.hybrid", "Hybrid CAM Template", template_hybrid)
        .icon("list")
        .noundo()
        .params("deposit_process?: id; rough_process?: id; finish_process?: id; layers?: number"),
    CommandSpec::new("cam.schedule.set", "Set Hybrid Schedule", schedule_set)
        .icon("list")
        .noundo()
        .params("layers?: number; phases?: [{kind,name,layers|finish,...}]"),
    CommandSpec::new("cam.schedule.get", "Get Hybrid Schedule", schedule_get).icon("list").noundo().params(""),
    CommandSpec::new("cam.process.list", "List Process Library", process_list).icon("list").noundo().params(""),
    CommandSpec::new("cam.tool.list", "List Tool Library", tool_list).icon("list").noundo().params(""),
    CommandSpec::new("cam.tool.apply", "Apply Tool to Operation", tool_apply)
        .icon("edit")
        .noundo()
        .params("id: number; tool: tool id"),
    CommandSpec::new("cam.stock.rebuild", "Rebuild As-Built Stock", stock_rebuild).icon("box").noundo().params(""),
    CommandSpec::new("cam.sim.results", "Simulation Results", sim_results).icon("list").noundo().params(""),
    CommandSpec::new("cam.toolpath.export_gcode", "Export G-code", export_gcode)
        .icon("export")
        .noundo()
        .params("path: string; id?: number; name?: string; post?: string; emit_rotary?: bool"),
    CommandSpec::new("cam.sim.play", "Simulate Play", sim_play).icon("play").noundo().params(""),
    CommandSpec::new("cam.sim.pause", "Simulate Pause", sim_pause).icon("pause").noundo().params(""),
    CommandSpec::new("cam.sim.seek", "Simulate Seek", sim_seek).icon("seek").noundo().params("s: number"),
    CommandSpec::new("cam.sim.collision_check", "CAM Collision Check", sim_collision)
        .icon("inspect")
        .noundo()
        .params("radius?: number; include_machine?: bool"),
    CommandSpec::new("cam.obstacle.add", "Add CAM Obstacle", obstacle_add).icon("box").noundo().params("min:[x,y,z]; max:[x,y,z]"),
    CommandSpec::new("cam.obstacle.clear", "Clear CAM Obstacles", obstacle_clear).icon("delete").noundo().params(""),
    CommandSpec::new("cam.machine.set", "Set Machine Envelope", machine_set)
        .icon("box")
        .noundo()
        .params("name?: string; min:[x,y,z]; max:[x,y,z]; a_min?:n; a_max?:n; c_min?:n; c_max?:n"),
    CommandSpec::new("cam.preflight", "CAM Preflight", cam_preflight)
        .icon("inspect")
        .noundo()
        .params("id?: number; rotary?: bool"),
    CommandSpec::new("cam.device.list", "List CAM Devices", device_list).icon("list").noundo().params(""),
    CommandSpec::new("cam.device.send", "Send G-code to Device", device_send)
        .icon("export")
        .noundo()
        .params("device: id; path?: string; gcode?: string; file_name?: string; id?: number; skip_preflight?: bool"),
    CommandSpec::new("cam.device.upsert", "Add or Update CAM Device", device_upsert)
        .icon("plus")
        .noundo()
        .params("id: string; name?: string; drop_dir: string; axes?: 3|4|5; kind?: \"linux_cnc\""),
    CommandSpec::new("cam.session.save", "Save CAM Sidecar", session_save).icon("export").noundo().params("path?: design path"),
    CommandSpec::new("cam.session.load", "Load CAM Sidecar", session_load).icon("import").noundo().params("path?: design path"),
    CommandSpec::new("cam.state", "CAM Session State", cam_state).icon("list").noundo().params(""),
];

fn setup_create(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "cam.setup.create";
    let from_mesh = bool_(p, "from_mesh").unwrap_or(true);
    let stock = if let Some(st) = p.get("stock") {
        parse_aabb(st).map_err(|e| bad(cmd, e))?
    } else if from_mesh {
        stock_from_session(s)?
    } else {
        let b = view::bounds(s)?;
        if b.is_empty() {
            Aabb3 { min: Vec3::new(0.0, 0.0, 0.0), max: Vec3::new(40.0, 30.0, 10.0) }
        } else {
            b
        }
    };
    let name = str_(p, "name").unwrap_or("Setup 1").to_string();
    let mut setup = Setup::from_stock(name, stock);
    if let Some(a) = str_(p, "axes") {
        setup.axes = MachineAxes::parse(a).ok_or_else(|| bad(cmd, "axes must be 3, 4 or 5"))?;
    }
    if let Some(axis) = p.get("tool_axis").and_then(as_vec3) {
        setup.tool_axis = axis.normalized().unwrap_or(Vec3::new(0.0, 0.0, 1.0));
    }
    if let Some(post) = str_(p, "post") {
        setup.post = post.to_string();
    }
    let use_template = bool_(p, "template").unwrap_or(true);
    s.cam.clear_setup();
    s.cam.setup = Some(setup.clone());
    if use_template {
        let mut deposit = find_process("steel-waam-2mm").map(|e| e.params).unwrap_or_default();
        // Process library caps at 5 layers — clear so template fills stock height.
        deposit.max_layers = None;
        let rough = find_process("endmill-6-rough").map(|e| e.params).unwrap_or_default();
        let finish = find_process("endmill-6-finish").map(|e| e.params).unwrap_or_default();
        s.cam.apply_hybrid_template(deposit, rough, finish);
    }
    s.revision += 1;
    Ok(json!({"setup": setup, "ops": s.cam.ops, "emit_rotary": setup.axes.emit_rotary_default()}))
}

fn setup_update(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "cam.setup.update";
    if s.cam.setup.is_none() {
        return Err(bad(cmd, "create a setup with cam.setup.create first"));
    }
    let new_stock = if bool_(p, "from_mesh").unwrap_or(false) {
        Some(stock_from_session(s)?)
    } else if let Some(st) = p.get("stock") {
        Some(parse_aabb(st).map_err(|e| bad(cmd, e))?)
    } else {
        None
    };
    let setup = s.cam.setup.as_mut().ok_or_else(|| bad(cmd, "create a setup with cam.setup.create first"))?;
    if let Some(name) = str_(p, "name") {
        setup.name = name.to_string();
    }
    if let Some(a) = str_(p, "axes") {
        setup.axes = MachineAxes::parse(a).ok_or_else(|| bad(cmd, "axes must be 3, 4 or 5"))?;
    }
    if let Some(axis) = p.get("tool_axis").and_then(as_vec3) {
        setup.tool_axis = axis.normalized().unwrap_or(Vec3::new(0.0, 0.0, 1.0));
    }
    if let Some(post) = str_(p, "post") {
        setup.post = post.to_string();
    }
    if let Some(stock) = new_stock {
        setup.stock = stock;
        setup.origin = setup.stock.min;
    }
    let add_fixture = bool_(p, "add_fixture").unwrap_or(false);
    let setup_clone = setup.clone();
    if add_fixture {
        if let Some(fix) = s.cam.stock_fixture_obstacle() {
            s.cam.obstacles.push(fix);
        }
    }
    s.revision += 1;
    Ok(json!({
        "setup": setup_clone,
        "obstacles": s.cam.obstacles.len(),
        "emit_rotary": setup_clone.axes.emit_rotary_default()
    }))
}

fn stock_from_session(s: &Session) -> Result<Aabb3> {
    let mesh = session_meshes(s)?;
    let b = mesh.bounds();
    if b.is_empty() {
        let vb = view::bounds(s)?;
        if vb.is_empty() {
            Ok(Aabb3 { min: Vec3::new(0.0, 0.0, 0.0), max: Vec3::new(40.0, 30.0, 10.0) })
        } else {
            Ok(vb.inflated(1.0))
        }
    } else {
        Ok(b.inflated(1.0))
    }
}

fn parse_aabb(v: &Value) -> std::result::Result<Aabb3, String> {
    let min = v.get("min").and_then(as_vec3).ok_or_else(|| "`min` must be [x,y,z]".to_string())?;
    let max = v.get("max").and_then(as_vec3).ok_or_else(|| "`max` must be [x,y,z]".to_string())?;
    let box_ = Aabb3 { min, max };
    if box_.is_empty() {
        return Err("AABB is empty".into());
    }
    Ok(box_)
}

fn as_vec3(v: &Value) -> Option<Vec3> {
    match v {
        Value::Array(a) if a.len() == 3 => Some(Vec3::new(a[0].as_f64()?, a[1].as_f64()?, a[2].as_f64()?)),
        Value::Object(o) => Some(Vec3::new(o.get("x")?.as_f64()?, o.get("y")?.as_f64()?, o.get("z")?.as_f64()?)),
        _ => None,
    }
}

fn op_params_from(p: &Value) -> OpParams {
    op_params_patch(&OpParams::default(), p)
}

/// Patch only keys present in `p` onto `base` (Cura-style partial apply).
fn op_params_patch(base: &OpParams, p: &Value) -> OpParams {
    let mut o = base.clone();
    if let Some(v) = num(p, "layer_height") {
        o.layer_height = v;
    }
    if let Some(v) = num(p, "tool_diameter") {
        o.tool_diameter = v;
    }
    if let Some(v) = num(p, "stepover") {
        o.stepover = v;
    }
    if let Some(v) = num(p, "stepdown") {
        o.stepdown = v;
    }
    if let Some(v) = num(p, "allowance") {
        o.allowance = v;
    }
    if let Some(v) = num(p, "feed") {
        o.feed = v;
    }
    if let Some(v) = num(p, "clear_z") {
        o.clear_z = v;
    }
    if let Some(v) = num(p, "spindle") {
        o.spindle = v;
    }
    if let Some(id) = str_(p, "process_id") {
        o.process_id = id.to_string();
    }
    if let Some(v) = num(p, "region_z_min") {
        o.region_z_min = Some(v);
    }
    if let Some(v) = num(p, "region_z_max") {
        o.region_z_max = Some(v);
    }
    if let Some(v) = p.get("max_layers").and_then(Value::as_u64) {
        o.max_layers = Some(v as u32);
    }
    if let Some(v) = num(p, "bead_width") {
        o.bead_width = v;
    }
    if let Some(pat) = str_(p, "pattern").and_then(PathPattern::parse) {
        o.pattern = pat;
    }
    if let Some(v) = num(p, "wfs") {
        o.wfs = v;
    }
    if let Some(v) = num(p, "voltage") {
        o.voltage = v;
    }
    if let Some(axis) = p.get("workplane").and_then(as_vec3) {
        o.workplane = Some(axis.normalized().unwrap_or(Vec3::new(0.0, 0.0, 1.0)));
    }
    if let Some(id) = str_(p, "tool_id") {
        o.tool_id = id.to_string();
    }
    if let Some(v) = p.get("tool_number").and_then(Value::as_u64) {
        o.tool_number = v as u32;
    }
    if let Some(s) = str_(p, "mill_strategy").and_then(MillStrategy::parse) {
        o.mill_strategy = s;
    }
    if let Some(v) = bool_(p, "stock_mode") {
        o.stock_mode = v;
    }
    if let Some(v) = p.get("wall_line_count").and_then(Value::as_u64) {
        o.wall_line_count = v as u32;
    }
    if let Some(v) = num(p, "wall_thickness") {
        o.wall_thickness = v;
    }
    if let Some(s) = str_(p, "z_seam") {
        o.z_seam = s.to_string();
    }
    if let Some(v) = bool_(p, "outer_before_inner") {
        o.outer_before_inner = v;
    }
    if let Some(v) = num(p, "horizontal_expansion") {
        o.horizontal_expansion = v;
    }
    if let Some(v) = p.get("top_layers").and_then(Value::as_u64) {
        o.top_layers = v as u32;
    }
    if let Some(v) = p.get("bottom_layers").and_then(Value::as_u64) {
        o.bottom_layers = v as u32;
    }
    if let Some(v) = bool_(p, "ironing") {
        o.ironing = v;
    }
    if let Some(v) = num(p, "infill_density") {
        o.infill_density = v.clamp(0.0, 1.0);
    }
    if let Some(v) = num(p, "infill_overlap") {
        o.infill_overlap = v;
    }
    if let Some(v) = bool_(p, "infill_before_walls") {
        o.infill_before_walls = v;
    }
    if let Some(v) = num(p, "print_temperature") {
        o.print_temperature = v;
    }
    if let Some(v) = num(p, "bed_temperature") {
        o.bed_temperature = v;
    }
    if let Some(v) = bool_(p, "retraction_enable") {
        o.retraction_enable = v;
    }
    if let Some(v) = num(p, "retraction_distance") {
        o.retraction_distance = v;
    }
    if let Some(v) = num(p, "retraction_speed") {
        o.retraction_speed = v;
    }
    if let Some(v) = num(p, "wall_feed") {
        o.wall_feed = v;
    }
    if let Some(v) = num(p, "infill_feed") {
        o.infill_feed = v;
    }
    if let Some(v) = num(p, "travel_feed") {
        o.travel_feed = v;
    }
    if let Some(v) = num(p, "initial_layer_feed") {
        o.initial_layer_feed = v;
    }
    if let Some(v) = bool_(p, "combing") {
        o.combing = v;
    }
    if let Some(v) = num(p, "z_hop") {
        o.z_hop = v;
    }
    if let Some(v) = bool_(p, "avoid_printed") {
        o.avoid_printed = v;
    }
    if let Some(v) = bool_(p, "cooling_enable") {
        o.cooling_enable = v;
    }
    if let Some(v) = num(p, "interpass_wait_s") {
        o.interpass_wait_s = v;
    }
    if let Some(v) = num(p, "fan_speed") {
        o.fan_speed = v;
    }
    if let Some(v) = bool_(p, "support_enable") {
        o.support_enable = v;
    }
    if let Some(v) = num(p, "support_angle") {
        o.support_angle = v;
    }
    if let Some(v) = num(p, "support_density") {
        o.support_density = v;
    }
    if let Some(s) = str_(p, "support_pattern") {
        o.support_pattern = s.to_string();
    }
    if let Some(s) = str_(p, "adhesion_type") {
        o.adhesion_type = s.to_string();
    }
    if let Some(v) = num(p, "brim_width") {
        o.brim_width = v;
    }
    if let Some(v) = num(p, "skirt_distance") {
        o.skirt_distance = v;
    }
    if let Some(v) = bool_(p, "dual_extrusion") {
        o.dual_extrusion = v;
    }
    if let Some(v) = p.get("extruder_count").and_then(Value::as_u64) {
        o.extruder_count = v.max(1) as u32;
    }
    if let Some(v) = bool_(p, "remove_all_holes") {
        o.remove_all_holes = v;
    }
    if let Some(v) = bool_(p, "union_overlapping") {
        o.union_overlapping = v;
    }
    if let Some(v) = num(p, "max_resolution") {
        o.max_resolution = v;
    }
    if let Some(v) = bool_(p, "spiralize") {
        o.spiralize = v;
    }
    if let Some(v) = bool_(p, "fuzzy_skin") {
        o.fuzzy_skin = v;
    }
    if let Some(v) = bool_(p, "draft_shield") {
        o.draft_shield = v;
    }
    if let Some(v) = num(p, "plunge_feed") {
        o.plunge_feed = v;
    }
    if let Some(v) = num(p, "safe_z") {
        o.safe_z = v;
    }
    if let Some(v) = bool_(p, "climb_mill") {
        o.climb_mill = v;
    }
    if let Some(v) = bool_(p, "coolant_enable") {
        o.coolant_enable = v;
    }
    if let Some(s) = str_(p, "coolant_mode") {
        o.coolant_mode = s.to_string();
    }
    if let Some(v) = num(p, "lead_in") {
        o.lead_in = v;
    }
    if let Some(v) = num(p, "lead_out") {
        o.lead_out = v;
    }
    if let Some(v) = num(p, "ramp_angle") {
        o.ramp_angle = v;
    }
    if let Some(v) = bool_(p, "holding_tags") {
        o.holding_tags = v;
    }
    if let Some(v) = num(p, "tag_height") {
        o.tag_height = v;
    }
    if let Some(v) = num(p, "tag_width") {
        o.tag_width = v;
    }
    if let Some(v) = bool_(p, "dogbone") {
        o.dogbone = v;
    }
    if let Some(v) = p.get("finishing_passes").and_then(Value::as_u64) {
        o.finishing_passes = v as u32;
    }
    if let Some(v) = num(p, "peck_depth") {
        o.peck_depth = v;
    }
    if let Some(v) = num(p, "helix_angle") {
        o.helix_angle = v;
    }
    if let Some(s) = str_(p, "post_processor") {
        o.post_processor = s.to_string();
    }
    if let Some(v) = num(p, "tool_length") {
        o.tool_length = v;
    }
    if let Some(v) = num(p, "tool_flute_length") {
        o.tool_flute_length = v;
    }
    if let Some(s) = str_(p, "spindle_dir") {
        o.spindle_dir = s.to_string();
    }
    o
}

fn op_add(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "cam.op.add";
    if s.cam.setup.is_none() {
        return Err(bad(cmd, "create a setup with cam.setup.create first"));
    }
    let kind = str_(p, "kind").and_then(OpKind::parse).ok_or_else(|| bad(cmd, "kind must be prepare|waam_deposit|mill_rough|mill_finish|inspect"))?;
    let mut params = p.get("params").map(op_params_from).unwrap_or_default();
    if let Some(pid) = str_(p, "process") {
        let entry = find_process(pid).ok_or_else(|| bad(cmd, format!("unknown process `{pid}`")))?;
        params = entry.params;
        params.process_id = entry.id;
    }
    validate_params(&params).map_err(|e| bad(cmd, e.to_string()))?;
    let name = str_(p, "name").map(str::to_string);
    let id = s.cam.add_op(kind, name, params);
    s.revision += 1;
    let op = s.cam.ops.iter().find(|o| o.id == id).ok_or_else(|| EngineError::Other("op missing after add".into()))?;
    Ok(json!({"op": op}))
}

fn op_remove(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "cam.op.remove";
    let id = p.get("id").and_then(Value::as_u64).ok_or_else(|| bad(cmd, "`id` required"))?;
    if !s.cam.remove_op(id) {
        return Err(bad(cmd, format!("unknown op id {id}")));
    }
    s.revision += 1;
    Ok(json!({"ops": s.cam.ops, "selected_op": s.cam.selected_op}))
}

fn op_select(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "cam.op.select";
    let id = p.get("id").and_then(Value::as_u64).ok_or_else(|| bad(cmd, "`id` required"))?;
    if !s.cam.ops.iter().any(|o| o.id == id) {
        return Err(bad(cmd, format!("unknown op id {id}")));
    }
    s.cam.selected_op = Some(id);
    s.revision += 1;
    Ok(json!({"selected_op": id}))
}

fn op_reorder(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "cam.op.reorder";
    let order: Vec<u64> = p
        .get("order")
        .and_then(Value::as_array)
        .ok_or_else(|| bad(cmd, "`order` must be an array of op ids"))?
        .iter()
        .map(|v| v.as_u64().ok_or_else(|| bad(cmd, "each order entry must be a number")))
        .collect::<Result<Vec<_>>>()?;
    s.cam.reorder(&order).map_err(|e| bad(cmd, e))?;
    s.revision += 1;
    Ok(json!({"ops": s.cam.ops}))
}

fn op_params_set(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "cam.op.params";
    let id = p.get("id").and_then(Value::as_u64).ok_or_else(|| bad(cmd, "`id` required"))?;
    let params_v = p.get("params").ok_or_else(|| bad(cmd, "`params` required"))?;
    let op = s.cam.op_mut(id).ok_or_else(|| bad(cmd, format!("unknown op id {id}")))?;
    let params = op_params_patch(&op.params, params_v);
    validate_params(&params).map_err(|e| bad(cmd, e.to_string()))?;
    op.params = params;
    op.toolpath = None;
    s.revision += 1;
    Ok(json!({"op": s.cam.ops.iter().find(|o| o.id == id)}))
}

fn session_meshes(s: &Session) -> Result<Mesh> {
    let st = s.world_state()?;
    let meshes: Vec<_> = st.bodies.iter().map(|b| b.mesh()).collect();
    let refs: Vec<&Mesh> = meshes.iter().map(|m| m.as_ref()).collect();
    Ok(merge_meshes(&refs))
}

fn op_generate(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "cam.op.generate";
    let setup = s.cam.setup.clone().ok_or_else(|| bad(cmd, "create a setup with cam.setup.create first"))?;
    let use_mesh = bool_(p, "use_mesh").unwrap_or(true);
    let use_prior = bool_(p, "use_prior_deposit").unwrap_or(true);
    let mesh = if use_mesh { Some(session_meshes(s)?) } else { None };
    let ids: Vec<u64> = if let Some(id) = p.get("id").and_then(Value::as_u64) {
        vec![id]
    } else if let Some(arr) = p.get("ids").and_then(Value::as_array) {
        arr.iter().filter_map(Value::as_u64).collect()
    } else {
        s.cam.ops.iter().map(|o| o.id).collect()
    };
    if ids.is_empty() {
        return Err(bad(cmd, "no operations to generate"));
    }
    let mut generated = Vec::new();
    let mut as_built = Aabb3::EMPTY;
    // Walk ops in order so prior deposit envelopes apply even when generating a subset — scan all ops.
    let order: Vec<u64> = s.cam.ops.iter().map(|o| o.id).collect();
    for id in order {
        let (kind, params) = {
            let op = s.cam.ops.iter().find(|o| o.id == id).ok_or_else(|| bad(cmd, format!("unknown op id {id}")))?;
            (op.kind, op.params.clone())
        };
        if !ids.contains(&id) {
            if kind == OpKind::WaamDeposit {
                if let Some(tp) = s.cam.ops.iter().find(|o| o.id == id).and_then(|o| o.toolpath.as_ref()) {
                    let e = deposit_envelope(tp);
                    if !e.is_empty() {
                        as_built = as_built.union(&e);
                    }
                }
            }
            continue;
        }
        // Mill uses as-built deposit envelope; subsequent WAAM continues from the same as-built top/XY.
        let prior = if use_prior && !as_built.is_empty() && matches!(kind, OpKind::MillRough | OpKind::MillFinish | OpKind::WaamDeposit) {
            Some(as_built)
        } else {
            None
        };
        let mut tp = generate_op(GenerateParams {
            setup: &setup,
            kind,
            params: &params,
            mesh: mesh.as_ref(),
            prior_envelope: prior,
            tool_axis: setup.tool_axis,
        })
        .map_err(|e| bad(cmd, e.to_string()))?;
        tp.stamp_ex(id, format!("{}:{id}", kind.as_str()), params.spindle, params.tool_number);
        if kind == OpKind::WaamDeposit {
            let e = deposit_envelope(&tp);
            if !e.is_empty() {
                as_built = as_built.union(&e);
            }
        }
        let n = tp.len();
        if let Some(op) = s.cam.op_mut(id) {
            op.toolpath.replace(tp);
            generated.push(json!({"id": id, "points": n}));
        }
    }
    s.cam.refresh_deposit_layers();
    s.cam.rebuild_as_built();
    s.revision += 1;
    if let Some(path) = s.path.clone() {
        let _ = save_sidecar(std::path::Path::new(&path), &s.cam);
    }
    Ok(json!({"generated": generated, "deposit_layers": s.cam.deposit_layers.len()}))
}

fn template_hybrid(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "cam.template.hybrid";
    if s.cam.setup.is_none() {
        return Err(bad(cmd, "create a setup first"));
    }
    let mut deposit = str_(p, "deposit_process")
        .and_then(find_process)
        .map(|e| e.params)
        .unwrap_or_else(|| find_process("steel-waam-2mm").map(|e| e.params).unwrap_or_default());
    let rough = str_(p, "rough_process")
        .and_then(find_process)
        .map(|e| e.params)
        .unwrap_or_else(|| find_process("endmill-6-rough").map(|e| e.params).unwrap_or_default());
    let finish = str_(p, "finish_process")
        .and_then(find_process)
        .map(|e| e.params)
        .unwrap_or_else(|| find_process("endmill-6-finish").map(|e| e.params).unwrap_or_default());
    if let Some(layers) = p.get("layers").and_then(Value::as_u64) {
        deposit.max_layers = Some((layers as u32).max(1));
    } else {
        // Drop process-library caps (often 5) so apply_hybrid_template fills stock height.
        deposit.max_layers = None;
    }
    s.cam.apply_hybrid_template(deposit, rough, finish);
    s.revision += 1;
    Ok(json!({"ops": s.cam.ops, "schedule": s.cam.schedule}))
}

fn schedule_set(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "cam.schedule.set";
    if s.cam.setup.is_none() {
        return Err(bad(cmd, "create a setup first"));
    }
    if let Some(arr) = p.get("phases").and_then(Value::as_array) {
        let mut phases = Vec::new();
        for (i, ph) in arr.iter().enumerate() {
            let kind = str_(ph, "kind").unwrap_or("");
            match kind {
                "waam" | "waam_band" => {
                    let layers = ph.get("layers").and_then(Value::as_u64).unwrap_or(5) as u32;
                    let name = str_(ph, "name").unwrap_or(&format!("WAAM {}", i + 1)).to_string();
                    phases.push(SchedulePhase::WaamBand {
                        name,
                        layers: layers.max(1),
                        z_min: num(ph, "z_min"),
                        z_max: num(ph, "z_max"),
                    });
                }
                "mill" | "mill_phase" => {
                    let finish = bool_(ph, "finish").unwrap_or(false);
                    let strategy = str_(ph, "strategy").and_then(MillStrategy::parse).unwrap_or(if finish {
                        MillStrategy::Profile
                    } else {
                        MillStrategy::Rest
                    });
                    let name = str_(ph, "name")
                        .unwrap_or(if finish { "Finish Mill" } else { "Intermediate Mill" })
                        .to_string();
                    phases.push(SchedulePhase::MillPhase {
                        name,
                        finish,
                        strategy,
                        z_min: num(ph, "z_min"),
                        z_max: num(ph, "z_max"),
                    });
                }
                other => return Err(bad(cmd, format!("unknown schedule phase kind `{other}`"))),
            }
        }
        s.cam.schedule = HybridSchedule { phases };
    } else if let Some(layers) = p.get("layers").and_then(Value::as_u64) {
        s.cam.schedule = HybridSchedule::default_alternating((layers as u32).max(1));
    } else {
        return Err(bad(cmd, "provide `layers` or `phases`"));
    }
    let deposit = find_process("steel-waam-2mm").map(|e| e.params).unwrap_or_default();
    let rough = find_process("endmill-6-rough").map(|e| e.params).unwrap_or_default();
    let finish = find_process("endmill-6-finish").map(|e| e.params).unwrap_or_default();
    s.cam.apply_schedule(deposit, rough, finish);
    s.revision += 1;
    Ok(json!({"schedule": s.cam.schedule, "ops": s.cam.ops}))
}

fn schedule_get(s: &mut Session, _p: &Value) -> Result<Value> {
    Ok(json!({"schedule": s.cam.schedule}))
}

fn process_list(_s: &mut Session, _p: &Value) -> Result<Value> {
    Ok(json!({"processes": builtin_library()}))
}

fn tool_list(_s: &mut Session, _p: &Value) -> Result<Value> {
    Ok(json!({"tools": builtin_tools()}))
}

fn tool_apply(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "cam.tool.apply";
    let id = p.get("id").and_then(Value::as_u64).ok_or_else(|| bad(cmd, "`id` required"))?;
    let tool_id = str_(p, "tool").ok_or_else(|| bad(cmd, "`tool` id required"))?;
    let tc = find_tool(tool_id).ok_or_else(|| bad(cmd, format!("unknown tool `{tool_id}`")))?;
    let op = s.cam.op_mut(id).ok_or_else(|| bad(cmd, format!("unknown op id {id}")))?;
    tc.apply_to_params(&mut op.params);
    op.toolpath = None;
    s.revision += 1;
    Ok(json!({"op": s.cam.ops.iter().find(|o| o.id == id)}))
}

fn stock_rebuild(s: &mut Session, _p: &Value) -> Result<Value> {
    let cmd = "cam.stock.rebuild";
    if s.cam.setup.is_none() {
        return Err(bad(cmd, "create a setup first"));
    }
    s.cam.rebuild_as_built();
    s.revision += 1;
    Ok(json!({
        "envelope": s.cam.as_built_envelope(),
        "volume": s.cam.as_built.volume(),
        "nx": s.cam.as_built.nx,
        "ny": s.cam.as_built.ny
    }))
}

fn sim_results(s: &mut Session, _p: &Value) -> Result<Value> {
    let path = s.cam.merged_toolpath();
    let hits = s.cam.last_hit_indices.len();
    let results = compute_results(&path, s.cam.as_built.volume(), hits);
    Ok(json!({"results": results}))
}

fn export_gcode(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "cam.toolpath.export_gcode";
    let path = str_(p, "path").ok_or_else(|| bad(cmd, "`path` is required"))?;
    let tp = if let Some(id) = p.get("id").and_then(Value::as_u64) {
        s.cam.ops.iter().find(|o| o.id == id).and_then(|o| o.toolpath.clone()).ok_or_else(|| bad(cmd, format!("op {id} has no toolpath")))?
    } else {
        let merged = s.cam.merged_toolpath();
        if merged.is_empty() {
            return Err(bad(cmd, "no toolpath to export"));
        }
        merged
    };
    let name = str_(p, "name").unwrap_or("solidcraft");
    let post = str_(p, "post").unwrap_or_else(|| s.cam.setup.as_ref().map(|u| u.post.as_str()).unwrap_or("linuxcnc"));
    let emit_rotary = bool_(p, "emit_rotary").unwrap_or(s.cam.setup.as_ref().map(|u| u.axes.emit_rotary_default()).unwrap_or(false));
    let spindle = s
        .cam
        .ops
        .iter()
        .find(|o| matches!(o.kind, OpKind::MillRough | OpKind::MillFinish) && o.params.spindle > 0.0)
        .map(|o| o.params.spindle)
        .or_else(|| s.cam.ops.iter().find_map(|o| (o.params.spindle > 0.0).then_some(o.params.spindle)))
        .unwrap_or(6000.0);
    let text = export_ngc_post(&tp, name, post, spindle, emit_rotary).map_err(|e| bad(cmd, e.to_string()))?;
    if let Some(parent) = std::path::Path::new(path).parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|e| bad(cmd, format!("cannot create directory: {e}")))?;
        }
    }
    std::fs::write(path, &text).map_err(|e| bad(cmd, format!("cannot write {path}: {e}")))?;
    Ok(json!({"path": path, "bytes": text.len(), "points": tp.len(), "post": post}))
}

fn sim_play(s: &mut Session, _p: &Value) -> Result<Value> {
    s.cam.sim.play();
    s.revision += 1;
    Ok(json!({"sim": s.cam.sim}))
}

fn sim_pause(s: &mut Session, _p: &Value) -> Result<Value> {
    s.cam.sim.pause();
    s.revision += 1;
    Ok(json!({"sim": s.cam.sim}))
}

fn sim_seek(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "cam.sim.seek";
    let cursor = num(p, "s").ok_or_else(|| bad(cmd, "`s` required"))?;
    let path = s.cam.merged_toolpath();
    s.cam.sim.seek(cursor, &path);
    s.revision += 1;
    let at = path.at_length(s.cam.sim.cursor);
    Ok(json!({"sim": s.cam.sim, "point": at.map(|(p, _, _, _)| p), "layer": at.and_then(|(_, _, l, _)| l), "axis": at.map(|(_, _, _, a)| a)}))
}

fn sim_collision(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "cam.sim.collision_check";
    let radius = num(p, "radius").unwrap_or_else(|| {
        s.cam.ops.iter().find(|o| matches!(o.kind, OpKind::MillRough | OpKind::MillFinish)).map(|o| o.params.tool_diameter * 0.5).unwrap_or(3.0)
    });
    let tp = s.cam.merged_toolpath();
    if tp.is_empty() {
        return Err(bad(cmd, "no toolpath"));
    }
    let obstacles = s.cam.obstacles.clone();
    let include_machine = bool_(p, "include_machine").unwrap_or(true);
    let flute = radius * 4.0;
    let mut report = check_toolpath_cylinder(&tp, radius, flute, &obstacles, Some(radius.max(0.5)));
    if report.hits.is_empty() {
        report = check_toolpath_sampled(&tp, radius, &obstacles, Some(radius.max(0.5)));
    }
    if include_machine {
        append_machine_travel_hits(&mut report, &tp, &s.cam.machine.work_volume, obstacles.len());
    }
    s.cam.last_hit_indices = report.hits.iter().map(|h| h.index).collect();
    let check_rotary = s.cam.setup.as_ref().map(|u| u.axes.emit_rotary_default()).unwrap_or(false);
    let travel = preflight_ex(&tp, &s.cam.machine, false, check_rotary);
    s.revision += 1;
    Ok(json!({
        "report": report,
        "radius": radius,
        "travel": travel,
        "obstacles": obstacles.len(),
        "include_machine": include_machine
    }))
}

fn obstacle_add(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "cam.obstacle.add";
    let box_ = parse_aabb(p).map_err(|e| bad(cmd, e))?;
    s.cam.obstacles.push(box_);
    s.revision += 1;
    Ok(json!({"obstacles": s.cam.obstacles.len()}))
}

fn obstacle_clear(s: &mut Session, _p: &Value) -> Result<Value> {
    s.cam.obstacles.clear();
    s.revision += 1;
    Ok(json!({"obstacles": 0}))
}

fn machine_set(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "cam.machine.set";
    let mut m = s.cam.machine.clone();
    if let Some(name) = str_(p, "name") {
        m.name = name.to_string();
    }
    if p.get("min").is_some() || p.get("max").is_some() {
        m.work_volume = parse_aabb(p).map_err(|e| bad(cmd, e))?;
    }
    if let Some(v) = num(p, "a_min") {
        m.a_min = v;
    }
    if let Some(v) = num(p, "a_max") {
        m.a_max = v;
    }
    if let Some(v) = num(p, "c_min") {
        m.c_min = v;
    }
    if let Some(v) = num(p, "c_max") {
        m.c_max = v;
    }
    s.cam.machine = m.clone();
    s.revision += 1;
    Ok(json!({"machine": m}))
}

fn cam_preflight(s: &mut Session, p: &Value) -> Result<Value> {
    let tp = if let Some(id) = p.get("id").and_then(Value::as_u64) {
        s.cam.ops.iter().find(|o| o.id == id).and_then(|o| o.toolpath.clone()).unwrap_or_default()
    } else {
        s.cam.merged_toolpath()
    };
    let rotary = bool_(p, "rotary").unwrap_or_else(|| s.cam.setup.as_ref().map(|u| u.axes.emit_rotary_default()).unwrap_or(false));
    let report = preflight_ex(&tp, &s.cam.machine, true, rotary);
    Ok(json!({"preflight": report, "rotary": rotary}))
}

fn device_list(s: &mut Session, _p: &Value) -> Result<Value> {
    Ok(json!({"devices": s.cam.devices}))
}

fn device_upsert(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "cam.device.upsert";
    let id = str_(p, "id").ok_or_else(|| bad(cmd, "`id` is required"))?.to_string();
    let drop_dir = str_(p, "drop_dir").ok_or_else(|| bad(cmd, "`drop_dir` is required"))?.to_string();
    let name = str_(p, "name").unwrap_or(id.as_str()).to_string();
    let axes = p.get("axes").and_then(Value::as_u64).unwrap_or(3).clamp(3, 5) as u8;
    let kind = match str_(p, "kind").unwrap_or("linux_cnc") {
        "linux_cnc" | "linuxcnc" => DeviceKind::LinuxCnc,
        other => return Err(bad(cmd, format!("unknown kind `{other}`"))),
    };
    let device = DeviceTarget { id: id.clone(), name, kind, drop_dir: drop_dir.into(), axes };
    if let Some(slot) = s.cam.devices.iter_mut().find(|d| d.id == id) {
        *slot = device.clone();
    } else {
        s.cam.devices.push(device.clone());
    }
    s.revision += 1;
    Ok(json!({"device": device}))
}

fn device_send(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "cam.device.send";
    let id = str_(p, "device").ok_or_else(|| bad(cmd, "`device` id is required"))?;
    let device = s.cam.devices.iter().find(|d| d.id == id).cloned().ok_or_else(|| bad(cmd, format!("unknown device `{id}`")))?;
    let (file_name, text) = if let Some(path) = str_(p, "path") {
        let text = std::fs::read_to_string(path).map_err(|e| bad(cmd, format!("cannot read {path}: {e}")))?;
        let name = str_(p, "file_name")
            .map(str::to_string)
            .or_else(|| std::path::Path::new(path).file_name().map(|n| n.to_string_lossy().into_owned()))
            .unwrap_or_else(|| "part.ngc".into());
        (name, text)
    } else if let Some(gcode) = str_(p, "gcode") {
        (str_(p, "file_name").unwrap_or("part.ngc").to_string(), gcode.to_string())
    } else {
        let tp = if let Some(opid) = p.get("id").and_then(Value::as_u64) {
            s.cam.ops.iter().find(|o| o.id == opid).and_then(|o| o.toolpath.clone()).ok_or_else(|| bad(cmd, format!("op {opid} has no toolpath")))?
        } else {
            let m = s.cam.merged_toolpath();
            if m.is_empty() {
                return Err(bad(cmd, "no toolpath"));
            }
            m
        };
        if !bool_(p, "skip_preflight").unwrap_or(false) {
            let rotary = s.cam.setup.as_ref().map(|u| u.axes.emit_rotary_default()).unwrap_or(false);
            let report = preflight_ex(&tp, &s.cam.machine, true, rotary);
            if !report.ok {
                return Err(bad(cmd, format!("preflight failed: {} issue(s)", report.issues.len())));
            }
        }
        let post = s.cam.setup.as_ref().map(|u| u.post.as_str()).unwrap_or("linuxcnc");
        let emit = s.cam.setup.as_ref().map(|u| u.axes.emit_rotary_default()).unwrap_or(false);
        let spindle = s
            .cam
            .ops
            .iter()
            .find(|o| matches!(o.kind, OpKind::MillRough | OpKind::MillFinish) && o.params.spindle > 0.0)
            .map(|o| o.params.spindle)
            .unwrap_or(6000.0);
        let text = export_ngc_post(&tp, "solidcraft", post, spindle, emit).map_err(|e| bad(cmd, e.to_string()))?;
        (str_(p, "file_name").unwrap_or("part.ngc").to_string(), text)
    };
    let dest = send_gcode(&device, &file_name, &text).map_err(|e| bad(cmd, e.to_string()))?;
    // Status stamp for operators.
    let stamp = dest.with_extension("sent.json");
    let _ = std::fs::write(&stamp, json!({"device": device.id, "file": file_name, "bytes": text.len()}).to_string());
    Ok(json!({"path": dest, "device": device.id, "bytes": text.len(), "stamp": stamp}))
}

fn session_save(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "cam.session.save";
    let path = str_(p, "path").map(str::to_string).or_else(|| s.path.clone()).ok_or_else(|| bad(cmd, "no design path"))?;
    let out = save_sidecar(std::path::Path::new(&path), &s.cam).map_err(|e| bad(cmd, e.to_string()))?;
    Ok(json!({"path": out}))
}

fn session_load(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "cam.session.load";
    let path = str_(p, "path").map(str::to_string).or_else(|| s.path.clone()).ok_or_else(|| bad(cmd, "no design path"))?;
    let cam = load_sidecar(std::path::Path::new(&path)).map_err(|e| bad(cmd, e.to_string()))?;
    s.cam = cam;
    s.revision += 1;
    Ok(json!({"ops": s.cam.ops.len(), "setup": s.cam.setup.is_some()}))
}

fn cam_state(s: &mut Session, _p: &Value) -> Result<Value> {
    let path = s.cam.merged_toolpath();
    let at = path.at_length(s.cam.sim.cursor);
    Ok(json!({
        "setup": s.cam.setup,
        "ops": s.cam.ops.iter().map(|o| json!({
            "id": o.id,
            "kind": o.kind,
            "name": o.name,
            "points": o.toolpath.as_ref().map(|t| t.len()).unwrap_or(0),
            "process_id": o.params.process_id,
            "params": o.params,
            "selected": s.cam.selected_op == Some(o.id),
        })).collect::<Vec<_>>(),
        "selected_op": s.cam.selected_op,
        "processes": builtin_library().iter().map(|e| json!({"id": e.id, "name": e.name, "kind": e.kind})).collect::<Vec<_>>(),
        "as_built": s.cam.as_built_envelope(),
        "sim": s.cam.sim,
        "sim_point": at.map(|(p, _, _, _)| p),
        "sim_axis": at.map(|(_, _, _, a)| a),
        "devices": s.cam.devices,
        "obstacles": s.cam.obstacles,
        "machine": s.cam.machine,
        "last_hit_indices": s.cam.last_hit_indices,
        "deposit_layers": s.cam.deposit_layers,
        "schedule": s.cam.schedule,
        "as_built_stock": {
            "volume": s.cam.as_built.volume(),
            "nx": s.cam.as_built.nx,
            "ny": s.cam.as_built.ny,
            "envelope": s.cam.as_built.envelope(),
        },
        "schema_version": s.cam.schema_version,
        "path_length": path.length(),
        "sim_results": compute_results(&path, s.cam.as_built.volume(), s.cam.last_hit_indices.len()),
        "playing": s.cam.sim.status == SimStatus::Playing,
    }))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::Session;

    #[test]
    fn hybrid_pipeline_exports_ngc() {
        let mut s = Session::new(solidcraft_doc::Document::new("cam"));
        s.execute("cam.setup.create", &json!({"layers": 5})).unwrap();
        // setup.create doesn't take layers — apply template with layers
        s.execute("cam.template.hybrid", &json!({"layers": 5})).unwrap();
        s.execute("cam.op.generate", &json!({"use_mesh": false})).unwrap();
        let dir = std::env::temp_dir().join(format!("sc-cam-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let ngc = dir.join("part.ngc");
        s.execute("cam.toolpath.export_gcode", &json!({"path": ngc.to_string_lossy()})).unwrap();
        let text = std::fs::read_to_string(&ngc).unwrap();
        assert!(text.contains("G1 "));
        assert!(text.contains("M0 "));
        s.execute("cam.machine.set", &json!({"min":[-1000,-1000,-100],"max":[1000,1000,1000]})).unwrap();
        s.execute("cam.device.upsert", &json!({"id":"cnc","drop_dir": dir.join("drop").to_string_lossy()})).unwrap();
        let sent = s.execute("cam.device.send", &json!({"device":"cnc","file_name":"out.ngc"})).unwrap();
        assert!(sent["path"].as_str().unwrap().contains("out.ngc"));
        let design = dir.join("part.solidcraft");
        std::fs::write(&design, "{}").unwrap();
        s.path = Some(design.to_string_lossy().into());
        s.execute("cam.session.save", &json!({})).unwrap();
        s.execute("cam.session.load", &json!({})).unwrap();
        let state = s.execute("cam.state", &json!({})).unwrap();
        assert_eq!(state["schema_version"], 2);
        let results = s.execute("cam.sim.results", &json!({})).unwrap();
        assert!(results["results"]["path_length_mm"].as_f64().unwrap() > 0.0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn schedule_layers_then_mill() {
        let mut s = Session::new(solidcraft_doc::Document::new("cam"));
        s.execute("cam.setup.create", &json!({"template": false})).unwrap();
        s.execute("cam.schedule.set", &json!({"layers": 3})).unwrap();
        let waam = s.cam.ops.iter().filter(|o| o.kind == OpKind::WaamDeposit).count();
        assert_eq!(waam, 2);
        assert_eq!(s.cam.ops.iter().find(|o| o.kind == OpKind::WaamDeposit).unwrap().params.max_layers, Some(3));
    }
}
