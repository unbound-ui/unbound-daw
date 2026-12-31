use thiserror::Error;

pub const STC_SLOWNESS_BINS: usize = 48;
pub const VDL_TRACE_BINS: usize = 64;
pub const BOREHOLE_DENORMAL_FLOOR: f32 = 1.0e-20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MudPulseEncodingMode {
    PositivePulseManchester,
    NegativePulseManchester,
    ContinuousWaveBpsk,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MudPulseSonicDspConfig {
    pub sample_rate_hz: f32,
    pub mud_encoding: MudPulseEncodingMode,
    pub symbol_rate_baud: f32,
    pub mud_bandpass_low_hz: f32,
    pub mud_bandpass_high_hz: f32,
    pub pump_stroke_notch_hz: f32,
    pub cbl_gate_start_samples: usize,
    pub cbl_gate_len_samples: usize,
    pub free_pipe_ref_amplitude: f32,
    pub stc_min_slowness_us_m: f32,
    pub stc_max_slowness_us_m: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoreholeRtTelemetry {
    pub mud_symbol_energy: f32,
    pub mud_carrier_snr_db: f32,
    pub mud_frame_locked: bool,
    pub decoded_bit_count: u32,
    pub last_decoded_word: u16,
    pub cbl_first_arrival_mv: f32,
    pub cbl_estimated_bond_index: f32,
    pub stc_peak_slowness_us_m: f32,
    pub stc_peak_coherence: f32,
    pub stc_semblance_profile: [f32; STC_SLOWNESS_BINS],
    pub vdl_envelope_bins: [f32; VDL_TRACE_BINS],
    pub sanitized_sample_count: u32,
    pub processed_samples: u64,
}

impl Default for BoreholeRtTelemetry {
    fn default() -> Self {
        Self {
            mud_symbol_energy: 0.0,
            mud_carrier_snr_db: 0.0,
            mud_frame_locked: false,
            decoded_bit_count: 0,
            last_decoded_word: 0,
            cbl_first_arrival_mv: 0.0,
            cbl_estimated_bond_index: 0.0,
            stc_peak_slowness_us_m: 0.0,
            stc_peak_coherence: 0.0,
            stc_semblance_profile: [0.0; STC_SLOWNESS_BINS],
            vdl_envelope_bins: [0.0; VDL_TRACE_BINS],
            sanitized_sample_count: 0,
            processed_samples: 0,
        }
    }
}

#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub enum BoreholeDspError {
    #[error("采样率必须为有限正数且位于 1000 至 192000 赫兹之间")]
    InvalidSampleRate,
    #[error("泥浆脉冲符号速率或带通陷波频率参数非法")]
    InvalidMudDemodConfig,
    #[error("固井首波闸门或慢度扫描范围参数非法")]
    InvalidSonicGateConfig,
    #[error("泥浆压力与声波接收缓冲长度不一致或为空")]
    InvalidInputBuffer,
}

pub fn validate_config(config: &MudPulseSonicDspConfig) -> Result<(), BoreholeDspError> {
    if !config.sample_rate_hz.is_finite() || !(1_000.0..=192_000.0).contains(&config.sample_rate_hz)
    {
        return Err(BoreholeDspError::InvalidSampleRate);
    }
    let nyquist = config.sample_rate_hz * 0.5;
    if !config.symbol_rate_baud.is_finite()
        || !(0.25..=40.0).contains(&config.symbol_rate_baud)
        || !config.mud_bandpass_low_hz.is_finite()
        || !config.mud_bandpass_high_hz.is_finite()
        || config.mud_bandpass_low_hz <= 0.0
        || config.mud_bandpass_high_hz <= config.mud_bandpass_low_hz
        || config.mud_bandpass_high_hz >= nyquist
        || !config.pump_stroke_notch_hz.is_finite()
        || config.pump_stroke_notch_hz <= 0.0
        || config.pump_stroke_notch_hz >= nyquist
    {
        return Err(BoreholeDspError::InvalidMudDemodConfig);
    }
    if config.cbl_gate_len_samples == 0
        || !config.free_pipe_ref_amplitude.is_finite()
        || config.free_pipe_ref_amplitude <= 0.0
        || !config.stc_min_slowness_us_m.is_finite()
        || !config.stc_max_slowness_us_m.is_finite()
        || config.stc_min_slowness_us_m <= 100.0
        || config.stc_max_slowness_us_m <= config.stc_min_slowness_us_m
    {
        return Err(BoreholeDspError::InvalidSonicGateConfig);
    }
    Ok(())
}

#[inline]
pub fn sanitize_sample(sample: f32, sanitized_count: &mut u32) -> f32 {
    if !sample.is_finite() {
        *sanitized_count = sanitized_count.saturating_add(1);
        return 0.0;
    }
    if sample != 0.0 && sample.abs() < BOREHOLE_DENORMAL_FLOOR {
        *sanitized_count = sanitized_count.saturating_add(1);
        return 0.0;
    }
    sample
}
