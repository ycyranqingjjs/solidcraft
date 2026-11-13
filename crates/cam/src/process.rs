//! Built-in process / tool library for OpParams templates.

use serde::{Deserialize, Serialize};

use crate::setup::{MillStrategy, OpParams, PathPattern};
use crate::{CamError, Result};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProcessEntry {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub params: OpParams,
    pub notes: String,
}

pub fn builtin_library() -> Vec<ProcessEntry> {
    vec![
        ProcessEntry {
            id: "steel-waam-2mm".into(),
            name: "Steel WAAM 2 mm layer".into(),
            kind: "waam_deposit".into(),
            params: OpParams {
                layer_height: 2.0,
                tool_diameter: 3.0,
                bead_width: 3.0,
                stepover: 0.5,
                stepdown: 2.0,
                allowance: 0.0,
                feed: 350.0,
                clear_z: 8.0,
                spindle: 0.0,
                process_id: "steel-waam-2mm".into(),
                max_layers: Some(5),
                pattern: PathPattern::Zigzag,
                wfs: 4000.0,
                voltage: 22.0,
                tool_id: "torch-waam".into(),
                ..Default::default()
            },
            notes: "Mild steel wire, 1.2 mm".into(),
        },
        ProcessEntry {
            id: "alum-waam-1.5mm".into(),
            name: "Aluminium WAAM 1.5 mm".into(),
            kind: "waam_deposit".into(),
            params: OpParams {
                layer_height: 1.5,
                tool_diameter: 2.5,
                bead_width: 2.5,
                stepover: 0.45,
                stepdown: 1.5,
                allowance: 0.0,
                feed: 500.0,
                clear_z: 8.0,
                spindle: 0.0,
                process_id: "alum-waam-1.5mm".into(),
                max_layers: Some(5),
                pattern: PathPattern::Weave,
                wfs: 5000.0,
                voltage: 18.0,
                tool_id: "torch-waam".into(),
                ..Default::default()
            },
            notes: "ER4043 wire".into(),
        },
        ProcessEntry {
            id: "endmill-6-rough".into(),
            name: "Ø6 endmill rough".into(),
            kind: "mill_rough".into(),
            params: OpParams {
                layer_height: 2.0,
                tool_diameter: 6.0,
                stepover: 0.4,
                stepdown: 2.0,
                allowance: 0.5,
                feed: 600.0,
                clear_z: 5.0,
                spindle: 8000.0,
                process_id: "endmill-6-rough".into(),
                mill_strategy: MillStrategy::Rest,
                stock_mode: true,
                tool_id: "em6-rough".into(),
                tool_number: 1,
                ..Default::default()
            },
            notes: "HSS / carbide roughing (REST)".into(),
        },
        ProcessEntry {
            id: "endmill-6-finish".into(),
            name: "Ø6 endmill finish".into(),
            kind: "mill_finish".into(),
            params: OpParams {
                layer_height: 1.0,
                tool_diameter: 6.0,
                stepover: 0.2,
                stepdown: 1.0,
                allowance: 0.0,
                feed: 400.0,
                clear_z: 5.0,
                spindle: 10000.0,
                process_id: "endmill-6-finish".into(),
                mill_strategy: MillStrategy::Profile,
                stock_mode: false,
                tool_id: "em6-finish".into(),
                tool_number: 2,
                ..Default::default()
            },
            notes: "Finish pass".into(),
        },
    ]
}

pub fn find(id: &str) -> Option<ProcessEntry> {
    builtin_library().into_iter().find(|e| e.id == id)
}

pub fn validate_params(p: &OpParams) -> Result<()> {
    if !(p.layer_height.is_finite() && p.layer_height > 0.0 && p.layer_height < 50.0) {
        return Err(CamError::msg("layer_height out of range (0, 50) mm"));
    }
    if !(p.tool_diameter.is_finite() && p.tool_diameter > 0.0 && p.tool_diameter < 200.0) {
        return Err(CamError::msg("tool_diameter out of range (0, 200) mm"));
    }
    if !(p.stepover.is_finite() && p.stepover > 0.0 && p.stepover <= 1.0) {
        return Err(CamError::msg("stepover must be in (0, 1]"));
    }
    if !(p.feed.is_finite() && p.feed >= 0.0 && p.feed < 1.0e6) {
        return Err(CamError::msg("feed out of range"));
    }
    if let Some(n) = p.max_layers {
        if n == 0 || n > 10_000 {
            return Err(CamError::msg("max_layers must be in 1..=10000"));
        }
    }
    if p.bead_width.is_finite() && p.bead_width < 0.0 {
        return Err(CamError::msg("bead_width must be >= 0"));
    }
    Ok(())
}
