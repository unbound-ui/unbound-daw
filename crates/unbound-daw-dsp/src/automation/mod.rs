mod lane;
mod matrix;
mod modulator;
mod targets;

pub use lane::{
    CompiledAutomationLane, CompiledAutomationLanePatch, CompiledAutomationSegment,
    CompiledParamTarget, compile_automation_lane_patch, compile_automation_lane_patch_with_tempo,
    evaluate_segment_curve,
};
pub use matrix::{CompiledAutomationMatrix, CompiledModulatedTarget};
pub use modulator::{AdsrModStage, CompiledModSource, CompiledModulationRoute, CompiledModulator};
pub use targets::{find_node_idx, find_send_idx};
