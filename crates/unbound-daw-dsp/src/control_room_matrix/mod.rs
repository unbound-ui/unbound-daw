pub mod band_solo;
pub mod channel_check;
pub mod cue_mixer;
pub mod k_meter;
pub mod processor;
pub mod smoother;

#[cfg(test)]
mod tests;

pub use band_solo::{
    BandSoloMode, LR4_CROSSOVER_HIGH_HZ, LR4_CROSSOVER_LOW_HZ, LR4_CROSSOVER_MID_HZ,
    Lr4BandSoloProcessor,
};
pub use channel_check::{ChannelCheckMode, ChannelCheckProcessor};
pub use cue_mixer::{
    CUE_BUS_COUNT, CueBusConfig, CueMixerProcessor, CueTalkbackConfig, DEFAULT_CUE_DUCK_DB,
    TALKBACK_ATTACK_MS, TALKBACK_RELEASE_MS,
};
pub use k_meter::{
    ControlRoomMeterSnapshot, K_METER_PEAK_FALLBACK_DB_PER_SEC, K_METER_PEAK_HOLD_SECS,
    K_METER_RMS_WINDOW_SECS, KScaleMode, KSystemMeter,
};
pub use processor::{
    ControlRoomBlockInput, ControlRoomBlockOutput, ControlRoomMatrixConfig,
    ControlRoomMatrixProcessor, ControlRoomSampleInput, ControlRoomSampleOutput,
    MONITOR_SLOT_COUNT, MonitorSlotConfig, MonitorSlotId, TalkbackMonitorConfig,
};
pub use smoother::{
    DEFAULT_RAMP_MS, DEFAULT_SMOOTHING_TAU_MS, ExpSmoother, GAIN_ZERO_FLOOR, RaisedCosineRamp,
};

pub const FTZ_THRESHOLD_F32: f32 = 1e-24;
pub const FTZ_THRESHOLD_F64: f64 = 1e-24;
pub const HARD_SAFETY_CEILING_DBFS: f32 = 18.0;
pub const HARD_SAFETY_CEILING_LINEAR: f32 = 7.943_282;
pub const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
pub const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;

#[inline]
pub fn sanitize_f32(value: f32) -> f32 {
    if !value.is_finite() || value.abs() < FTZ_THRESHOLD_F32 {
        0.0
    } else {
        value
    }
}

#[inline]
pub fn sanitize_f64(value: f64) -> f64 {
    if !value.is_finite() || value.abs() < FTZ_THRESHOLD_F64 {
        0.0
    } else {
        value
    }
}

#[inline]
pub fn safety_clamp_f32(value: f32) -> f32 {
    sanitize_f32(value).clamp(-HARD_SAFETY_CEILING_LINEAR, HARD_SAFETY_CEILING_LINEAR)
}

#[inline]
pub fn sanitize_sample_rate(sample_rate_hz: f64) -> f64 {
    if sample_rate_hz.is_finite() {
        sample_rate_hz.clamp(MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ)
    } else {
        48_000.0
    }
}

#[inline]
pub fn db_to_linear_f64(db: f64) -> f64 {
    if !db.is_finite() || db <= -100.0 {
        0.0
    } else {
        let linear = 10.0_f64.powf(db / 20.0);
        if linear < GAIN_ZERO_FLOOR {
            0.0
        } else {
            linear
        }
    }
}

#[inline]
pub fn linear_to_db_f64(linear: f64, floor_db: f64) -> f64 {
    if !linear.is_finite() || linear <= 1e-12 {
        floor_db
    } else {
        (20.0 * linear.log10()).max(floor_db)
    }
}
