//! Hybrid additive / subtractive CAM (WAAM + mill).
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
#![forbid(unsafe_code)]

mod collision;
mod device;
mod gcode;
mod machine;
mod ops;
mod persist;
mod plan;
mod post;
mod process;
mod setup;
mod sim;
mod slice;
mod stock;
mod tool_lib;
mod toolpath;

pub use collision::{
    CollisionHit, CollisionReport, append_machine_travel_hits, check_toolpath, check_toolpath_cylinder, check_toolpath_sampled,
};
pub use device::{DeviceKind, DeviceTarget, send_gcode};
pub use gcode::{export_ngc, export_ngc_post};
pub use machine::{MachineEnvelope, PreflightIssue, PreflightReport, preflight, preflight_ex};
pub use ops::{face_clear, pocket_clear, profile_contour, rest_rough};
pub use persist::{load as load_sidecar, save as save_sidecar, sidecar_path, try_load as try_load_sidecar};
pub use plan::{GenerateParams, deposit_envelope, generate_op, union_envelopes};
pub use post::{LinuxCncPost, PostOptions, PostProcessor, axis_to_ac, export_with_post};
pub use process::{ProcessEntry, builtin_library, find as find_process, validate_params};
pub use setup::{CamSession, HybridSchedule, MachineAxes, MillStrategy, Op, OpKind, OpParams, PathPattern, SchedulePhase, Setup};
pub use sim::{SimResults, SimState, SimStatus, compute_results};
pub use slice::{
    SliceBounds, SliceRegion, concentric_offsets, cut_segments, hatch_intervals_x, hatch_intervals_y, merge_meshes, offset_polygon,
    offset_toward_centroid, point_in_poly_xy, point_in_region, slice_bounds, slice_contour, slice_loops, slice_outline, slice_regions,
};
pub use stock::AsBuiltStock;
pub use tool_lib::{ToolBit, ToolController, builtin_tools, find_tool};
pub use toolpath::{MoveKind, Toolpath, Waypoint};

use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum CamError {
    #[error("{0}")]
    Message(String),
}

pub type Result<T> = std::result::Result<T, CamError>;

impl CamError {
    pub fn msg(s: impl Into<String>) -> Self {
        CamError::Message(s.into())
    }
}
