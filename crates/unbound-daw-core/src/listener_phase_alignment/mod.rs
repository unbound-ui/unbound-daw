pub mod codec;
pub mod compensation;
pub mod phase_model;

#[cfg(test)]
mod tests;

use thiserror::Error;

pub use codec::{
    decode_state_json, encode_state_json, export_alignment_summary_table, read_state_extra,
    write_state_extra,
};
pub use compensation::{
    FilterShape, ListenerPhaseAlignmentState, PhaseCompensationBand, PhaseCompensationProfile,
    PhaseTargetCurve, build_default_compensation_profile, compute_effective_trim_db,
    compute_safe_preamp_db, compute_state_fingerprint, validate_alignment_state,
};
pub use phase_model::{
    AlignmentChannelReport, AlignmentSummary, ListenerPhasePlan, SpeakerAlignmentChannel,
    SpeakerRole, compute_comb_filter_notch_hz, compute_delay_samples, compute_phase_shift_deg,
    compute_speaker_delays_from_distance, default_stereo_alignment_plan, normalize_phase_deg,
    speed_of_sound_from_temperature_c, validate_phase_plan,
};

pub const LISTENER_PHASE_ALIGNMENT_EXTRA_KEY: &str = "listener_phase_alignment_v1";
pub const SCHEMA_VERSION: u32 = 1;
pub const MAX_SPEAKER_CHANNELS: usize = 16;
pub const MAX_COMPENSATION_PROFILES: usize = 16;
pub const MAX_COMPENSATION_BANDS: usize = 12;
pub const MAX_ALIGNMENT_DELAY_MS: f64 = 50.0;
pub const MAX_SPEAKER_DISTANCE_M: f64 = 20.0;
pub const MIN_SPEAKER_DISTANCE_M: f64 = 0.05;
pub const SPEED_OF_SOUND_MPS: f64 = 343.0;
pub const MIN_TEMPERATURE_C: f64 = -10.0;
pub const MAX_TEMPERATURE_C: f64 = 50.0;
pub const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
pub const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
pub const MAX_SAFE_PREAMP_CUT_DB: f64 = -24.0;
pub const MAX_BAND_BOOST_DB: f64 = 12.0;
pub const MIN_BAND_GAIN_DB: f64 = -24.0;
pub const MIN_TRIM_DB: f64 = -24.0;
pub const MAX_TRIM_DB: f64 = 12.0;
pub const MIN_FILTER_HZ: f64 = 20.0;
pub const MAX_FILTER_HZ: f64 = 20_000.0;
pub const MIN_FILTER_Q: f64 = 0.1;
pub const MAX_FILTER_Q: f64 = 18.0;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum ListenerPhaseError {
    #[error("不支持的架构版本：{0}")]
    UnsupportedSchemaVersion(u32),
    #[error("扬声器声道数量超限：当前 {actual}，上限 {max}")]
    TooManySpeakers { actual: usize, max: usize },
    #[error("补偿档案数量超限：当前 {actual}，上限 {max}")]
    TooManyProfiles { actual: usize, max: usize },
    #[error("补偿频段数量超限：当前 {actual}，上限 {max}")]
    TooManyBands { actual: usize, max: usize },
    #[error("声道列表不能为空")]
    EmptySpeakerList,
    #[error("声道索引重复：{0}")]
    DuplicateChannelIndex(u8),
    #[error("参考声道索引无效：{0}")]
    InvalidReferenceChannel(u8),
    #[error("扬声器距离超出有效范围：{0:.3} 米")]
    DistanceOutOfRange(f64),
    #[error("延时补偿超出有效范围：{0:.3} 毫秒")]
    DelayOutOfRange(f64),
    #[error("声速超出物理合理范围：{0:.2} 米/秒")]
    InvalidSpeedOfSound(f64),
    #[error("环境温度超出支持范围：{0:.1} 摄氏度")]
    InvalidTemperature(f64),
    #[error("采样率超出支持范围：{0} 赫兹")]
    InvalidSampleRate(u32),
    #[error("频率参数无效：{0:.2} 赫兹")]
    InvalidFrequency(f64),
    #[error("滤波器参数无效：频率 {freq_hz:.1} 赫兹，增益 {gain_db:.1} 分贝，Q 值 {q:.2}")]
    InvalidFilterParams { freq_hz: f64, gain_db: f64, q: f64 },
    #[error("声道电平修剪超出范围：{0:.2} 分贝")]
    InvalidTrimDb(f64),
    #[error("当前选中的补偿档案不存在：{0}")]
    MissingActiveProfile(String),
    #[error("补偿档案标识为空或重复：{0}")]
    InvalidProfileId(String),
    #[error("谐波阶数必须大于 0")]
    InvalidHarmonicOrder,
    #[error("存在非有限数值（NaN 或无穷大）")]
    NonFiniteValue,
    #[error("编解码失败：{0}")]
    CodecError(String),
}

pub fn canonicalize_f64(value: f64) -> Result<f64, ListenerPhaseError> {
    if !value.is_finite() {
        return Err(ListenerPhaseError::NonFiniteValue);
    }
    if value == 0.0 { Ok(0.0) } else { Ok(value) }
}

pub fn default_stereo_alignment_state(sample_rate_hz: u32) -> ListenerPhaseAlignmentState {
    let profile = build_default_compensation_profile(
        "studio_flat",
        "监听平坦参考",
        PhaseTargetCurve::StudioFlat,
    );
    ListenerPhaseAlignmentState {
        schema_version: SCHEMA_VERSION,
        active_profile_id: Some(profile.id.clone()),
        phase_plan: default_stereo_alignment_plan(sample_rate_hz),
        profiles: vec![profile],
        global_bypass: false,
    }
}

pub fn plan_listener_alignment(
    state: &mut ListenerPhaseAlignmentState,
) -> Result<(AlignmentSummary, f64), ListenerPhaseError> {
    validate_alignment_state(state)?;
    let summary = compute_speaker_delays_from_distance(&mut state.phase_plan)?;
    let preamp_db = match &state.active_profile_id {
        Some(active_id) => {
            if let Some(profile) = state.profiles.iter().find(|p| p.id == *active_id) {
                compute_safe_preamp_db(profile)?
            } else {
                return Err(ListenerPhaseError::MissingActiveProfile(active_id.clone()));
            }
        }
        None => 0.0,
    };
    Ok((summary, preamp_db))
}
