//! Tool library and ToolController (FreeCAD Path–style feeds / geometry).

use serde::{Deserialize, Serialize};

use crate::setup::OpParams;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ToolBit {
    pub id: String,
    pub name: String,
    pub diameter: f64,
    pub length: f64,
    pub corner_radius: f64,
    /// Optional flute count (informational).
    #[serde(default)]
    pub flutes: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ToolController {
    pub id: String,
    pub name: String,
    pub tool: ToolBit,
    pub feed: f64,
    pub rapid: f64,
    pub spindle: f64,
    /// LinuxCNC tool number for T/M6.
    pub tool_number: u32,
}

impl ToolController {
    pub fn apply_to_params(&self, p: &mut OpParams) {
        p.tool_diameter = self.tool.diameter;
        p.feed = self.feed;
        p.spindle = self.spindle;
        p.tool_id = self.id.clone();
        p.tool_number = self.tool_number;
    }
}

pub fn builtin_tools() -> Vec<ToolController> {
    vec![
        ToolController {
            id: "em6-rough".into(),
            name: "Ø6 rough endmill".into(),
            tool: ToolBit {
                id: "em6".into(),
                name: "Ø6 flat".into(),
                diameter: 6.0,
                length: 50.0,
                corner_radius: 0.0,
                flutes: 4,
            },
            feed: 600.0,
            rapid: 3000.0,
            spindle: 8000.0,
            tool_number: 1,
        },
        ToolController {
            id: "em6-finish".into(),
            name: "Ø6 finish endmill".into(),
            tool: ToolBit {
                id: "em6".into(),
                name: "Ø6 flat".into(),
                diameter: 6.0,
                length: 50.0,
                corner_radius: 0.0,
                flutes: 4,
            },
            feed: 400.0,
            rapid: 3000.0,
            spindle: 10000.0,
            tool_number: 2,
        },
        ToolController {
            id: "torch-waam".into(),
            name: "WAAM torch / wire".into(),
            tool: ToolBit {
                id: "torch".into(),
                name: "WAAM torch".into(),
                diameter: 3.0,
                length: 80.0,
                corner_radius: 0.0,
                flutes: 0,
            },
            feed: 350.0,
            rapid: 2000.0,
            spindle: 0.0,
            tool_number: 0,
        },
    ]
}

pub fn find_tool(id: &str) -> Option<ToolController> {
    builtin_tools().into_iter().find(|t| t.id == id)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn apply_sets_diameter() {
        let tc = find_tool("em6-rough").unwrap();
        let mut p = OpParams::default();
        tc.apply_to_params(&mut p);
        assert!((p.tool_diameter - 6.0).abs() < 1e-9);
        assert_eq!(p.tool_number, 1);
    }
}
