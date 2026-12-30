pub mod error;
pub mod history;
pub mod model;
pub mod velocity;
pub mod zone;

#[cfg(test)]
mod tests;

pub use error::MpeExpressionError;
pub use history::{DEFAULT_MPE_HISTORY_LIMIT, MpeExpressionHistory, MpeExpressionUndoRecord};
pub use model::{
    ClipMpeExpressionStore, DEFAULT_CHANCE_PERCENT, DEFAULT_PITCH_BEND_SEMITONES,
    DEFAULT_PRESSURE_VALUE, DEFAULT_RELEASE_VELOCITY, DEFAULT_SLIDE_VALUE, EvaluatedNoteExpression,
    ExpressionCurveMode, ExpressionKeyframe, ExpressionLane, ExpressionLaneKind,
    MAX_EXPONENTIAL_CURVATURE, MAX_KEYFRAMES_PER_LANE, MAX_NORMALIZED_EXPR,
    MAX_PITCH_BEND_SEMITONES, MAX_VELOCITY_RANDOM_RANGE, MIN_EXPONENTIAL_CURVATURE,
    MIN_NORMALIZED_EXPR, MIN_PITCH_BEND_SEMITONES, MPE_EXPRESSION_EXTENSION_KEY,
    MPE_EXPRESSION_SCHEMA_VERSION, NoteExpression,
};
pub use velocity::{
    MAX_DYNAMICS_RATIO, MAX_RAMP_EXPONENT, MAX_RANDOMIZE_AMOUNT, MIN_DYNAMICS_RATIO,
    MIN_RAMP_EXPONENT, VelocityBrushInterpolation, VelocityBrushStroke, VelocityDeltaBatch,
    VelocityDynamicsSpec, VelocityEditTarget, VelocityRampCurve, VelocityRampSpec,
    VelocityRandomizeSpec, VelocityStrokePoint, apply_velocity_brush, apply_velocity_dynamics,
    apply_velocity_ramp, apply_velocity_randomize,
};
pub use zone::{
    DEFAULT_MPE_PITCH_BEND_RANGE_SEMITONES, MPE_LOWER_MASTER_CHANNEL,
    MPE_MAX_TOTAL_MEMBER_CHANNELS, MPE_UPPER_MASTER_CHANNEL, MpeChannelAllocator,
    MpeChannelAssignment, MpeZoneConfig, MpeZoneKind,
};
