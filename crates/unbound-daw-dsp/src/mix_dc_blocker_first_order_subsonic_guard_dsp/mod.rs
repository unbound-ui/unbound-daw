#![cfg_attr(not(test), no_std)]

use core::f64::consts::{LN_2, PI, TAU};
use core::fmt;

const MAX_CHANNELS: usize = 8;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_SUBSONIC_HZ: f64 = 5.0;
const MAX_NYQUIST_RATIO: f64 = 0.45;
const MAX_SMOOTHING_MS: f64 = 200.0;
const DENORMAL_FLOOR: f64 = 1.0e-20;
const DC_TRACKER_HZ: f64 = 2.0;
const MIN_POLE_R: f64 = 1.0e-6;
const MAX_POLE_R: f64 = 0.999_999;
const LOG10_E: f64 = 0.434_294_481_903_251_8;
const MIN_DB: f64 = -180.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DcBlockerError {
    InvalidSampleRate,
    InvalidCutoffHz,
    InvalidSubsonicHz,
    InvalidChannelCount,
    InvalidPoleCoefficient,
    InvalidSmoothingMs,
    BufferLengthMismatch,
    ChannelIndexOutOfRange,
}

impl DcBlockerError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且位于 8000 至 384000 Hz 之间",
            Self::InvalidCutoffHz => "直流阻断截止频率必须为有限正数且低于奈奎斯特频率的 0.45 倍",
            Self::InvalidSubsonicHz => {
                "次声波保护频率必须为有限正数且位于 5 Hz 至奈奎斯特频率的 0.45 倍之间"
            }
            Self::InvalidChannelCount => "声道数必须位于 1 至 8 之间",
            Self::InvalidPoleCoefficient => {
                "滤波器极点系数必须为有限数值且位于 0 至 1（不含端点）之间"
            }
            Self::InvalidSmoothingMs => "旁通平滑时间必须为有限非负数且不超过 200 ms",
            Self::BufferLengthMismatch => "输入与输出缓冲区长度不一致或不是声道数的整数倍",
            Self::ChannelIndexOutOfRange => "声道索引超出当前配置的声道范围",
        }
    }
}

impl fmt::Display for DcBlockerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DcBlockerGainMode {
    UnityAtNyquist,
    UnityDirect,
}

impl DcBlockerGainMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::UnityAtNyquist => "奈奎斯特单位增益归一化",
            Self::UnityDirect => "直接差分增益",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubsonicGuardMode {
    Off,
    GentleFirstOrder,
    TightSubsonic,
}

impl SubsonicGuardMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Off => "仅一阶直流阻断",
            Self::GentleFirstOrder => "双级一阶柔和次声波保护",
            Self::TightSubsonic => "双级一阶紧凑次声波保护",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BypassMode {
    Active,
    SoftBypass,
    HardBypass,
}

impl BypassMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Active => "启用",
            Self::SoftBypass => "平滑旁通",
            Self::HardBypass => "硬旁通",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DcBlockerPreset {
    MasteringTransparent,
    MixBusStandard,
    VinylRumbleGuard,
    LiveStageGuard,
}

impl DcBlockerPreset {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::MasteringTransparent => "母带透明直流阻断",
            Self::MixBusStandard => "混音总线标准保护",
            Self::VinylRumbleGuard => "黑胶低频隆隆声抑制",
            Self::LiveStageGuard => "现场舞台次声波防护",
        }
    }

    pub fn config(self, sample_rate_hz: f64, channels: usize) -> DcBlockerConfig {
        match self {
            Self::MasteringTransparent => DcBlockerConfig {
                sample_rate_hz,
                channels,
                cutoff_hz: 5.0,
                subsonic_hz: 15.0,
                gain_mode: DcBlockerGainMode::UnityAtNyquist,
                subsonic_mode: SubsonicGuardMode::Off,
                bypass_mode: BypassMode::Active,
                smoothing_ms: 8.0,
            },
            Self::MixBusStandard => DcBlockerConfig {
                sample_rate_hz,
                channels,
                cutoff_hz: 10.0,
                subsonic_hz: 20.0,
                gain_mode: DcBlockerGainMode::UnityAtNyquist,
                subsonic_mode: SubsonicGuardMode::GentleFirstOrder,
                bypass_mode: BypassMode::Active,
                smoothing_ms: 8.0,
            },
            Self::VinylRumbleGuard => DcBlockerConfig {
                sample_rate_hz,
                channels,
                cutoff_hz: 18.0,
                subsonic_hz: 28.0,
                gain_mode: DcBlockerGainMode::UnityAtNyquist,
                subsonic_mode: SubsonicGuardMode::TightSubsonic,
                bypass_mode: BypassMode::Active,
                smoothing_ms: 10.0,
            },
            Self::LiveStageGuard => DcBlockerConfig {
                sample_rate_hz,
                channels,
                cutoff_hz: 25.0,
                subsonic_hz: 40.0,
                gain_mode: DcBlockerGainMode::UnityAtNyquist,
                subsonic_mode: SubsonicGuardMode::TightSubsonic,
                bypass_mode: BypassMode::Active,
                smoothing_ms: 10.0,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DcBlockerConfig {
    pub sample_rate_hz: f64,
    pub channels: usize,
    pub cutoff_hz: f64,
    pub subsonic_hz: f64,
    pub gain_mode: DcBlockerGainMode,
    pub subsonic_mode: SubsonicGuardMode,
    pub bypass_mode: BypassMode,
    pub smoothing_ms: f64,
}

impl Default for DcBlockerConfig {
    fn default() -> Self {
        DcBlockerPreset::MixBusStandard.config(48_000.0, 2)
    }
}

impl DcBlockerConfig {
    pub fn validate(&self) -> Result<(), DcBlockerError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(DcBlockerError::InvalidSampleRate);
        }
        if self.channels == 0 || self.channels > MAX_CHANNELS {
            return Err(DcBlockerError::InvalidChannelCount);
        }
        let max_cutoff = self.sample_rate_hz * 0.5 * MAX_NYQUIST_RATIO;
        if !self.cutoff_hz.is_finite() || self.cutoff_hz <= 0.0 || self.cutoff_hz > max_cutoff {
            return Err(DcBlockerError::InvalidCutoffHz);
        }
        if self.subsonic_mode == SubsonicGuardMode::TightSubsonic
            && (!self.subsonic_hz.is_finite()
                || self.subsonic_hz < MIN_SUBSONIC_HZ
                || self.subsonic_hz > max_cutoff)
        {
            return Err(DcBlockerError::InvalidSubsonicHz);
        }
        if !self.smoothing_ms.is_finite()
            || self.smoothing_ms < 0.0
            || self.smoothing_ms > MAX_SMOOTHING_MS
        {
            return Err(DcBlockerError::InvalidSmoothingMs);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct FirstOrderStageState {
    x_prev: f64,
    y_prev: f64,
}

impl FirstOrderStageState {
    const fn zero() -> Self {
        Self {
            x_prev: 0.0,
            y_prev: 0.0,
        }
    }

    fn reset(&mut self) {
        self.x_prev = 0.0;
        self.y_prev = 0.0;
    }

    fn process(&mut self, input: f64, pole_r: f64, input_gain: f64) -> f64 {
        let output = input_gain * (input - self.x_prev) + pole_r * self.y_prev;
        let clean_x = flush_denormal(input);
        let clean_y = flush_denormal(output);
        self.x_prev = clean_x;
        self.y_prev = clean_y;
        clean_y
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct ChannelState {
    primary: FirstOrderStageState,
    subsonic: FirstOrderStageState,
    dc_estimate: f64,
}

impl ChannelState {
    const fn zero() -> Self {
        Self {
            primary: FirstOrderStageState::zero(),
            subsonic: FirstOrderStageState::zero(),
            dc_estimate: 0.0,
        }
    }

    fn reset(&mut self) {
        self.primary.reset();
        self.subsonic.reset();
        self.dc_estimate = 0.0;
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DcBlockerTelemetry {
    pub processed_frames: u64,
    pub non_finite_input_count: u64,
    pub active_pole_r: f64,
    pub subsonic_pole_r: f64,
    pub primary_gain: f64,
    pub subsonic_gain: f64,
    pub mix_gain: f64,
    pub peak_input_abs: f64,
    pub peak_output_abs: f64,
    pub peak_removed_dc_abs: f64,
    pub last_dc_estimate: f64,
}

#[derive(Debug, Clone)]
pub struct FirstOrderDcBlockerDsp {
    config: DcBlockerConfig,
    primary_pole_r: f64,
    subsonic_pole_r: f64,
    primary_gain: f64,
    subsonic_gain: f64,
    dc_tracker_coeff: f64,
    mix_gain: f64,
    mix_coeff: f64,
    channels: [ChannelState; MAX_CHANNELS],
    processed_frames: u64,
    non_finite_input_count: u64,
    peak_input_abs: f64,
    peak_output_abs: f64,
    peak_removed_dc_abs: f64,
    last_dc_estimate: f64,
}

impl FirstOrderDcBlockerDsp {
    pub fn new(config: DcBlockerConfig) -> Result<Self, DcBlockerError> {
        config.validate()?;
        let primary_pole_r = pole_from_cutoff(config.cutoff_hz, config.sample_rate_hz)?;
        let subsonic_pole_r = match config.subsonic_mode {
            SubsonicGuardMode::Off => 0.0,
            SubsonicGuardMode::GentleFirstOrder => primary_pole_r,
            SubsonicGuardMode::TightSubsonic => {
                pole_from_cutoff(config.subsonic_hz, config.sample_rate_hz)?
            }
        };
        let primary_gain = stage_gain(primary_pole_r, config.gain_mode);
        let subsonic_gain = if config.subsonic_mode == SubsonicGuardMode::Off {
            1.0
        } else {
            stage_gain(subsonic_pole_r, config.gain_mode)
        };
        let dc_tracker_coeff =
            1.0 - pole_from_cutoff_unchecked(DC_TRACKER_HZ, config.sample_rate_hz);
        let mix_coeff = smoothing_coeff(config.smoothing_ms, config.sample_rate_hz);
        let mix_gain = match config.bypass_mode {
            BypassMode::Active => 1.0,
            BypassMode::SoftBypass | BypassMode::HardBypass => 0.0,
        };
        Ok(Self {
            config,
            primary_pole_r,
            subsonic_pole_r,
            primary_gain,
            subsonic_gain,
            dc_tracker_coeff,
            mix_gain,
            mix_coeff,
            channels: [ChannelState::zero(); MAX_CHANNELS],
            processed_frames: 0,
            non_finite_input_count: 0,
            peak_input_abs: 0.0,
            peak_output_abs: 0.0,
            peak_removed_dc_abs: 0.0,
            last_dc_estimate: 0.0,
        })
    }

    pub fn from_preset(
        preset: DcBlockerPreset,
        sample_rate_hz: f64,
        channels: usize,
    ) -> Result<Self, DcBlockerError> {
        Self::new(preset.config(sample_rate_hz, channels))
    }

    pub fn config(&self) -> DcBlockerConfig {
        self.config
    }

    pub fn set_config(&mut self, config: DcBlockerConfig) -> Result<(), DcBlockerError> {
        config.validate()?;
        let primary_pole_r = pole_from_cutoff(config.cutoff_hz, config.sample_rate_hz)?;
        let subsonic_pole_r = match config.subsonic_mode {
            SubsonicGuardMode::Off => 0.0,
            SubsonicGuardMode::GentleFirstOrder => primary_pole_r,
            SubsonicGuardMode::TightSubsonic => {
                pole_from_cutoff(config.subsonic_hz, config.sample_rate_hz)?
            }
        };
        let primary_gain = stage_gain(primary_pole_r, config.gain_mode);
        let subsonic_gain = if config.subsonic_mode == SubsonicGuardMode::Off {
            1.0
        } else {
            stage_gain(subsonic_pole_r, config.gain_mode)
        };
        self.config = config;
        self.primary_pole_r = primary_pole_r;
        self.subsonic_pole_r = subsonic_pole_r;
        self.primary_gain = primary_gain;
        self.subsonic_gain = subsonic_gain;
        self.dc_tracker_coeff =
            1.0 - pole_from_cutoff_unchecked(DC_TRACKER_HZ, config.sample_rate_hz);
        self.mix_coeff = smoothing_coeff(config.smoothing_ms, config.sample_rate_hz);
        if config.bypass_mode == BypassMode::HardBypass {
            self.mix_gain = 0.0;
        }
        Ok(())
    }

    pub fn set_bypass_mode(&mut self, bypass_mode: BypassMode) {
        self.config.bypass_mode = bypass_mode;
        if bypass_mode == BypassMode::HardBypass {
            self.mix_gain = 0.0;
        }
    }

    pub fn set_pole_override(&mut self, pole_r: f64) -> Result<(), DcBlockerError> {
        if !pole_r.is_finite() || pole_r <= 0.0 || pole_r >= 1.0 {
            return Err(DcBlockerError::InvalidPoleCoefficient);
        }
        self.primary_pole_r = pole_r;
        self.primary_gain = stage_gain(pole_r, self.config.gain_mode);
        if self.config.subsonic_mode == SubsonicGuardMode::GentleFirstOrder {
            self.subsonic_pole_r = pole_r;
            self.subsonic_gain = stage_gain(pole_r, self.config.gain_mode);
        }
        Ok(())
    }

    pub fn reset(&mut self) {
        let mut ch = 0;
        while ch < MAX_CHANNELS {
            self.channels[ch].reset();
            ch += 1;
        }
        self.processed_frames = 0;
        self.non_finite_input_count = 0;
        self.peak_input_abs = 0.0;
        self.peak_output_abs = 0.0;
        self.peak_removed_dc_abs = 0.0;
        self.last_dc_estimate = 0.0;
        self.mix_gain = match self.config.bypass_mode {
            BypassMode::Active => 1.0,
            BypassMode::SoftBypass | BypassMode::HardBypass => 0.0,
        };
    }

    pub fn process_sample(&mut self, channel: usize, input: f64) -> Result<f64, DcBlockerError> {
        if channel >= self.config.channels {
            return Err(DcBlockerError::ChannelIndexOutOfRange);
        }
        let target_mix = match self.config.bypass_mode {
            BypassMode::Active => 1.0,
            BypassMode::SoftBypass | BypassMode::HardBypass => 0.0,
        };
        if self.config.bypass_mode == BypassMode::HardBypass {
            self.mix_gain = 0.0;
        } else {
            self.mix_gain =
                flush_denormal(self.mix_gain + self.mix_coeff * (target_mix - self.mix_gain));
        }
        let out = self.process_sample_unchecked(channel, input);
        self.processed_frames = self.processed_frames.saturating_add(1);
        Ok(out)
    }

    pub fn process_frame(&mut self, frame: &mut [f64]) -> Result<(), DcBlockerError> {
        if frame.len() != self.config.channels {
            return Err(DcBlockerError::BufferLengthMismatch);
        }
        self.advance_mix();
        let mut ch = 0;
        while ch < frame.len() {
            frame[ch] = self.process_sample_unchecked(ch, frame[ch]);
            ch += 1;
        }
        self.processed_frames = self.processed_frames.saturating_add(1);
        Ok(())
    }

    pub fn process_interleaved_block(
        &mut self,
        input: &[f64],
        output: &mut [f64],
    ) -> Result<usize, DcBlockerError> {
        let ch_count = self.config.channels;
        if input.len() != output.len() || input.len() % ch_count != 0 {
            return Err(DcBlockerError::BufferLengthMismatch);
        }
        let frames = input.len() / ch_count;
        let mut frame_idx = 0;
        while frame_idx < frames {
            self.advance_mix();
            let base = frame_idx * ch_count;
            let mut ch = 0;
            while ch < ch_count {
                output[base + ch] = self.process_sample_unchecked(ch, input[base + ch]);
                ch += 1;
            }
            frame_idx += 1;
        }
        self.processed_frames = self.processed_frames.saturating_add(frames as u64);
        Ok(frames)
    }

    pub fn channel_dc_estimate(&self, channel: usize) -> Result<f64, DcBlockerError> {
        if channel >= self.config.channels {
            return Err(DcBlockerError::ChannelIndexOutOfRange);
        }
        Ok(self.channels[channel].dc_estimate)
    }

    pub fn telemetry(&self) -> DcBlockerTelemetry {
        DcBlockerTelemetry {
            processed_frames: self.processed_frames,
            non_finite_input_count: self.non_finite_input_count,
            active_pole_r: self.primary_pole_r,
            subsonic_pole_r: self.subsonic_pole_r,
            primary_gain: self.primary_gain,
            subsonic_gain: self.subsonic_gain,
            mix_gain: self.mix_gain,
            peak_input_abs: self.peak_input_abs,
            peak_output_abs: self.peak_output_abs,
            peak_removed_dc_abs: self.peak_removed_dc_abs,
            last_dc_estimate: self.last_dc_estimate,
        }
    }

    pub fn magnitude_db_at(&self, freq_hz: f64) -> f64 {
        if !freq_hz.is_finite() || freq_hz <= 0.0 {
            return MIN_DB;
        }
        let omega = TAU * freq_hz / self.config.sample_rate_hz;
        let primary_mag = stage_magnitude(omega, self.primary_pole_r, self.primary_gain);
        let total_mag = if self.config.subsonic_mode == SubsonicGuardMode::Off {
            primary_mag
        } else {
            primary_mag * stage_magnitude(omega, self.subsonic_pole_r, self.subsonic_gain)
        };
        lin_to_db(total_mag)
    }

    pub fn phase_shift_rad_at(&self, freq_hz: f64) -> f64 {
        if !freq_hz.is_finite() || freq_hz <= 0.0 {
            return PI * 0.5;
        }
        let omega = TAU * freq_hz / self.config.sample_rate_hz;
        let mut phase = stage_phase_rad(omega, self.primary_pole_r);
        if self.config.subsonic_mode != SubsonicGuardMode::Off {
            phase += stage_phase_rad(omega, self.subsonic_pole_r);
        }
        phase
    }

    fn advance_mix(&mut self) {
        let target_mix = match self.config.bypass_mode {
            BypassMode::Active => 1.0,
            BypassMode::SoftBypass | BypassMode::HardBypass => 0.0,
        };
        if self.config.bypass_mode == BypassMode::HardBypass {
            self.mix_gain = 0.0;
        } else {
            self.mix_gain =
                flush_denormal(self.mix_gain + self.mix_coeff * (target_mix - self.mix_gain));
        }
    }

    fn process_sample_unchecked(&mut self, channel: usize, raw_input: f64) -> f64 {
        let x = if raw_input.is_finite() {
            raw_input
        } else {
            self.non_finite_input_count = self.non_finite_input_count.saturating_add(1);
            0.0
        };
        let in_abs = x.abs();
        if in_abs > self.peak_input_abs {
            self.peak_input_abs = in_abs;
        }
        let wet = {
            let state = &mut self.channels[channel];
            let s1 = state
                .primary
                .process(x, self.primary_pole_r, self.primary_gain);
            if self.config.subsonic_mode == SubsonicGuardMode::Off {
                s1
            } else {
                state
                    .subsonic
                    .process(s1, self.subsonic_pole_r, self.subsonic_gain)
            }
        };
        let safe_wet = if wet.is_finite() { wet } else { 0.0 };
        let out = if self.config.bypass_mode == BypassMode::HardBypass {
            x
        } else {
            x + self.mix_gain * (safe_wet - x)
        };
        let removed_dc = x - out;
        let state = &mut self.channels[channel];
        state.dc_estimate = flush_denormal(
            state.dc_estimate + self.dc_tracker_coeff * (removed_dc - state.dc_estimate),
        );
        self.last_dc_estimate = state.dc_estimate;
        let removed_abs = state.dc_estimate.abs();
        if removed_abs > self.peak_removed_dc_abs {
            self.peak_removed_dc_abs = removed_abs;
        }
        let out_abs = out.abs();
        if out_abs > self.peak_output_abs {
            self.peak_output_abs = out_abs;
        }
        out
    }
}

fn pole_from_cutoff(cutoff_hz: f64, sample_rate_hz: f64) -> Result<f64, DcBlockerError> {
    let r = pole_from_cutoff_unchecked(cutoff_hz, sample_rate_hz);
    if !r.is_finite() || r <= 0.0 || r >= 1.0 {
        return Err(DcBlockerError::InvalidPoleCoefficient);
    }
    Ok(r)
}

fn pole_from_cutoff_unchecked(cutoff_hz: f64, sample_rate_hz: f64) -> f64 {
    let exponent = -TAU * cutoff_hz / sample_rate_hz;
    clamp_f64(approx_exp(exponent), MIN_POLE_R, MAX_POLE_R)
}

fn stage_gain(pole_r: f64, mode: DcBlockerGainMode) -> f64 {
    match mode {
        DcBlockerGainMode::UnityAtNyquist => 0.5 * (1.0 + pole_r),
        DcBlockerGainMode::UnityDirect => 1.0,
    }
}

fn smoothing_coeff(smoothing_ms: f64, sample_rate_hz: f64) -> f64 {
    if smoothing_ms <= 0.0 {
        return 1.0;
    }
    let samples = smoothing_ms * 0.001 * sample_rate_hz;
    if samples <= 1.0 {
        1.0
    } else {
        clamp_f64(1.0 - approx_exp(-1.0 / samples), 1.0e-6, 1.0)
    }
}

fn stage_magnitude(omega: f64, pole_r: f64, gain: f64) -> f64 {
    let (sin_w, cos_w) = approx_sin_cos(omega);
    let num_re = 1.0 - cos_w;
    let num_im = sin_w;
    let den_re = 1.0 - pole_r * cos_w;
    let den_im = pole_r * sin_w;
    let num_sq = num_re * num_re + num_im * num_im;
    let den_sq = den_re * den_re + den_im * den_im;
    if den_sq <= DENORMAL_FLOOR {
        return 0.0;
    }
    gain * approx_sqrt(num_sq / den_sq)
}

fn stage_phase_rad(omega: f64, pole_r: f64) -> f64 {
    let (sin_w, cos_w) = approx_sin_cos(omega);
    let num_re = 1.0 - cos_w;
    let num_im = sin_w;
    let den_re = 1.0 - pole_r * cos_w;
    let den_im = pole_r * sin_w;
    let re = num_re * den_re + num_im * den_im;
    let im = num_im * den_re - num_re * den_im;
    approx_atan2(im, re)
}

fn lin_to_db(gain: f64) -> f64 {
    if !gain.is_finite() || gain <= 1.0e-9 {
        return MIN_DB;
    }
    let db = 20.0 * approx_ln(gain) * LOG10_E;
    if db < MIN_DB { MIN_DB } else { db }
}

fn flush_denormal(value: f64) -> f64 {
    if value.abs() < DENORMAL_FLOOR || !value.is_finite() {
        0.0
    } else {
        value
    }
}

fn clamp_f64(value: f64, min_val: f64, max_val: f64) -> f64 {
    if value < min_val {
        min_val
    } else if value > max_val {
        max_val
    } else {
        value
    }
}

fn approx_exp(x: f64) -> f64 {
    if x <= -700.0 {
        return 0.0;
    }
    if x >= 700.0 {
        return f64::INFINITY;
    }
    let k_f = (x / LN_2) + if x >= 0.0 { 0.5 } else { -0.5 };
    let k = k_f as i64;
    let r = x - (k as f64) * LN_2;
    let r2 = r * r;
    let poly = 1.0
        + r
        + r2 * 0.5
        + (r2 * r) * (1.0 / 6.0)
        + (r2 * r2) * (1.0 / 24.0)
        + (r2 * r2 * r) * (1.0 / 120.0)
        + (r2 * r2 * r2) * (1.0 / 720.0)
        + (r2 * r2 * r2 * r) * (1.0 / 5040.0);
    scale_pow2(poly, k)
}

fn scale_pow2(mut value: f64, exp2: i64) -> f64 {
    if exp2 == 0 {
        return value;
    }
    if exp2 > 0 {
        let mut remaining = exp2;
        while remaining >= 30 {
            value *= 1_073_741_824.0;
            remaining -= 30;
        }
        value *= (1_u64 << (remaining as u32)) as f64;
        value
    } else {
        let mut remaining = -exp2;
        while remaining >= 30 {
            value /= 1_073_741_824.0;
            remaining -= 30;
        }
        value /= (1_u64 << (remaining as u32)) as f64;
        value
    }
}

fn approx_sin_cos(angle: f64) -> (f64, f64) {
    let turns = (angle / TAU) + if angle >= 0.0 { 0.5 } else { -0.5 };
    let k = turns as i64;
    let x = angle - (k as f64) * TAU;
    let (adj_x, sign) = if x > PI * 0.5 {
        (PI - x, -1.0)
    } else if x < -PI * 0.5 {
        (-PI - x, -1.0)
    } else {
        (x, 1.0)
    };
    let x2 = adj_x * adj_x;
    let x3 = adj_x * x2;
    let x5 = x3 * x2;
    let x7 = x5 * x2;
    let x9 = x7 * x2;
    let x11 = x9 * x2;
    let sin_val =
        adj_x - x3 / 6.0 + x5 / 120.0 - x7 / 5_040.0 + x9 / 362_880.0 - x11 / 39_916_800.0;
    let x4 = x2 * x2;
    let x6 = x4 * x2;
    let x8 = x6 * x2;
    let x10 = x8 * x2;
    let cos_raw = 1.0 - x2 * 0.5 + x4 / 24.0 - x6 / 720.0 + x8 / 40_320.0 - x10 / 3_628_800.0;
    (sin_val, cos_raw * sign)
}

fn approx_sqrt(x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    let mut guess = f64::from_bits((x.to_bits() >> 1) + 0x1ff8_0000_0000_0000);
    let mut i = 0;
    while i < 6 {
        guess = 0.5 * (guess + x / guess);
        i += 1;
    }
    guess
}

fn approx_ln(x: f64) -> f64 {
    if x <= 0.0 {
        return f64::NEG_INFINITY;
    }
    let bits = x.to_bits();
    let exp = (((bits >> 52) & 0x7ff) as i64) - 1023;
    let mant_bits = (bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000;
    let mut m = f64::from_bits(mant_bits);
    let mut e = exp;
    if m > 1.414_213_562_373_095_1 {
        m *= 0.5;
        e += 1;
    }
    let u = (m - 1.0) / (m + 1.0);
    let u2 = u * u;
    let mut term = u;
    let mut sum = u;
    let mut n = 3;
    while n <= 15 {
        term *= u2;
        sum += term / (n as f64);
        n += 2;
    }
    (e as f64) * LN_2 + 2.0 * sum
}

fn approx_atan(z: f64) -> f64 {
    let abs_z = z.abs();
    let sign = if z < 0.0 { -1.0 } else { 1.0 };
    if abs_z > 1.0 {
        return sign * (PI * 0.5 - approx_atan(1.0 / abs_z));
    }
    let z2 = abs_z * abs_z;
    let poly = abs_z
        * (0.999_866_0
            - z2 * (0.330_299_5 - z2 * (0.180_141_0 - z2 * (0.085_133_0 - z2 * 0.020_835_1))));
    sign * poly
}

fn approx_atan2(y: f64, x: f64) -> f64 {
    if x > 0.0 {
        approx_atan(y / x)
    } else if x < 0.0 {
        if y >= 0.0 {
            approx_atan(y / x) + PI
        } else {
            approx_atan(y / x) - PI
        }
    } else if y > 0.0 {
        PI * 0.5
    } else if y < 0.0 {
        -PI * 0.5
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests;
