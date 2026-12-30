pub mod beat_follow;
pub mod choke_solver;
pub mod error;
pub mod scheduler;

#[cfg(test)]
mod tests;

pub use beat_follow::BeatFollowSnapshot;
pub use choke_solver::{ChokeResolutionPlan, FollowLinkNode};
pub use error::ScenePlannerError;
pub use scheduler::{
    MAX_FOLLOW_CHAIN_DEPTH, MAX_PENDING_TRIGGERS, PLANNER_EXTRA_FIELD_KEY, PendingLaunchEvent,
    QuantizeDivision, QuantizedScenePlanner, TriggerTargetKind,
};
