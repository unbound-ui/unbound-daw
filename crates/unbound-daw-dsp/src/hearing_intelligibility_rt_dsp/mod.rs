mod ducking;
mod notch;
mod processor;
mod sanitize;
mod wdrc;

#[cfg(test)]
mod tests;

pub use processor::{
    HEARING_RT_BAND_COUNT, HearingIntelligibilityRtProcessor, HearingRtDspError, HearingRtMode,
    HearingRtRuntimeParams, HearingRtTelemetry, RtAdDuckingParam, RtTinnitusNotchParam,
    RtWdrcBandParam,
};
pub use sanitize::{
    HEARING_RT_DENORMAL_FLOOR, HEARING_RT_SAFETY_CEILING, db_to_linear_clamped, linear_to_db_floor,
    sanitize_rt_sample,
};
