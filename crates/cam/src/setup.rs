use serde::{Deserialize, Serialize};
use solidcore_record::Vec3;
use solidcraft_geom::Aabb3;

use crate::device::DeviceTarget;
use crate::machine::MachineEnvelope;
use crate::sim::SimState;
use crate::stock::AsBuiltStock;
use crate::toolpath::Toolpath;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MachineAxes {
    Three,
    Four,
    Five,
}

impl MachineAxes {
    pub fn as_str(self) -> &'static str {
        match self {
            MachineAxes::Three => "3",
            MachineAxes::Four => "4",
            MachineAxes::Five => "5",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim() {
            "3" | "three" => Some(MachineAxes::Three),
            "4" | "four" => Some(MachineAxes::Four),
            "5" | "five" => Some(MachineAxes::Five),
            _ => None,
        }
    }

    /// 4/5-axis setups emit A/C by default (3+2); continuous 5-axis is out of scope.
    pub fn emit_rotary_default(self) -> bool {
        !matches!(self, MachineAxes::Three)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Setup {
    pub name: String,
    pub stock: Aabb3,
    pub axes: MachineAxes,
    pub origin: Vec3,
    /// Unit tool axis for 3+2 / tilted deposit (default +Z).
    #[serde(default = "default_tool_axis")]
    pub tool_axis: Vec3,
    #[serde(default)]
    pub post: String,
}

fn default_tool_axis() -> Vec3 {
    Vec3::new(0.0, 0.0, 1.0)
}

impl Setup {
    pub fn from_stock(name: impl Into<String>, stock: Aabb3) -> Self {
        Setup {
            name: name.into(),
            stock,
            axes: MachineAxes::Three,
            origin: stock.min,
            tool_axis: default_tool_axis(),
            post: "linuxcnc".into(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OpKind {
    Prepare,
    WaamDeposit,
    MillRough,
    MillFinish,
    Inspect,
}

impl OpKind {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "prepare" => Some(OpKind::Prepare),
            "waam" | "waam_deposit" | "deposit" => Some(OpKind::WaamDeposit),
            "mill_rough" | "rough" => Some(OpKind::MillRough),
            "mill_finish" | "finish" => Some(OpKind::MillFinish),
            "inspect" => Some(OpKind::Inspect),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            OpKind::Prepare => "prepare",
            OpKind::WaamDeposit => "waam_deposit",
            OpKind::MillRough => "mill_rough",
            OpKind::MillFinish => "mill_finish",
            OpKind::Inspect => "inspect",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PathPattern {
    #[default]
    Zigzag,
    Weave,
    Contour,
}

impl PathPattern {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "zigzag" | "hatch" | "raster" => Some(PathPattern::Zigzag),
            "weave" => Some(PathPattern::Weave),
            "contour" | "concentric" => Some(PathPattern::Contour),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            PathPattern::Zigzag => "zigzag",
            PathPattern::Weave => "weave",
            PathPattern::Contour => "contour",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum MillStrategy {
    #[default]
    Pocket,
    Profile,
    Face,
    Rest,
}

impl MillStrategy {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "pocket" | "clear" => Some(MillStrategy::Pocket),
            "profile" | "contour" => Some(MillStrategy::Profile),
            "face" | "facing" => Some(MillStrategy::Face),
            "rest" => Some(MillStrategy::Rest),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            MillStrategy::Pocket => "pocket",
            MillStrategy::Profile => "profile",
            MillStrategy::Face => "face",
            MillStrategy::Rest => "rest",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OpParams {
    pub layer_height: f64,
    pub tool_diameter: f64,
    pub stepover: f64,
    pub stepdown: f64,
    pub allowance: f64,
    pub feed: f64,
    pub clear_z: f64,
    pub spindle: f64,
    #[serde(default)]
    pub process_id: String,
    /// Optional deposit/mill Z band (mm). `None` = use stock / prior envelope.
    #[serde(default)]
    pub region_z_min: Option<f64>,
    #[serde(default)]
    pub region_z_max: Option<f64>,
    /// Cap WAAM layers in this op (`None` = fill Z band).
    #[serde(default)]
    pub max_layers: Option<u32>,
    /// Bead width for WAAM (mm); 0 = use `tool_diameter`.
    #[serde(default)]
    pub bead_width: f64,
    #[serde(default)]
    pub pattern: PathPattern,
    /// Wire feed speed placeholder (mm/min).
    #[serde(default)]
    pub wfs: f64,
    /// Arc voltage placeholder.
    #[serde(default)]
    pub voltage: f64,
    /// Per-op tool axis override; `None` = setup tool_axis.
    #[serde(default)]
    pub workplane: Option<Vec3>,
    #[serde(default)]
    pub tool_id: String,
    #[serde(default)]
    pub tool_number: u32,
    #[serde(default)]
    pub mill_strategy: MillStrategy,
    /// When true, mill uses prior as-built REST semantics.
    #[serde(default)]
    pub stock_mode: bool,
}

impl Default for OpParams {
    fn default() -> Self {
        OpParams {
            layer_height: 2.0,
            tool_diameter: 6.0,
            stepover: 0.4,
            stepdown: 2.0,
            allowance: 0.5,
            feed: 400.0,
            clear_z: 5.0,
            spindle: 6000.0,
            process_id: String::new(),
            region_z_min: None,
            region_z_max: None,
            max_layers: None,
            bead_width: 0.0,
            pattern: PathPattern::Zigzag,
            wfs: 0.0,
            voltage: 0.0,
            workplane: None,
            tool_id: String::new(),
            tool_number: 0,
            mill_strategy: MillStrategy::Pocket,
            stock_mode: false,
        }
    }
}

impl OpParams {
    pub fn effective_bead_width(&self) -> f64 {
        if self.bead_width.is_finite() && self.bead_width > 0.0 {
            self.bead_width
        } else {
            self.tool_diameter.max(0.5)
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Op {
    pub id: u64,
    pub kind: OpKind,
    pub name: String,
    pub params: OpParams,
    pub toolpath: Option<Toolpath>,
}

/// One phase in the hybrid schedule (drives template / UI “N layers then mill”).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SchedulePhase {
    WaamBand {
        name: String,
        layers: u32,
        #[serde(default)]
        z_min: Option<f64>,
        #[serde(default)]
        z_max: Option<f64>,
    },
    MillPhase {
        name: String,
        finish: bool,
        #[serde(default)]
        strategy: MillStrategy,
        #[serde(default)]
        z_min: Option<f64>,
        #[serde(default)]
        z_max: Option<f64>,
    },
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct HybridSchedule {
    pub phases: Vec<SchedulePhase>,
}

impl HybridSchedule {
    /// Default: N layers WAAM → rough → N layers → finish (split by stock mid-Z when available).
    pub fn default_alternating(layers_per_band: u32) -> Self {
        let n = layers_per_band.max(1);
        HybridSchedule {
            phases: vec![
                SchedulePhase::WaamBand { name: "2. WAAM Deposit".into(), layers: n, z_min: None, z_max: None },
                SchedulePhase::MillPhase {
                    name: "3. Intermediate Mill".into(),
                    finish: false,
                    strategy: MillStrategy::Rest,
                    z_min: None,
                    z_max: None,
                },
                SchedulePhase::WaamBand { name: "4. Continue Deposit".into(), layers: n, z_min: None, z_max: None },
                SchedulePhase::MillPhase {
                    name: "5. Finish Mill".into(),
                    finish: true,
                    strategy: MillStrategy::Profile,
                    z_min: None,
                    z_max: None,
                },
            ],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CamSession {
    /// Sidecar schema version for forward-compatible loads.
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    pub setup: Option<Setup>,
    pub ops: Vec<Op>,
    pub next_op_id: u64,
    pub sim: SimState,
    pub devices: Vec<DeviceTarget>,
    pub obstacles: Vec<Aabb3>,
    #[serde(default)]
    pub selected_op: Option<u64>,
    #[serde(default)]
    pub machine: MachineEnvelope,
    /// Collision hit indices from last check (for viewport highlight).
    #[serde(default)]
    pub last_hit_indices: Vec<usize>,
    /// Layer AABBs for deposited material visualisation.
    #[serde(default)]
    pub deposit_layers: Vec<Aabb3>,
    #[serde(default)]
    pub schedule: HybridSchedule,
    #[serde(default)]
    pub as_built: AsBuiltStock,
}

fn default_schema_version() -> u32 {
    2
}

impl Default for CamSession {
    fn default() -> Self {
        CamSession {
            schema_version: default_schema_version(),
            setup: None,
            ops: Vec::new(),
            next_op_id: 1,
            sim: SimState::default(),
            devices: Vec::new(),
            obstacles: Vec::new(),
            selected_op: None,
            machine: MachineEnvelope::default(),
            last_hit_indices: Vec::new(),
            deposit_layers: Vec::new(),
            schedule: HybridSchedule::default(),
            as_built: AsBuiltStock::default(),
        }
    }
}

impl CamSession {
    pub fn clear_setup(&mut self) {
        self.setup = None;
        self.ops.clear();
        self.next_op_id = 1;
        self.sim = SimState::default();
        self.selected_op = None;
        self.last_hit_indices.clear();
        self.deposit_layers.clear();
        self.schedule = HybridSchedule::default();
        self.as_built = AsBuiltStock::default();
    }

    pub fn add_op(&mut self, kind: OpKind, name: Option<String>, params: OpParams) -> u64 {
        if self.next_op_id == 0 {
            self.next_op_id = 1;
        }
        let id = self.next_op_id;
        self.next_op_id = self.next_op_id.saturating_add(1);
        let name = name.unwrap_or_else(|| format!("{} {}", kind.as_str(), id));
        self.ops.push(Op { id, kind, name, params, toolpath: None });
        self.selected_op = Some(id);
        id
    }

    pub fn remove_op(&mut self, id: u64) -> bool {
        let before = self.ops.len();
        self.ops.retain(|o| o.id != id);
        if self.selected_op == Some(id) {
            self.selected_op = self.ops.first().map(|o| o.id);
        }
        self.ops.len() != before
    }

    pub fn op_mut(&mut self, id: u64) -> Option<&mut Op> {
        self.ops.iter_mut().find(|o| o.id == id)
    }

    pub fn reorder(&mut self, order: &[u64]) -> Result<(), String> {
        if order.len() != self.ops.len() {
            return Err("reorder list must list every op id once".into());
        }
        let mut next = Vec::with_capacity(self.ops.len());
        for id in order {
            let Some(pos) = self.ops.iter().position(|o| o.id == *id) else {
                return Err(format!("unknown op id {id}"));
            };
            next.push(self.ops.remove(pos));
        }
        if !self.ops.is_empty() {
            return Err("reorder list must list every op id once".into());
        }
        self.ops = next;
        Ok(())
    }

    pub fn merged_toolpath(&self) -> Toolpath {
        let mut out = Toolpath::default();
        for op in &self.ops {
            if let Some(tp) = &op.toolpath {
                out.append(tp);
            }
        }
        out
    }

    /// Build ops from [`Self::schedule`] (or default alternating) with deposit/rough/finish params.
    pub fn apply_schedule(&mut self, deposit: OpParams, rough: OpParams, finish: OpParams) {
        if self.schedule.phases.is_empty() {
            self.schedule = HybridSchedule::default_alternating(5);
        }
        let (z_lo, z_mid, z_hi) = self
            .setup
            .as_ref()
            .map(|s| {
                let lo = s.stock.min.z;
                let hi = s.stock.max.z;
                let mid = (lo + hi) * 0.5;
                (lo, mid, hi)
            })
            .unwrap_or((0.0, 5.0, 10.0));
        self.ops.clear();
        self.next_op_id = 1;
        let _ = self.add_op(OpKind::Prepare, Some("1. Prepare".into()), OpParams::default());
        let mut waam_idx = 0u32;
        for phase in self.schedule.phases.clone() {
            match phase {
                SchedulePhase::WaamBand { name, layers, z_min, z_max } => {
                    let mut p = deposit.clone();
                    p.max_layers = Some(layers.max(1));
                    let (lo, hi) = if z_min.is_some() || z_max.is_some() {
                        (z_min.unwrap_or(z_lo), z_max.unwrap_or(z_hi))
                    } else if waam_idx == 0 {
                        (z_lo, z_mid)
                    } else {
                        (z_mid, z_hi)
                    };
                    p.region_z_min = Some(lo);
                    p.region_z_max = Some(hi);
                    let _ = self.add_op(OpKind::WaamDeposit, Some(name), p);
                    waam_idx = waam_idx.saturating_add(1);
                }
                SchedulePhase::MillPhase { name, finish: is_finish, strategy, z_min, z_max } => {
                    let mut p = if is_finish { finish.clone() } else { rough.clone() };
                    p.mill_strategy = strategy;
                    p.stock_mode = !is_finish;
                    if z_min.is_some() || z_max.is_some() {
                        p.region_z_min = z_min;
                        p.region_z_max = z_max;
                    } else if !is_finish {
                        p.region_z_min = Some(z_lo);
                        p.region_z_max = Some(z_mid);
                    }
                    let kind = if is_finish { OpKind::MillFinish } else { OpKind::MillRough };
                    let _ = self.add_op(kind, Some(name), p);
                }
            }
        }
        if let Some(setup) = &self.setup {
            self.as_built = AsBuiltStock::from_aabb(setup.stock, 2.0);
        }
    }

    /// Insert hybrid alternating template: prepare → WAAM1 → rough → WAAM2 → finish.
    pub fn apply_hybrid_template(&mut self, deposit: OpParams, rough: OpParams, finish: OpParams) {
        let layers = deposit.max_layers.unwrap_or(5).max(1);
        self.schedule = HybridSchedule::default_alternating(layers);
        self.apply_schedule(deposit, rough, finish);
    }

    pub fn refresh_deposit_layers(&mut self) {
        self.deposit_layers.clear();
        for op in &self.ops {
            if op.kind != OpKind::WaamDeposit {
                continue;
            }
            let Some(tp) = &op.toolpath else { continue };
            let mut by_layer: std::collections::BTreeMap<u32, Aabb3> = std::collections::BTreeMap::new();
            for w in &tp.points {
                if w.kind != crate::toolpath::MoveKind::Deposit {
                    continue;
                }
                let layer = w.layer.unwrap_or(0);
                let e = by_layer.entry(layer).or_insert(Aabb3::EMPTY);
                e.add(w.p);
            }
            for (_, mut b) in by_layer {
                if !b.is_empty() {
                    b = b.inflated(0.5);
                    self.deposit_layers.push(b);
                }
            }
        }
    }

    /// Rebuild height-field stock from generated toolpaths.
    pub fn rebuild_as_built(&mut self) {
        let Some(setup) = &self.setup else { return };
        if self.as_built.is_empty() {
            self.as_built = AsBuiltStock::from_aabb(setup.stock, 2.0);
        }
        let mut bead_r = 1.5_f64;
        let mut layer_h = 2.0_f64;
        let mut tool_r = 3.0_f64;
        for op in &self.ops {
            match op.kind {
                OpKind::WaamDeposit => {
                    bead_r = op.params.effective_bead_width() * 0.5;
                    layer_h = op.params.layer_height;
                }
                OpKind::MillRough | OpKind::MillFinish => {
                    tool_r = op.params.tool_diameter * 0.5;
                }
                _ => {}
            }
        }
        let deposits: Vec<&Toolpath> = self
            .ops
            .iter()
            .filter(|o| o.kind == OpKind::WaamDeposit)
            .filter_map(|o| o.toolpath.as_ref())
            .collect();
        let mills: Vec<&Toolpath> = self
            .ops
            .iter()
            .filter(|o| matches!(o.kind, OpKind::MillRough | OpKind::MillFinish))
            .filter_map(|o| o.toolpath.as_ref())
            .collect();
        self.as_built.rebuild_from_toolpaths(&deposits, &mills, bead_r, layer_h, tool_r);
    }

    /// Union AABB of all deposited material (as-built after alternating WAAM).
    pub fn as_built_envelope(&self) -> Aabb3 {
        let hf = self.as_built.envelope();
        if !hf.is_empty() {
            return hf;
        }
        let mut out = Aabb3::EMPTY;
        for b in &self.deposit_layers {
            if !b.is_empty() {
                out = out.union(b);
            }
        }
        if out.is_empty() {
            for op in &self.ops {
                if op.kind != OpKind::WaamDeposit {
                    continue;
                }
                if let Some(tp) = &op.toolpath {
                    let e = crate::plan::deposit_envelope(tp);
                    if !e.is_empty() {
                        out = out.union(&e);
                    }
                }
            }
        }
        out
    }

    /// Thin fixture slab under stock (for collision / preprocess).
    pub fn stock_fixture_obstacle(&self) -> Option<Aabb3> {
        let setup = self.setup.as_ref()?;
        let s = setup.stock;
        if s.is_empty() {
            return None;
        }
        let h = 5.0_f64;
        Some(Aabb3 {
            min: Vec3::new(s.min.x - 10.0, s.min.y - 10.0, s.min.z - h),
            max: Vec3::new(s.max.x + 10.0, s.max.y + 10.0, s.min.z),
        })
    }
}
