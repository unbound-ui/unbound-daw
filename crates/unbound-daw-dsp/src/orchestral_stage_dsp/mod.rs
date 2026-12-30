pub mod engine;
pub mod expression;
pub mod hall_er;
pub mod mic_array;
pub mod params;

#[cfg(test)]
mod tests;

pub use engine::OrchestralStageDsp;
pub use expression::SectionExpressionProcessor;
pub use hall_er::HadamardFdnHall;
pub use mic_array::{
    AirAbsorptionFilter, FractionalDelayLine, MicBusSample, SectionSpatialProcessor,
    compute_decca_center_delay_ms, compute_decca_center_distance, compute_earliest_reflection_ms,
    compute_outrigger_distances,
};
pub use params::{
    ExpressionControlFrame, MAX_ORCHESTRAL_SECTIONS, MAX_SAMPLE_RATE_HZ, MIN_SAMPLE_RATE_HZ,
    MicMixLevels, ORCHESTRAL_DENORMAL_THRESHOLD, OUTPUT_BOUND_LIMIT, SPEED_OF_SOUND_MPS,
    STAGE_MAX_X_METERS, STAGE_MAX_Y_METERS, STAGE_MIN_X_METERS, STAGE_MIN_Y_METERS,
    SectionStagePlacement, StageAcousticTelemetry, StageDspError, StagePolarPosition,
    flush_denormal_f32, linear_peak_to_db, sanitize_input_sample, sanitize_output_sample,
};
