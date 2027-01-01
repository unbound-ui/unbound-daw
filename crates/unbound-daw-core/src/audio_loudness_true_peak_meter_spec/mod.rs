use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

const SILENCE_FLOOR_LINEAR: f64 = 1.0e-12;
const SILENCE_FLOOR_DB: f64 = -120.0;
const BS1770_OFFSET_DB: f64 = -0.691;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const OVERSAMPLE_FACTOR_4X: u32 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum LoudnessMeterError {
    InvalidSampleRate,
    InvalidWindowDuration,
    InvalidHopDuration,
    InvalidGateThreshold,
    InvalidPercentileRange,
    InvalidCalibrationValue,
    InvalidOversampleFactor,
    InvalidThresholdOrder,
    InvalidChannelCount,
    NonFiniteSample,
    EmptySignal,
    InsufficientBlocks,
    AllBlocksSilent,
}

impl LoudnessMeterError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须在 8000 至 384000 赫兹范围内",
            Self::InvalidWindowDuration => "积分窗口时长必须为有限正数且短期窗口不小于瞬时窗口",
            Self::InvalidHopDuration => "步进间隔必须大于零且不超过瞬时窗口时长",
            Self::InvalidGateThreshold => "门控阈值必须为有限数值且绝对门限在 -120 至 0 之间",
            Self::InvalidPercentileRange => "响度范围分位点必须在 0 至 100 之间且低分位小于高分位",
            Self::InvalidCalibrationValue => "表头校准参考电平、偏置或余量参数必须为有限合法数值",
            Self::InvalidOversampleFactor => "真峰值过采样倍率必须固定为 4",
            Self::InvalidThresholdOrder => "真峰值告警阈值必须为有限值且预警余量不小于零",
            Self::InvalidChannelCount => "声道数量与声道布局权重定义不一致或为空",
            Self::NonFiniteSample => "输入音频采样包含非有限数值",
            Self::EmptySignal => "输入音频采样缓冲区不能为空",
            Self::InsufficientBlocks => "有效测量块数量不足以完成响度积分或范围统计",
            Self::AllBlocksSilent => "所有测量块均低于绝对门控阈值，无法计算积分响度或范围",
        }
    }
}

impl fmt::Display for LoudnessMeterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl Error for LoudnessMeterError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum BroadcastStandard {
    EbuR128,
    AtscA85,
    ItuBs1770,
    StreamingMusic,
    PodcastStereo,
    Custom,
}

impl BroadcastStandard {
    pub fn name_zh(self) -> &'static str {
        match self {
            Self::EbuR128 => "EBU R128 广播标准",
            Self::AtscA85 => "ATSC A/85 北美广播标准",
            Self::ItuBs1770 => "ITU-R BS.1770 基准标准",
            Self::StreamingMusic => "流媒体音乐响度标准",
            Self::PodcastStereo => "立体声播客标准",
            Self::Custom => "自定义广播标准",
        }
    }

    pub fn default_target(self) -> BroadcastTarget {
        match self {
            Self::EbuR128 => BroadcastTarget {
                standard: self,
                target_lufs: -23.0,
                tolerance_lu: 1.0,
                max_true_peak_dbtp: -1.0,
                max_lra_lu: 20.0,
                warning_margin_db: 1.0,
                absolute_gate_lufs: -70.0,
                relative_gate_lu: -10.0,
                lra_relative_gate_lu: -20.0,
            },
            Self::AtscA85 => BroadcastTarget {
                standard: self,
                target_lufs: -24.0,
                tolerance_lu: 2.0,
                max_true_peak_dbtp: -2.0,
                max_lra_lu: 18.0,
                warning_margin_db: 1.0,
                absolute_gate_lufs: -70.0,
                relative_gate_lu: -8.0,
                lra_relative_gate_lu: -20.0,
            },
            Self::ItuBs1770 => BroadcastTarget {
                standard: self,
                target_lufs: -23.0,
                tolerance_lu: 1.5,
                max_true_peak_dbtp: -1.0,
                max_lra_lu: 24.0,
                warning_margin_db: 1.5,
                absolute_gate_lufs: -70.0,
                relative_gate_lu: -10.0,
                lra_relative_gate_lu: -20.0,
            },
            Self::StreamingMusic => BroadcastTarget {
                standard: self,
                target_lufs: -14.0,
                tolerance_lu: 1.0,
                max_true_peak_dbtp: -1.0,
                max_lra_lu: 16.0,
                warning_margin_db: 0.5,
                absolute_gate_lufs: -70.0,
                relative_gate_lu: -10.0,
                lra_relative_gate_lu: -20.0,
            },
            Self::PodcastStereo => BroadcastTarget {
                standard: self,
                target_lufs: -16.0,
                tolerance_lu: 1.0,
                max_true_peak_dbtp: -1.5,
                max_lra_lu: 12.0,
                warning_margin_db: 0.5,
                absolute_gate_lufs: -70.0,
                relative_gate_lu: -10.0,
                lra_relative_gate_lu: -20.0,
            },
            Self::Custom => BroadcastTarget {
                standard: self,
                target_lufs: -23.0,
                tolerance_lu: 1.0,
                max_true_peak_dbtp: -1.0,
                max_lra_lu: 18.0,
                warning_margin_db: 1.0,
                absolute_gate_lufs: -70.0,
                relative_gate_lu: -10.0,
                lra_relative_gate_lu: -20.0,
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BroadcastTarget {
    pub standard: BroadcastStandard,
    pub target_lufs: f64,
    pub tolerance_lu: f64,
    pub max_true_peak_dbtp: f64,
    pub max_lra_lu: f64,
    pub warning_margin_db: f64,
    pub absolute_gate_lufs: f64,
    pub relative_gate_lu: f64,
    pub lra_relative_gate_lu: f64,
}

impl BroadcastTarget {
    pub fn validate(&self) -> Result<(), LoudnessMeterError> {
        if !self.target_lufs.is_finite()
            || !self.tolerance_lu.is_finite()
            || self.tolerance_lu < 0.0
            || !self.max_lra_lu.is_finite()
            || self.max_lra_lu <= 0.0
        {
            return Err(LoudnessMeterError::InvalidCalibrationValue);
        }
        if !self.max_true_peak_dbtp.is_finite()
            || !self.warning_margin_db.is_finite()
            || self.warning_margin_db < 0.0
        {
            return Err(LoudnessMeterError::InvalidThresholdOrder);
        }
        if !self.absolute_gate_lufs.is_finite()
            || self.absolute_gate_lufs < SILENCE_FLOOR_DB
            || self.absolute_gate_lufs > 0.0
            || !self.relative_gate_lu.is_finite()
            || self.relative_gate_lu > 0.0
            || !self.lra_relative_gate_lu.is_finite()
            || self.lra_relative_gate_lu > 0.0
        {
            return Err(LoudnessMeterError::InvalidGateThreshold);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChannelLayout {
    Mono,
    Stereo,
    Surround51,
}

impl ChannelLayout {
    pub fn weights(self) -> Vec<ChannelWeight> {
        match self {
            Self::Mono => vec![ChannelWeight {
                label: "C",
                gain: 1.0,
            }],
            Self::Stereo => vec![
                ChannelWeight {
                    label: "L",
                    gain: 1.0,
                },
                ChannelWeight {
                    label: "R",
                    gain: 1.0,
                },
            ],
            Self::Surround51 => vec![
                ChannelWeight {
                    label: "L",
                    gain: 1.0,
                },
                ChannelWeight {
                    label: "R",
                    gain: 1.0,
                },
                ChannelWeight {
                    label: "C",
                    gain: 1.0,
                },
                ChannelWeight {
                    label: "LFE",
                    gain: 0.0,
                },
                ChannelWeight {
                    label: "Ls",
                    gain: 1.412_537_544_6,
                },
                ChannelWeight {
                    label: "Rs",
                    gain: 1.412_537_544_6,
                },
            ],
        }
    }

    pub fn channel_count(self) -> usize {
        self.weights().len()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChannelWeight {
    pub label: &'static str,
    pub gain: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CalibrationProfile {
    pub reference_level_dbfs: f64,
    pub meter_offset_db: f64,
    pub headroom_margin_db: f64,
    pub oversample_factor: u32,
}

impl CalibrationProfile {
    pub fn default_broadcast() -> Self {
        Self {
            reference_level_dbfs: -18.0,
            meter_offset_db: 0.0,
            headroom_margin_db: 1.0,
            oversample_factor: OVERSAMPLE_FACTOR_4X,
        }
    }

    pub fn validate(&self) -> Result<(), LoudnessMeterError> {
        if !self.reference_level_dbfs.is_finite()
            || !self.meter_offset_db.is_finite()
            || !self.headroom_margin_db.is_finite()
            || self.headroom_margin_db < 0.0
            || self.reference_level_dbfs > 0.0
            || self.reference_level_dbfs < -60.0
        {
            return Err(LoudnessMeterError::InvalidCalibrationValue);
        }
        if self.oversample_factor != OVERSAMPLE_FACTOR_4X {
            return Err(LoudnessMeterError::InvalidOversampleFactor);
        }
        Ok(())
    }

    pub fn apply_offset(&self, measured_lufs: f64) -> f64 {
        measured_lufs + self.meter_offset_db
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IntegrationWindowConfig {
    pub sample_rate_hz: u32,
    pub momentary_window_ms: f64,
    pub short_term_window_ms: f64,
    pub hop_ms: f64,
    pub absolute_gate_lufs: f64,
    pub relative_gate_lu: f64,
    pub lra_low_percentile: f64,
    pub lra_high_percentile: f64,
    pub lra_relative_gate_lu: f64,
}

impl IntegrationWindowConfig {
    pub fn bs1770_default(sample_rate_hz: u32) -> Self {
        Self {
            sample_rate_hz,
            momentary_window_ms: 400.0,
            short_term_window_ms: 3_000.0,
            hop_ms: 100.0,
            absolute_gate_lufs: -70.0,
            relative_gate_lu: -10.0,
            lra_low_percentile: 10.0,
            lra_high_percentile: 95.0,
            lra_relative_gate_lu: -20.0,
        }
    }

    pub fn validate(&self) -> Result<(), LoudnessMeterError> {
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(LoudnessMeterError::InvalidSampleRate);
        }
        if !self.momentary_window_ms.is_finite()
            || !self.short_term_window_ms.is_finite()
            || self.momentary_window_ms <= 0.0
            || self.short_term_window_ms < self.momentary_window_ms
        {
            return Err(LoudnessMeterError::InvalidWindowDuration);
        }
        if !self.hop_ms.is_finite() || self.hop_ms <= 0.0 || self.hop_ms > self.momentary_window_ms
        {
            return Err(LoudnessMeterError::InvalidHopDuration);
        }
        if !self.absolute_gate_lufs.is_finite()
            || self.absolute_gate_lufs < SILENCE_FLOOR_DB
            || self.absolute_gate_lufs > 0.0
            || !self.relative_gate_lu.is_finite()
            || self.relative_gate_lu > 0.0
            || !self.lra_relative_gate_lu.is_finite()
            || self.lra_relative_gate_lu > 0.0
        {
            return Err(LoudnessMeterError::InvalidGateThreshold);
        }
        if !self.lra_low_percentile.is_finite()
            || !self.lra_high_percentile.is_finite()
            || self.lra_low_percentile < 0.0
            || self.lra_high_percentile > 100.0
            || self.lra_low_percentile >= self.lra_high_percentile
        {
            return Err(LoudnessMeterError::InvalidPercentileRange);
        }
        Ok(())
    }

    pub fn momentary_samples(&self) -> Result<usize, LoudnessMeterError> {
        self.validate()?;
        Ok(((self.sample_rate_hz as f64) * self.momentary_window_ms / 1_000.0).round() as usize)
    }

    pub fn short_term_samples(&self) -> Result<usize, LoudnessMeterError> {
        self.validate()?;
        Ok(((self.sample_rate_hz as f64) * self.short_term_window_ms / 1_000.0).round() as usize)
    }

    pub fn hop_samples(&self) -> Result<usize, LoudnessMeterError> {
        self.validate()?;
        Ok(((self.sample_rate_hz as f64) * self.hop_ms / 1_000.0)
            .round()
            .max(1.0) as usize)
    }

    pub fn overlap_ratio(&self) -> Result<f64, LoudnessMeterError> {
        self.validate()?;
        Ok(1.0 - (self.hop_ms / self.momentary_window_ms))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum TruePeakAlarmLevel {
    Normal,
    Warning,
    Critical,
}

impl TruePeakAlarmLevel {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Normal => "正常",
            Self::Warning => "预警",
            Self::Critical => "超限告警",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TruePeakConfig {
    pub oversample_factor: u32,
    pub ceiling_dbtp: f64,
    pub warning_margin_db: f64,
}

impl TruePeakConfig {
    pub fn new(ceiling_dbtp: f64, warning_margin_db: f64) -> Self {
        Self {
            oversample_factor: OVERSAMPLE_FACTOR_4X,
            ceiling_dbtp,
            warning_margin_db,
        }
    }

    pub fn validate(&self) -> Result<(), LoudnessMeterError> {
        if self.oversample_factor != OVERSAMPLE_FACTOR_4X {
            return Err(LoudnessMeterError::InvalidOversampleFactor);
        }
        if !self.ceiling_dbtp.is_finite()
            || !self.warning_margin_db.is_finite()
            || self.warning_margin_db < 0.0
        {
            return Err(LoudnessMeterError::InvalidThresholdOrder);
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TruePeakReport {
    pub sample_peak_linear: f64,
    pub sample_peak_dbfs: f64,
    pub true_peak_linear: f64,
    pub true_peak_dbtp: f64,
    pub inter_sample_gain_db: f64,
    pub warning_count: usize,
    pub critical_count: usize,
    pub alarm_level: TruePeakAlarmLevel,
    pub oversample_factor: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct IntegratedLoudnessReport {
    pub integrated_lufs: f64,
    pub momentary_max_lufs: f64,
    pub short_term_max_lufs: f64,
    pub total_blocks: usize,
    pub absolute_gated_blocks: usize,
    pub relative_gated_blocks: usize,
    pub relative_threshold_lufs: f64,
    pub short_term_values_lufs: Vec<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LraReport {
    pub lra_lu: f64,
    pub low_percentile_lufs: f64,
    pub high_percentile_lufs: f64,
    pub low_percentile: f64,
    pub high_percentile: f64,
    pub relative_threshold_lufs: f64,
    pub accepted_block_count: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ComplianceReport {
    pub standard: BroadcastStandard,
    pub is_compliant: bool,
    pub integrated_pass: bool,
    pub true_peak_pass: bool,
    pub lra_pass: bool,
    pub integrated_deviation_lu: f64,
    pub true_peak_margin_db: f64,
    pub lra_margin_lu: f64,
    pub alarm_level: TruePeakAlarmLevel,
    pub checks: BTreeMap<&'static str, bool>,
    pub findings_zh: Vec<String>,
    pub checksum_fnv1a64: u64,
}

pub fn linear_to_db(value: f64) -> f64 {
    if !value.is_finite() || value <= SILENCE_FLOOR_LINEAR {
        return SILENCE_FLOOR_DB;
    }
    20.0 * value.abs().log10()
}

pub fn energy_to_lufs(mean_square: f64) -> f64 {
    if !mean_square.is_finite() || mean_square <= SILENCE_FLOOR_LINEAR * SILENCE_FLOOR_LINEAR {
        return SILENCE_FLOOR_DB;
    }
    BS1770_OFFSET_DB + 10.0 * mean_square.log10()
}

pub fn lufs_to_energy(lufs: f64) -> f64 {
    if !lufs.is_finite() || lufs <= SILENCE_FLOOR_DB {
        return 0.0;
    }
    10.0_f64.powf((lufs - BS1770_OFFSET_DB) / 10.0)
}

fn cubic_catmull_rom(y0: f64, y1: f64, y2: f64, y3: f64, t: f64) -> f64 {
    let t2 = t * t;
    let t3 = t2 * t;
    0.5 * ((2.0 * y1)
        + (-y0 + y2) * t
        + (2.0 * y0 - 5.0 * y1 + 4.0 * y2 - y3) * t2
        + (-y0 + 3.0 * y1 - 3.0 * y2 + y3) * t3)
}

pub fn measure_true_peak_4x(
    samples: &[f64],
    config: &TruePeakConfig,
) -> Result<TruePeakReport, LoudnessMeterError> {
    config.validate()?;
    if samples.is_empty() {
        return Err(LoudnessMeterError::EmptySignal);
    }
    for &sample in samples {
        if !sample.is_finite() {
            return Err(LoudnessMeterError::NonFiniteSample);
        }
    }

    let warning_threshold_db = config.ceiling_dbtp - config.warning_margin_db;
    let mut sample_peak_linear = 0.0_f64;
    let mut true_peak_linear = 0.0_f64;
    let mut warning_count = 0_usize;
    let mut critical_count = 0_usize;

    for (idx, &sample) in samples.iter().enumerate() {
        let abs_val = sample.abs();
        if abs_val > sample_peak_linear {
            sample_peak_linear = abs_val;
        }
        if abs_val > true_peak_linear {
            true_peak_linear = abs_val;
        }

        let db = linear_to_db(abs_val);
        if db > config.ceiling_dbtp {
            critical_count += 1;
        } else if db >= warning_threshold_db {
            warning_count += 1;
        }

        if idx + 1 < samples.len() {
            let y0 = if idx > 0 {
                samples[idx - 1]
            } else {
                samples[0]
            };
            let y1 = sample;
            let y2 = samples[idx + 1];
            let y3 = if idx + 2 < samples.len() {
                samples[idx + 2]
            } else {
                samples[samples.len() - 1]
            };

            for sub in 1..OVERSAMPLE_FACTOR_4X {
                let t = (sub as f64) / (OVERSAMPLE_FACTOR_4X as f64);
                let interp = cubic_catmull_rom(y0, y1, y2, y3, t).abs();
                if interp > true_peak_linear {
                    true_peak_linear = interp;
                }
                let interp_db = linear_to_db(interp);
                if interp_db > config.ceiling_dbtp {
                    critical_count += 1;
                } else if interp_db >= warning_threshold_db {
                    warning_count += 1;
                }
            }
        }
    }

    let sample_peak_dbfs = linear_to_db(sample_peak_linear);
    let true_peak_dbtp = linear_to_db(true_peak_linear);
    let inter_sample_gain_db = (true_peak_dbtp - sample_peak_dbfs).max(0.0);
    let alarm_level = if critical_count > 0 || true_peak_dbtp > config.ceiling_dbtp {
        TruePeakAlarmLevel::Critical
    } else if warning_count > 0 || true_peak_dbtp >= warning_threshold_db {
        TruePeakAlarmLevel::Warning
    } else {
        TruePeakAlarmLevel::Normal
    };

    Ok(TruePeakReport {
        sample_peak_linear,
        sample_peak_dbfs,
        true_peak_linear,
        true_peak_dbtp,
        inter_sample_gain_db,
        warning_count,
        critical_count,
        alarm_level,
        oversample_factor: config.oversample_factor,
    })
}

pub fn compute_integrated_loudness(
    channels: &[&[f64]],
    layout: ChannelLayout,
    config: &IntegrationWindowConfig,
) -> Result<IntegratedLoudnessReport, LoudnessMeterError> {
    config.validate()?;
    let weights = layout.weights();
    if channels.is_empty() || channels.len() != weights.len() {
        return Err(LoudnessMeterError::InvalidChannelCount);
    }
    let total_samples = channels[0].len();
    if total_samples == 0 {
        return Err(LoudnessMeterError::EmptySignal);
    }
    for ch in channels {
        if ch.len() != total_samples {
            return Err(LoudnessMeterError::InvalidChannelCount);
        }
        for &sample in *ch {
            if !sample.is_finite() {
                return Err(LoudnessMeterError::NonFiniteSample);
            }
        }
    }

    let momentary_len = config.momentary_samples()?;
    let short_term_len = config.short_term_samples()?;
    let hop_len = config.hop_samples()?;
    if total_samples < momentary_len {
        return Err(LoudnessMeterError::InsufficientBlocks);
    }

    let mut frame_weighted_sq = Vec::with_capacity(total_samples);
    for i in 0..total_samples {
        let mut sum = 0.0_f64;
        for (ch, w) in channels.iter().zip(weights.iter()) {
            let s = ch[i];
            sum += w.gain * s * s;
        }
        frame_weighted_sq.push(sum);
    }

    let mut prefix = Vec::with_capacity(total_samples + 1);
    prefix.push(0.0_f64);
    for &val in &frame_weighted_sq {
        let last = prefix[prefix.len() - 1];
        prefix.push(last + val);
    }

    let mut momentary_energies = Vec::new();
    let mut start = 0_usize;
    while start + momentary_len <= total_samples {
        let sum = prefix[start + momentary_len] - prefix[start];
        momentary_energies.push(sum / (momentary_len as f64));
        start += hop_len;
    }

    let mut short_term_values_lufs = Vec::new();
    if total_samples >= short_term_len {
        let mut st_start = 0_usize;
        while st_start + short_term_len <= total_samples {
            let sum = prefix[st_start + short_term_len] - prefix[st_start];
            short_term_values_lufs.push(energy_to_lufs(sum / (short_term_len as f64)));
            st_start += hop_len;
        }
    }

    let total_blocks = momentary_energies.len();
    if total_blocks == 0 {
        return Err(LoudnessMeterError::InsufficientBlocks);
    }

    let mut momentary_max_lufs = SILENCE_FLOOR_DB;
    let mut abs_gated = Vec::new();
    for &energy in &momentary_energies {
        let lufs = energy_to_lufs(energy);
        if lufs > momentary_max_lufs {
            momentary_max_lufs = lufs;
        }
        if lufs > config.absolute_gate_lufs {
            abs_gated.push(energy);
        }
    }

    if abs_gated.is_empty() {
        return Err(LoudnessMeterError::AllBlocksSilent);
    }

    let abs_mean = abs_gated.iter().sum::<f64>() / (abs_gated.len() as f64);
    let relative_threshold_lufs = energy_to_lufs(abs_mean) + config.relative_gate_lu;

    let mut rel_gated = Vec::new();
    for &energy in &abs_gated {
        if energy_to_lufs(energy) > relative_threshold_lufs {
            rel_gated.push(energy);
        }
    }

    if rel_gated.is_empty() {
        return Err(LoudnessMeterError::AllBlocksSilent);
    }

    let rel_mean = rel_gated.iter().sum::<f64>() / (rel_gated.len() as f64);
    let integrated_lufs = energy_to_lufs(rel_mean);
    let short_term_max_lufs = short_term_values_lufs
        .iter()
        .copied()
        .fold(SILENCE_FLOOR_DB, f64::max);

    Ok(IntegratedLoudnessReport {
        integrated_lufs,
        momentary_max_lufs,
        short_term_max_lufs,
        total_blocks,
        absolute_gated_blocks: abs_gated.len(),
        relative_gated_blocks: rel_gated.len(),
        relative_threshold_lufs,
        short_term_values_lufs,
    })
}

fn interpolate_percentile(sorted: &[f64], percentile: f64) -> f64 {
    if sorted.len() == 1 {
        return sorted[0];
    }
    let rank = (percentile / 100.0) * ((sorted.len() - 1) as f64);
    let low_idx = rank.floor() as usize;
    let high_idx = rank.ceil() as usize;
    let frac = rank - (low_idx as f64);
    sorted[low_idx] + (sorted[high_idx] - sorted[low_idx]) * frac
}

pub fn compute_lra(
    short_term_values_lufs: &[f64],
    config: &IntegrationWindowConfig,
) -> Result<LraReport, LoudnessMeterError> {
    config.validate()?;
    if short_term_values_lufs.is_empty() {
        return Err(LoudnessMeterError::InsufficientBlocks);
    }
    for &val in short_term_values_lufs {
        if !val.is_finite() {
            return Err(LoudnessMeterError::NonFiniteSample);
        }
    }

    let mut abs_accepted = Vec::new();
    for &val in short_term_values_lufs {
        if val > config.absolute_gate_lufs {
            abs_accepted.push(val);
        }
    }
    if abs_accepted.is_empty() {
        return Err(LoudnessMeterError::AllBlocksSilent);
    }

    let mean_energy =
        abs_accepted.iter().map(|&v| lufs_to_energy(v)).sum::<f64>() / (abs_accepted.len() as f64);
    let relative_threshold_lufs = energy_to_lufs(mean_energy) + config.lra_relative_gate_lu;

    let mut rel_accepted = Vec::new();
    for &val in &abs_accepted {
        if val > relative_threshold_lufs {
            rel_accepted.push(val);
        }
    }
    if rel_accepted.len() < 2 {
        return Err(LoudnessMeterError::InsufficientBlocks);
    }

    rel_accepted.sort_by(f64::total_cmp);
    let low_percentile_lufs = interpolate_percentile(&rel_accepted, config.lra_low_percentile);
    let high_percentile_lufs = interpolate_percentile(&rel_accepted, config.lra_high_percentile);
    let lra_lu = (high_percentile_lufs - low_percentile_lufs).max(0.0);

    Ok(LraReport {
        lra_lu,
        low_percentile_lufs,
        high_percentile_lufs,
        low_percentile: config.lra_low_percentile,
        high_percentile: config.lra_high_percentile,
        relative_threshold_lufs,
        accepted_block_count: rel_accepted.len(),
    })
}

pub fn compute_fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

pub fn evaluate_broadcast_compliance(
    target: &BroadcastTarget,
    calibration: &CalibrationProfile,
    integrated_lufs: f64,
    true_peak_report: &TruePeakReport,
    lra_report: &LraReport,
) -> Result<ComplianceReport, LoudnessMeterError> {
    target.validate()?;
    calibration.validate()?;
    if !integrated_lufs.is_finite()
        || !true_peak_report.true_peak_dbtp.is_finite()
        || !lra_report.lra_lu.is_finite()
    {
        return Err(LoudnessMeterError::NonFiniteSample);
    }

    let calibrated_lufs = calibration.apply_offset(integrated_lufs);
    let integrated_deviation_lu = calibrated_lufs - target.target_lufs;
    let integrated_pass = integrated_deviation_lu.abs() <= target.tolerance_lu;
    let true_peak_margin_db = target.max_true_peak_dbtp - true_peak_report.true_peak_dbtp;
    let true_peak_pass = true_peak_report.true_peak_dbtp <= target.max_true_peak_dbtp;
    let lra_margin_lu = target.max_lra_lu - lra_report.lra_lu;
    let lra_pass = lra_report.lra_lu <= target.max_lra_lu;
    let is_compliant = integrated_pass && true_peak_pass && lra_pass;

    let mut checks = BTreeMap::new();
    checks.insert("积分响度合规", integrated_pass);
    checks.insert("真峰值合规", true_peak_pass);
    checks.insert("响度范围合规", lra_pass);

    let mut findings_zh = Vec::new();
    if integrated_pass {
        findings_zh.push(format!(
            "积分响度 {:.2} LUFS 满足 {} 目标 {:.2} ± {:.2} LU",
            calibrated_lufs,
            target.standard.name_zh(),
            target.target_lufs,
            target.tolerance_lu
        ));
    } else {
        findings_zh.push(format!(
            "积分响度 {:.2} LUFS 偏离 {} 目标 {:.2} LU 达 {:.2} LU",
            calibrated_lufs,
            target.standard.name_zh(),
            target.target_lufs,
            integrated_deviation_lu
        ));
    }

    if true_peak_pass {
        findings_zh.push(format!(
            "真峰值 {:.2} dBTP 满足上限 {:.2} dBTP（余量 {:.2} dB）",
            true_peak_report.true_peak_dbtp, target.max_true_peak_dbtp, true_peak_margin_db
        ));
    } else {
        findings_zh.push(format!(
            "真峰值 {:.2} dBTP 超出上限 {:.2} dBTP（状态：{}）",
            true_peak_report.true_peak_dbtp,
            target.max_true_peak_dbtp,
            true_peak_report.alarm_level.label_zh()
        ));
    }

    if lra_pass {
        findings_zh.push(format!(
            "响度范围 {:.2} LU 满足上限 {:.2} LU（余量 {:.2} LU）",
            lra_report.lra_lu, target.max_lra_lu, lra_margin_lu
        ));
    } else {
        findings_zh.push(format!(
            "响度范围 {:.2} LU 超出上限 {:.2} LU",
            lra_report.lra_lu, target.max_lra_lu
        ));
    }

    let digest_payload = format!(
        "{}|{:.4}|{:.4}|{:.4}|{}|{}|{}",
        target.standard.name_zh(),
        calibrated_lufs,
        true_peak_report.true_peak_dbtp,
        lra_report.lra_lu,
        integrated_pass,
        true_peak_pass,
        lra_pass
    );
    let checksum_fnv1a64 = compute_fnv1a64(digest_payload.as_bytes());

    Ok(ComplianceReport {
        standard: target.standard,
        is_compliant,
        integrated_pass,
        true_peak_pass,
        lra_pass,
        integrated_deviation_lu,
        true_peak_margin_db,
        lra_margin_lu,
        alarm_level: true_peak_report.alarm_level,
        checks,
        findings_zh,
        checksum_fnv1a64,
    })
}

#[cfg(test)]
mod tests;
