use std::error::Error;
use std::fmt;

const K_WEIGHT_OFFSET_DB: f64 = -0.691;
const SURROUND_WEIGHT_LINEAR: f64 = 1.4125375446227544;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x100000001b3;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;

#[derive(Debug, Clone, PartialEq)]
pub enum R128GatingError {
    InvalidSampleRate {
        rate_hz: u32,
    },
    InvalidWindowMs {
        window_ms: u32,
    },
    InvalidHopMs {
        hop_ms: u32,
        momentary_window_ms: u32,
    },
    InvalidGateThreshold {
        value: f64,
    },
    InvalidPercentileRange {
        low: f64,
        high: f64,
    },
    InvalidProfile {
        reason_zh: String,
    },
    EmptyChannelLayout,
    InvalidChannelWeight {
        index: usize,
        weight: f64,
    },
    ChannelCountMismatch {
        expected: usize,
        actual: usize,
    },
    EmptyBlockSeries,
    InvalidEnergyValue {
        index: usize,
        energy: f64,
    },
    InvalidLoudnessValue {
        lufs: f64,
    },
    InvalidTruePeakValue {
        dbtp: f64,
    },
}

impl R128GatingError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidSampleRate { rate_hz } => {
                format!(
                    "采样率 {rate_hz} Hz 超出有效范围（{MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ} Hz）"
                )
            }
            Self::InvalidWindowMs { window_ms } => {
                format!("门控积分窗口时长 {window_ms} ms 必须大于 0")
            }
            Self::InvalidHopMs {
                hop_ms,
                momentary_window_ms,
            } => {
                format!(
                    "步进间隔 {hop_ms} ms 必须大于 0 且不大于瞬时窗口时长 {momentary_window_ms} ms"
                )
            }
            Self::InvalidGateThreshold { value } => {
                format!("门控阈值 {value} 必须是有限实数")
            }
            Self::InvalidPercentileRange { low, high } => {
                format!(
                    "响度范围分位点无效（低分位 {low}，高分位 {high}），需满足 0.0 <= 低 < 高 <= 1.0"
                )
            }
            Self::InvalidProfile { reason_zh } => {
                format!("广播响度规范参数无效：{reason_zh}")
            }
            Self::EmptyChannelLayout => String::from("声道布局不能为空"),
            Self::InvalidChannelWeight { index, weight } => {
                format!("声道 {index} 的权重 {weight} 必须是有限非负实数")
            }
            Self::ChannelCountMismatch { expected, actual } => {
                format!("声道均方值数量不匹配：预期 {expected}，实际 {actual}")
            }
            Self::EmptyBlockSeries => String::from("输入响度块能量序列不能为空"),
            Self::InvalidEnergyValue { index, energy } => {
                format!("响度块 {index} 的能量值 {energy} 必须是有限非负实数")
            }
            Self::InvalidLoudnessValue { lufs } => {
                format!("响度值 {lufs} LUFS 不能为 NaN 或正无穷")
            }
            Self::InvalidTruePeakValue { dbtp } => {
                format!("真峰值测量值 {dbtp} dBTP 必须是有限实数")
            }
        }
    }
}

impl fmt::Display for R128GatingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for R128GatingError {}

#[derive(Debug, Clone, PartialEq)]
pub enum R128BroadcastProfile {
    EbuR128,
    EbuR128S1,
    EbuR128S2,
    AtscA85,
    AribTrB32,
    Custom {
        target_lufs: f64,
        tolerance_lu: f64,
        max_true_peak_dbtp: f64,
        max_lra_lu: f64,
    },
}

impl R128BroadcastProfile {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::EbuR128 => "EBU R128 广播主节目",
            Self::EbuR128S1 => "EBU R128 S1 广告短片",
            Self::EbuR128S2 => "EBU R128 S2 流媒体分发",
            Self::AtscA85 => "ATSC A/85 北美广播",
            Self::AribTrB32 => "ARIB TR-B32 日本广播",
            Self::Custom { .. } => "自定义广播响度规范",
        }
    }

    pub fn target_lufs(&self) -> f64 {
        match self {
            Self::EbuR128 | Self::EbuR128S1 => -23.0,
            Self::EbuR128S2 => -16.0,
            Self::AtscA85 | Self::AribTrB32 => -24.0,
            Self::Custom { target_lufs, .. } => *target_lufs,
        }
    }

    pub fn tolerance_lu(&self) -> f64 {
        match self {
            Self::EbuR128 | Self::EbuR128S1 | Self::EbuR128S2 => 1.0,
            Self::AtscA85 | Self::AribTrB32 => 2.0,
            Self::Custom { tolerance_lu, .. } => *tolerance_lu,
        }
    }

    pub fn max_true_peak_dbtp(&self) -> f64 {
        match self {
            Self::EbuR128 | Self::EbuR128S1 | Self::EbuR128S2 | Self::AribTrB32 => -1.0,
            Self::AtscA85 => -2.0,
            Self::Custom {
                max_true_peak_dbtp, ..
            } => *max_true_peak_dbtp,
        }
    }

    pub fn max_lra_lu(&self) -> f64 {
        match self {
            Self::EbuR128 => 20.0,
            Self::EbuR128S1 => 10.0,
            Self::EbuR128S2 => 15.0,
            Self::AtscA85 | Self::AribTrB32 => 20.0,
            Self::Custom { max_lra_lu, .. } => *max_lra_lu,
        }
    }

    pub fn validate(&self) -> Result<(), R128GatingError> {
        let target = self.target_lufs();
        let tolerance = self.tolerance_lu();
        let max_tp = self.max_true_peak_dbtp();
        let max_lra = self.max_lra_lu();

        if !target.is_finite() || target < -70.0 || target > 0.0 {
            return Err(R128GatingError::InvalidProfile {
                reason_zh: String::from("目标响度必须位于 -70.0..=0.0 LUFS 范围内"),
            });
        }
        if !tolerance.is_finite() || tolerance <= 0.0 {
            return Err(R128GatingError::InvalidProfile {
                reason_zh: String::from("响度容差必须为有限正数"),
            });
        }
        if !max_tp.is_finite() || max_tp > 0.0 {
            return Err(R128GatingError::InvalidProfile {
                reason_zh: String::from("真峰值上限必须为不大于 0.0 的有限实数"),
            });
        }
        if !max_lra.is_finite() || max_lra <= 0.0 {
            return Err(R128GatingError::InvalidProfile {
                reason_zh: String::from("响度范围上限必须为有限正数"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelRole {
    Left,
    Right,
    Center,
    Lfe,
    LeftSurround,
    RightSurround,
    LeftRearSurround,
    RightRearSurround,
    Mono,
    Aux,
}

impl ChannelRole {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Left => "左前置",
            Self::Right => "右前置",
            Self::Center => "中置",
            Self::Lfe => "低频效果",
            Self::LeftSurround => "左环绕",
            Self::RightSurround => "右环绕",
            Self::LeftRearSurround => "左后环绕",
            Self::RightRearSurround => "右后环绕",
            Self::Mono => "单声道",
            Self::Aux => "辅助声道",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelWeight {
    pub role: ChannelRole,
    pub weight: f64,
}

impl ChannelWeight {
    pub fn new(role: ChannelRole, weight: f64) -> Self {
        Self { role, weight }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ChannelLayout {
    Mono,
    Stereo,
    Surround51,
    Surround71,
    Custom(Vec<ChannelWeight>),
}

impl ChannelLayout {
    pub fn channel_count(&self) -> usize {
        match self {
            Self::Mono => 1,
            Self::Stereo => 2,
            Self::Surround51 => 6,
            Self::Surround71 => 8,
            Self::Custom(items) => items.len(),
        }
    }

    pub fn weights(&self) -> Result<Vec<ChannelWeight>, R128GatingError> {
        let result = match self {
            Self::Mono => vec![ChannelWeight::new(ChannelRole::Mono, 1.0)],
            Self::Stereo => vec![
                ChannelWeight::new(ChannelRole::Left, 1.0),
                ChannelWeight::new(ChannelRole::Right, 1.0),
            ],
            Self::Surround51 => vec![
                ChannelWeight::new(ChannelRole::Left, 1.0),
                ChannelWeight::new(ChannelRole::Right, 1.0),
                ChannelWeight::new(ChannelRole::Center, 1.0),
                ChannelWeight::new(ChannelRole::Lfe, 0.0),
                ChannelWeight::new(ChannelRole::LeftSurround, SURROUND_WEIGHT_LINEAR),
                ChannelWeight::new(ChannelRole::RightSurround, SURROUND_WEIGHT_LINEAR),
            ],
            Self::Surround71 => vec![
                ChannelWeight::new(ChannelRole::Left, 1.0),
                ChannelWeight::new(ChannelRole::Right, 1.0),
                ChannelWeight::new(ChannelRole::Center, 1.0),
                ChannelWeight::new(ChannelRole::Lfe, 0.0),
                ChannelWeight::new(ChannelRole::LeftSurround, SURROUND_WEIGHT_LINEAR),
                ChannelWeight::new(ChannelRole::RightSurround, SURROUND_WEIGHT_LINEAR),
                ChannelWeight::new(ChannelRole::LeftRearSurround, SURROUND_WEIGHT_LINEAR),
                ChannelWeight::new(ChannelRole::RightRearSurround, SURROUND_WEIGHT_LINEAR),
            ],
            Self::Custom(items) => items.clone(),
        };

        if result.is_empty() {
            return Err(R128GatingError::EmptyChannelLayout);
        }
        for (index, item) in result.iter().enumerate() {
            if !item.weight.is_finite() || item.weight < 0.0 {
                return Err(R128GatingError::InvalidChannelWeight {
                    index,
                    weight: item.weight,
                });
            }
        }
        Ok(result)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GatingSpecConfig {
    pub sample_rate_hz: u32,
    pub momentary_window_ms: u32,
    pub short_term_window_ms: u32,
    pub hop_ms: u32,
    pub absolute_gate_lufs: f64,
    pub integrated_relative_gate_lu: f64,
    pub lra_relative_gate_lu: f64,
    pub lra_low_percentile: f64,
    pub lra_high_percentile: f64,
}

impl GatingSpecConfig {
    pub fn default_48k() -> Self {
        Self {
            sample_rate_hz: 48_000,
            momentary_window_ms: 400,
            short_term_window_ms: 3_000,
            hop_ms: 100,
            absolute_gate_lufs: -70.0,
            integrated_relative_gate_lu: -10.0,
            lra_relative_gate_lu: -20.0,
            lra_low_percentile: 0.10,
            lra_high_percentile: 0.95,
        }
    }

    pub fn validate(&self) -> Result<(), R128GatingError> {
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(R128GatingError::InvalidSampleRate {
                rate_hz: self.sample_rate_hz,
            });
        }
        if self.momentary_window_ms == 0 {
            return Err(R128GatingError::InvalidWindowMs {
                window_ms: self.momentary_window_ms,
            });
        }
        if self.short_term_window_ms == 0 {
            return Err(R128GatingError::InvalidWindowMs {
                window_ms: self.short_term_window_ms,
            });
        }
        if self.hop_ms == 0 || self.hop_ms > self.momentary_window_ms {
            return Err(R128GatingError::InvalidHopMs {
                hop_ms: self.hop_ms,
                momentary_window_ms: self.momentary_window_ms,
            });
        }
        if !self.absolute_gate_lufs.is_finite() {
            return Err(R128GatingError::InvalidGateThreshold {
                value: self.absolute_gate_lufs,
            });
        }
        if !self.integrated_relative_gate_lu.is_finite() {
            return Err(R128GatingError::InvalidGateThreshold {
                value: self.integrated_relative_gate_lu,
            });
        }
        if !self.lra_relative_gate_lu.is_finite() {
            return Err(R128GatingError::InvalidGateThreshold {
                value: self.lra_relative_gate_lu,
            });
        }
        if !self.lra_low_percentile.is_finite()
            || !self.lra_high_percentile.is_finite()
            || self.lra_low_percentile < 0.0
            || self.lra_high_percentile > 1.0
            || self.lra_low_percentile >= self.lra_high_percentile
        {
            return Err(R128GatingError::InvalidPercentileRange {
                low: self.lra_low_percentile,
                high: self.lra_high_percentile,
            });
        }
        Ok(())
    }

    pub fn momentary_block_frames(&self) -> Result<usize, R128GatingError> {
        self.validate()?;
        Ok(((self.sample_rate_hz as u64 * self.momentary_window_ms as u64) / 1_000) as usize)
    }

    pub fn short_term_block_frames(&self) -> Result<usize, R128GatingError> {
        self.validate()?;
        Ok(((self.sample_rate_hz as u64 * self.short_term_window_ms as u64) / 1_000) as usize)
    }

    pub fn hop_frames(&self) -> Result<usize, R128GatingError> {
        self.validate()?;
        Ok(((self.sample_rate_hz as u64 * self.hop_ms as u64) / 1_000) as usize)
    }

    pub fn momentary_overlap_frames(&self) -> Result<usize, R128GatingError> {
        let block = self.momentary_block_frames()?;
        let hop = self.hop_frames()?;
        Ok(block.saturating_sub(hop))
    }

    pub fn short_term_overlap_frames(&self) -> Result<usize, R128GatingError> {
        let block = self.short_term_block_frames()?;
        let hop = self.hop_frames()?;
        Ok(block.saturating_sub(hop))
    }
}

pub fn normalize_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

pub fn energy_to_lufs(energy: f64) -> Result<f64, R128GatingError> {
    if !energy.is_finite() || energy < 0.0 {
        return Err(R128GatingError::InvalidEnergyValue { index: 0, energy });
    }
    if energy == 0.0 {
        return Ok(f64::NEG_INFINITY);
    }
    Ok(normalize_zero(K_WEIGHT_OFFSET_DB + 10.0 * energy.log10()))
}

pub fn lufs_to_energy(lufs: f64) -> Result<f64, R128GatingError> {
    if lufs.is_nan() || (lufs.is_infinite() && lufs.is_sign_positive()) {
        return Err(R128GatingError::InvalidLoudnessValue { lufs });
    }
    if lufs.is_infinite() && lufs.is_sign_negative() {
        return Ok(0.0);
    }
    Ok(normalize_zero(
        10.0_f64.powf((lufs - K_WEIGHT_OFFSET_DB) / 10.0),
    ))
}

pub fn compute_weighted_block_energy(
    channel_mean_squares: &[f64],
    layout: &ChannelLayout,
) -> Result<f64, R128GatingError> {
    let weights = layout.weights()?;
    if channel_mean_squares.len() != weights.len() {
        return Err(R128GatingError::ChannelCountMismatch {
            expected: weights.len(),
            actual: channel_mean_squares.len(),
        });
    }
    let mut sum = 0.0;
    for (index, (&mean_sq, item)) in channel_mean_squares.iter().zip(weights.iter()).enumerate() {
        if !mean_sq.is_finite() || mean_sq < 0.0 {
            return Err(R128GatingError::InvalidEnergyValue {
                index,
                energy: mean_sq,
            });
        }
        sum += mean_sq * item.weight;
    }
    Ok(normalize_zero(sum))
}

#[derive(Debug, Clone, PartialEq)]
pub struct IntegratedLoudnessReport {
    pub total_blocks: usize,
    pub abs_gated_blocks: usize,
    pub abs_rejected_blocks: usize,
    pub rel_gated_blocks: usize,
    pub rel_rejected_blocks: usize,
    pub abs_gated_mean_energy: f64,
    pub abs_gated_lufs: f64,
    pub relative_threshold_lufs: f64,
    pub integrated_mean_energy: f64,
    pub integrated_lufs: f64,
    pub is_silence: bool,
    pub digest: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LoudnessRangeReport {
    pub total_blocks: usize,
    pub abs_gated_blocks: usize,
    pub abs_rejected_blocks: usize,
    pub rel_gated_blocks: usize,
    pub rel_rejected_blocks: usize,
    pub abs_gated_lufs: f64,
    pub relative_threshold_lufs: f64,
    pub low_percentile_lufs: f64,
    pub median_lufs: f64,
    pub high_percentile_lufs: f64,
    pub lra_lu: f64,
    pub is_silence: bool,
    pub digest: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComplianceStatus {
    Compliant,
    Warning,
    NonCompliant,
}

impl ComplianceStatus {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Compliant => "达标",
            Self::Warning => "警告",
            Self::NonCompliant => "不达标",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ComplianceFinding {
    pub code: &'static str,
    pub status: ComplianceStatus,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ComplianceReport {
    pub profile_label_zh: &'static str,
    pub overall_status: ComplianceStatus,
    pub target_lufs: f64,
    pub measured_integrated_lufs: f64,
    pub loudness_delta_lu: f64,
    pub recommended_gain_db: f64,
    pub max_true_peak_dbtp: f64,
    pub measured_true_peak_dbtp: f64,
    pub true_peak_headroom_db: f64,
    pub max_lra_lu: f64,
    pub measured_lra_lu: f64,
    pub findings: Vec<ComplianceFinding>,
    pub digest: u64,
}

fn fnv1a_update_bytes(hash: &mut u64, bytes: &[u8]) {
    for &byte in bytes {
        *hash ^= byte as u64;
        *hash = hash.wrapping_mul(FNV1A_PRIME);
    }
}

fn fnv1a_update_u64(hash: &mut u64, value: u64) {
    fnv1a_update_bytes(hash, &value.to_le_bytes());
}

fn fnv1a_update_f64(hash: &mut u64, value: f64) {
    fnv1a_update_bytes(hash, &normalize_zero(value).to_bits().to_le_bytes());
}

fn validate_block_energies(block_energies: &[f64]) -> Result<(), R128GatingError> {
    if block_energies.is_empty() {
        return Err(R128GatingError::EmptyBlockSeries);
    }
    for (index, &energy) in block_energies.iter().enumerate() {
        if !energy.is_finite() || energy < 0.0 {
            return Err(R128GatingError::InvalidEnergyValue { index, energy });
        }
    }
    Ok(())
}

fn percentile_linear(sorted: &[f64], percentile: f64) -> f64 {
    if sorted.is_empty() {
        return f64::NEG_INFINITY;
    }
    if sorted.len() == 1 {
        return sorted[0];
    }
    let pos = percentile * (sorted.len() - 1) as f64;
    let lower_index = pos.floor() as usize;
    let upper_index = pos.ceil() as usize;
    if lower_index == upper_index {
        return sorted[lower_index];
    }
    let frac = pos - lower_index as f64;
    let value = sorted[lower_index] + (sorted[upper_index] - sorted[lower_index]) * frac;
    normalize_zero(value)
}

fn build_integrated_digest(report: &IntegratedLoudnessReport) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    fnv1a_update_u64(&mut hash, report.total_blocks as u64);
    fnv1a_update_u64(&mut hash, report.abs_gated_blocks as u64);
    fnv1a_update_u64(&mut hash, report.rel_gated_blocks as u64);
    fnv1a_update_f64(&mut hash, report.abs_gated_mean_energy);
    fnv1a_update_f64(&mut hash, report.abs_gated_lufs);
    fnv1a_update_f64(&mut hash, report.relative_threshold_lufs);
    fnv1a_update_f64(&mut hash, report.integrated_mean_energy);
    fnv1a_update_f64(&mut hash, report.integrated_lufs);
    fnv1a_update_u64(&mut hash, u64::from(report.is_silence));
    hash
}

fn build_lra_digest(report: &LoudnessRangeReport) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    fnv1a_update_u64(&mut hash, report.total_blocks as u64);
    fnv1a_update_u64(&mut hash, report.abs_gated_blocks as u64);
    fnv1a_update_u64(&mut hash, report.rel_gated_blocks as u64);
    fnv1a_update_f64(&mut hash, report.abs_gated_lufs);
    fnv1a_update_f64(&mut hash, report.relative_threshold_lufs);
    fnv1a_update_f64(&mut hash, report.low_percentile_lufs);
    fnv1a_update_f64(&mut hash, report.median_lufs);
    fnv1a_update_f64(&mut hash, report.high_percentile_lufs);
    fnv1a_update_f64(&mut hash, report.lra_lu);
    fnv1a_update_u64(&mut hash, u64::from(report.is_silence));
    hash
}

fn build_compliance_digest(report: &ComplianceReport) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    fnv1a_update_bytes(&mut hash, report.profile_label_zh.as_bytes());
    fnv1a_update_u64(&mut hash, report.overall_status as u64);
    fnv1a_update_f64(&mut hash, report.target_lufs);
    fnv1a_update_f64(&mut hash, report.measured_integrated_lufs);
    fnv1a_update_f64(&mut hash, report.loudness_delta_lu);
    fnv1a_update_f64(&mut hash, report.recommended_gain_db);
    fnv1a_update_f64(&mut hash, report.max_true_peak_dbtp);
    fnv1a_update_f64(&mut hash, report.measured_true_peak_dbtp);
    fnv1a_update_f64(&mut hash, report.true_peak_headroom_db);
    fnv1a_update_f64(&mut hash, report.max_lra_lu);
    fnv1a_update_f64(&mut hash, report.measured_lra_lu);
    for finding in &report.findings {
        fnv1a_update_bytes(&mut hash, finding.code.as_bytes());
        fnv1a_update_u64(&mut hash, finding.status as u64);
        fnv1a_update_bytes(&mut hash, finding.message_zh.as_bytes());
    }
    hash
}

pub fn compute_integrated_loudness(
    block_energies: &[f64],
    config: &GatingSpecConfig,
) -> Result<IntegratedLoudnessReport, R128GatingError> {
    config.validate()?;
    validate_block_energies(block_energies)?;

    let total_blocks = block_energies.len();
    let mut abs_passed = Vec::with_capacity(total_blocks);
    for &energy in block_energies {
        let lufs = energy_to_lufs(energy)?;
        if lufs > config.absolute_gate_lufs {
            abs_passed.push(energy);
        }
    }

    if abs_passed.is_empty() {
        let mut report = IntegratedLoudnessReport {
            total_blocks,
            abs_gated_blocks: 0,
            abs_rejected_blocks: total_blocks,
            rel_gated_blocks: 0,
            rel_rejected_blocks: 0,
            abs_gated_mean_energy: 0.0,
            abs_gated_lufs: f64::NEG_INFINITY,
            relative_threshold_lufs: f64::NEG_INFINITY,
            integrated_mean_energy: 0.0,
            integrated_lufs: f64::NEG_INFINITY,
            is_silence: true,
            digest: 0,
        };
        report.digest = build_integrated_digest(&report);
        return Ok(report);
    }

    let abs_mean_energy = abs_passed.iter().sum::<f64>() / abs_passed.len() as f64;
    let abs_gated_lufs = energy_to_lufs(abs_mean_energy)?;
    let relative_threshold_lufs =
        normalize_zero(abs_gated_lufs + config.integrated_relative_gate_lu);

    let mut rel_passed = Vec::with_capacity(abs_passed.len());
    for &energy in &abs_passed {
        let lufs = energy_to_lufs(energy)?;
        if lufs > relative_threshold_lufs {
            rel_passed.push(energy);
        }
    }

    if rel_passed.is_empty() {
        let mut report = IntegratedLoudnessReport {
            total_blocks,
            abs_gated_blocks: abs_passed.len(),
            abs_rejected_blocks: total_blocks.saturating_sub(abs_passed.len()),
            rel_gated_blocks: 0,
            rel_rejected_blocks: abs_passed.len(),
            abs_gated_mean_energy: normalize_zero(abs_mean_energy),
            abs_gated_lufs,
            relative_threshold_lufs,
            integrated_mean_energy: 0.0,
            integrated_lufs: f64::NEG_INFINITY,
            is_silence: true,
            digest: 0,
        };
        report.digest = build_integrated_digest(&report);
        return Ok(report);
    }

    let integrated_mean_energy = rel_passed.iter().sum::<f64>() / rel_passed.len() as f64;
    let integrated_lufs = energy_to_lufs(integrated_mean_energy)?;

    let mut report = IntegratedLoudnessReport {
        total_blocks,
        abs_gated_blocks: abs_passed.len(),
        abs_rejected_blocks: total_blocks.saturating_sub(abs_passed.len()),
        rel_gated_blocks: rel_passed.len(),
        rel_rejected_blocks: abs_passed.len().saturating_sub(rel_passed.len()),
        abs_gated_mean_energy: normalize_zero(abs_mean_energy),
        abs_gated_lufs,
        relative_threshold_lufs,
        integrated_mean_energy: normalize_zero(integrated_mean_energy),
        integrated_lufs,
        is_silence: false,
        digest: 0,
    };
    report.digest = build_integrated_digest(&report);
    Ok(report)
}

pub fn compute_loudness_range(
    short_term_energies: &[f64],
    config: &GatingSpecConfig,
) -> Result<LoudnessRangeReport, R128GatingError> {
    config.validate()?;
    validate_block_energies(short_term_energies)?;

    let total_blocks = short_term_energies.len();
    let mut abs_passed = Vec::with_capacity(total_blocks);
    for &energy in short_term_energies {
        let lufs = energy_to_lufs(energy)?;
        if lufs > config.absolute_gate_lufs {
            abs_passed.push(energy);
        }
    }

    if abs_passed.is_empty() {
        let mut report = LoudnessRangeReport {
            total_blocks,
            abs_gated_blocks: 0,
            abs_rejected_blocks: total_blocks,
            rel_gated_blocks: 0,
            rel_rejected_blocks: 0,
            abs_gated_lufs: f64::NEG_INFINITY,
            relative_threshold_lufs: f64::NEG_INFINITY,
            low_percentile_lufs: f64::NEG_INFINITY,
            median_lufs: f64::NEG_INFINITY,
            high_percentile_lufs: f64::NEG_INFINITY,
            lra_lu: 0.0,
            is_silence: true,
            digest: 0,
        };
        report.digest = build_lra_digest(&report);
        return Ok(report);
    }

    let abs_mean_energy = abs_passed.iter().sum::<f64>() / abs_passed.len() as f64;
    let abs_gated_lufs = energy_to_lufs(abs_mean_energy)?;
    let relative_threshold_lufs = normalize_zero(abs_gated_lufs + config.lra_relative_gate_lu);

    let mut rel_lufs = Vec::with_capacity(abs_passed.len());
    for &energy in &abs_passed {
        let lufs = energy_to_lufs(energy)?;
        if lufs > relative_threshold_lufs {
            rel_lufs.push(lufs);
        }
    }

    if rel_lufs.is_empty() {
        let mut report = LoudnessRangeReport {
            total_blocks,
            abs_gated_blocks: abs_passed.len(),
            abs_rejected_blocks: total_blocks.saturating_sub(abs_passed.len()),
            rel_gated_blocks: 0,
            rel_rejected_blocks: abs_passed.len(),
            abs_gated_lufs,
            relative_threshold_lufs,
            low_percentile_lufs: f64::NEG_INFINITY,
            median_lufs: f64::NEG_INFINITY,
            high_percentile_lufs: f64::NEG_INFINITY,
            lra_lu: 0.0,
            is_silence: true,
            digest: 0,
        };
        report.digest = build_lra_digest(&report);
        return Ok(report);
    }

    rel_lufs.sort_by(|a, b| a.total_cmp(b));
    let low_percentile_lufs = percentile_linear(&rel_lufs, config.lra_low_percentile);
    let median_lufs = percentile_linear(&rel_lufs, 0.50);
    let high_percentile_lufs = percentile_linear(&rel_lufs, config.lra_high_percentile);
    let lra_lu = normalize_zero((high_percentile_lufs - low_percentile_lufs).max(0.0));

    let mut report = LoudnessRangeReport {
        total_blocks,
        abs_gated_blocks: abs_passed.len(),
        abs_rejected_blocks: total_blocks.saturating_sub(abs_passed.len()),
        rel_gated_blocks: rel_lufs.len(),
        rel_rejected_blocks: abs_passed.len().saturating_sub(rel_lufs.len()),
        abs_gated_lufs,
        relative_threshold_lufs,
        low_percentile_lufs,
        median_lufs,
        high_percentile_lufs,
        lra_lu,
        is_silence: false,
        digest: 0,
    };
    report.digest = build_lra_digest(&report);
    Ok(report)
}

fn escalate_status(current: ComplianceStatus, next: ComplianceStatus) -> ComplianceStatus {
    match (current, next) {
        (ComplianceStatus::NonCompliant, _) | (_, ComplianceStatus::NonCompliant) => {
            ComplianceStatus::NonCompliant
        }
        (ComplianceStatus::Warning, _) | (_, ComplianceStatus::Warning) => {
            ComplianceStatus::Warning
        }
        _ => ComplianceStatus::Compliant,
    }
}

pub fn evaluate_r128_compliance(
    profile: &R128BroadcastProfile,
    integrated: &IntegratedLoudnessReport,
    lra: &LoudnessRangeReport,
    measured_true_peak_dbtp: f64,
) -> Result<ComplianceReport, R128GatingError> {
    profile.validate()?;
    if !measured_true_peak_dbtp.is_finite() {
        return Err(R128GatingError::InvalidTruePeakValue {
            dbtp: measured_true_peak_dbtp,
        });
    }

    let target_lufs = profile.target_lufs();
    let tolerance_lu = profile.tolerance_lu();
    let max_true_peak_dbtp = profile.max_true_peak_dbtp();
    let max_lra_lu = profile.max_lra_lu();
    let true_peak_headroom_db = normalize_zero(max_true_peak_dbtp - measured_true_peak_dbtp);

    let mut findings = Vec::new();
    let mut overall_status = ComplianceStatus::Compliant;

    let (loudness_delta_lu, recommended_gain_db) = if integrated.is_silence {
        let status = ComplianceStatus::Warning;
        overall_status = escalate_status(overall_status, status);
        findings.push(ComplianceFinding {
            code: "SILENCE_PROGRAM",
            status,
            message_zh: String::from("节目信号低于绝对门控阈值，判定为静音，跳过响度增益推荐"),
        });
        (0.0, 0.0)
    } else {
        let delta = normalize_zero(integrated.integrated_lufs - target_lufs);
        let gain = normalize_zero(-delta);
        if delta.abs() <= tolerance_lu {
            findings.push(ComplianceFinding {
                code: "INTEGRATED_OK",
                status: ComplianceStatus::Compliant,
                message_zh: format!(
                    "积分响度 {:.2} LUFS 位于目标 {target_lufs:.2} ± {tolerance_lu:.2} LU 范围内",
                    integrated.integrated_lufs
                ),
            });
        } else {
            let status = ComplianceStatus::NonCompliant;
            overall_status = escalate_status(overall_status, status);
            findings.push(ComplianceFinding {
                code: "INTEGRATED_OUT_OF_RANGE",
                status,
                message_zh: format!(
                    "积分响度 {:.2} LUFS 偏离目标 {target_lufs:.2} LUFS 达 {delta:+.2} LU，超出容差 ±{tolerance_lu:.2} LU",
                    integrated.integrated_lufs
                ),
            });
        }
        (delta, gain)
    };

    if measured_true_peak_dbtp <= max_true_peak_dbtp {
        findings.push(ComplianceFinding {
            code: "TRUE_PEAK_OK",
            status: ComplianceStatus::Compliant,
            message_zh: format!(
                "真峰值 {measured_true_peak_dbtp:.2} dBTP 低于或等于上限 {max_true_peak_dbtp:.2} dBTP（余量 {true_peak_headroom_db:.2} dB）"
            ),
        });
    } else {
        let status = ComplianceStatus::NonCompliant;
        overall_status = escalate_status(overall_status, status);
        findings.push(ComplianceFinding {
            code: "TRUE_PEAK_EXCEEDED",
            status,
            message_zh: format!(
                "真峰值 {measured_true_peak_dbtp:.2} dBTP 超出上限 {max_true_peak_dbtp:.2} dBTP（超标 {:.2} dB）",
                -true_peak_headroom_db
            ),
        });
    }

    if lra.lra_lu <= max_lra_lu {
        findings.push(ComplianceFinding {
            code: "LRA_OK",
            status: ComplianceStatus::Compliant,
            message_zh: format!(
                "响度范围 {:.2} LU 未超出上限 {max_lra_lu:.2} LU",
                lra.lra_lu
            ),
        });
    } else {
        let status = ComplianceStatus::Warning;
        overall_status = escalate_status(overall_status, status);
        findings.push(ComplianceFinding {
            code: "LRA_EXCEEDED",
            status,
            message_zh: format!(
                "响度范围 {:.2} LU 超出建议上限 {max_lra_lu:.2} LU",
                lra.lra_lu
            ),
        });
    }

    let mut report = ComplianceReport {
        profile_label_zh: profile.label_zh(),
        overall_status,
        target_lufs,
        measured_integrated_lufs: integrated.integrated_lufs,
        loudness_delta_lu,
        recommended_gain_db,
        max_true_peak_dbtp,
        measured_true_peak_dbtp,
        true_peak_headroom_db,
        max_lra_lu,
        measured_lra_lu: lra.lra_lu,
        findings,
        digest: 0,
    };
    report.digest = build_compliance_digest(&report);
    Ok(report)
}

#[cfg(test)]
mod tests;
