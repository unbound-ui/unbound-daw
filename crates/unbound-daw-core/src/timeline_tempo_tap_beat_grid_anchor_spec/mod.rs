use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TapAnchorError {
    EmptyRuleId,
    EmptyTapSamples,
    InsufficientTapSamples {
        required: usize,
        actual: usize,
    },
    NonMonotonicTimestamp {
        index: usize,
        previous_ms: u64,
        current_ms: u64,
    },
    InvalidBpmRange {
        min_bpm: u32,
        max_bpm: u32,
    },
    InvalidConfidenceThreshold {
        value_bps: u16,
    },
    InvalidJitterLimit {
        max_jitter_ms: u64,
    },
    InvalidGridSubdivision {
        beats_per_bar: u32,
        ticks_per_beat: u32,
    },
    InvalidAnchorTolerance {
        tolerance_ms: u64,
    },
    InvalidOutlierRejectPct {
        reject_pct: u8,
    },
    DuplicateRuleId {
        rule_id: String,
    },
    RuleNotFound {
        rule_id: String,
    },
    InvalidEstimatedBpm {
        bpm_x100: u32,
        min_bpm: u32,
        max_bpm: u32,
    },
}

impl fmt::Display for TapAnchorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyRuleId => write!(f, "规则标识不能为空"),
            Self::EmptyTapSamples => write!(f, "拍速敲击采样序列不能为空"),
            Self::InsufficientTapSamples { required, actual } => {
                write!(
                    f,
                    "拍速敲击采样数量不足：至少需要 {required} 次，当前仅 {actual} 次"
                )
            }
            Self::NonMonotonicTimestamp {
                index,
                previous_ms,
                current_ms,
            } => write!(
                f,
                "第 {index} 个采样时间戳未严格递增：前值为 {previous_ms} 毫秒，当前值为 {current_ms} 毫秒"
            ),
            Self::InvalidBpmRange { min_bpm, max_bpm } => {
                write!(
                    f,
                    "无效的速度范围：最小速度为 {min_bpm}，最大速度为 {max_bpm}"
                )
            }
            Self::InvalidConfidenceThreshold { value_bps } => {
                write!(
                    f,
                    "无效的置信度阈值：{value_bps} 基点，合法范围为 1 至 10000 基点"
                )
            }
            Self::InvalidJitterLimit { max_jitter_ms } => {
                write!(f, "无效的抖动上限：{max_jitter_ms} 毫秒，必须大于 0")
            }
            Self::InvalidGridSubdivision {
                beats_per_bar,
                ticks_per_beat,
            } => write!(
                f,
                "无效的节拍网格细分：每小节 {beats_per_bar} 拍，每拍 {ticks_per_beat} 刻度"
            ),
            Self::InvalidAnchorTolerance { tolerance_ms } => {
                write!(f, "无效的锚点容差：{tolerance_ms} 毫秒，必须大于 0")
            }
            Self::InvalidOutlierRejectPct { reject_pct } => {
                write!(
                    f,
                    "无效的离群值剔除比例：{reject_pct}%，合法范围为 0% 至 45%"
                )
            }
            Self::DuplicateRuleId { rule_id } => {
                write!(f, "重复的规则标识：{rule_id}")
            }
            Self::RuleNotFound { rule_id } => {
                write!(f, "未找到规则标识：{rule_id}")
            }
            Self::InvalidEstimatedBpm {
                bpm_x100,
                min_bpm,
                max_bpm,
            } => {
                let whole = bpm_x100 / 100;
                let frac = bpm_x100 % 100;
                write!(
                    f,
                    "估算速度 {whole}.{frac:02} 超出允许范围 {min_bpm} 至 {max_bpm}"
                )
            }
        }
    }
}

impl Error for TapAnchorError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AnchorSnapMode {
    NearestBeat,
    FloorBeat,
    CeilBeat,
    DownbeatOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ConfidenceGrade {
    High,
    Medium,
    Low,
    Rejected,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TapSample {
    pub timestamp_ms: u64,
    pub velocity: u8,
    pub is_accent: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TapTempoRule {
    pub rule_id: String,
    pub min_taps: usize,
    pub min_bpm: u32,
    pub max_bpm: u32,
    pub max_jitter_ms: u64,
    pub anchor_tolerance_ms: u64,
    pub min_confidence_bps: u16,
    pub beats_per_bar: u32,
    pub ticks_per_beat: u32,
    pub snap_mode: AnchorSnapMode,
    pub outlier_reject_pct: u8,
}

impl TapTempoRule {
    pub fn standard(rule_id: impl Into<String>) -> Self {
        Self {
            rule_id: rule_id.into(),
            min_taps: 4,
            min_bpm: 30,
            max_bpm: 300,
            max_jitter_ms: 45,
            anchor_tolerance_ms: 35,
            min_confidence_bps: 6500,
            beats_per_bar: 4,
            ticks_per_beat: 480,
            snap_mode: AnchorSnapMode::NearestBeat,
            outlier_reject_pct: 10,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BeatGridAnchor {
    pub beat_index: u64,
    pub bar_index: u64,
    pub beat_in_bar: u32,
    pub grid_tick: u64,
    pub grid_time_ms: u64,
    pub raw_tap_ms: u64,
    pub offset_ms: i64,
    pub within_tolerance: bool,
    pub is_downbeat: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TapAnchorReport {
    pub rule_id: String,
    pub sample_count: usize,
    pub kept_interval_count: usize,
    pub rejected_outlier_count: usize,
    pub estimated_bpm_x100: u32,
    pub median_interval_ms: u64,
    pub mean_interval_ms: u64,
    pub jitter_ms: u64,
    pub confidence_bps: u16,
    pub confidence_grade: ConfidenceGrade,
    pub anchor_tick: u64,
    pub anchor_origin_ms: u64,
    pub anchors: Vec<BeatGridAnchor>,
    pub aligned_count: usize,
    pub out_of_tolerance_count: usize,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct TapAnchorRegistry {
    rules: BTreeMap<String, TapTempoRule>,
    accepted_ids: BTreeSet<String>,
}

impl TapAnchorRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_rule(&mut self, rule: TapTempoRule) -> Result<(), TapAnchorError> {
        validate_rule(&rule)?;
        if self.rules.contains_key(&rule.rule_id) {
            return Err(TapAnchorError::DuplicateRuleId {
                rule_id: rule.rule_id,
            });
        }
        self.rules.insert(rule.rule_id.clone(), rule);
        Ok(())
    }

    pub fn get_rule(&self, rule_id: &str) -> Option<&TapTempoRule> {
        self.rules.get(rule_id)
    }

    pub fn rule_count(&self) -> usize {
        self.rules.len()
    }

    pub fn rule_ids(&self) -> Vec<String> {
        self.rules.keys().cloned().collect()
    }

    pub fn accepted_rule_ids(&self) -> &BTreeSet<String> {
        &self.accepted_ids
    }

    pub fn evaluate_rule(
        &mut self,
        rule_id: &str,
        samples: &[TapSample],
        origin_offset_ms: u64,
    ) -> Result<TapAnchorReport, TapAnchorError> {
        let rule = self
            .rules
            .get(rule_id)
            .ok_or_else(|| TapAnchorError::RuleNotFound {
                rule_id: rule_id.to_owned(),
            })?;
        let report = evaluate_tap_anchors(rule, samples, origin_offset_ms)?;
        if report.confidence_grade != ConfidenceGrade::Rejected {
            self.accepted_ids.insert(rule_id.to_owned());
        } else {
            self.accepted_ids.remove(rule_id);
        }
        Ok(report)
    }
}

pub fn validate_rule(rule: &TapTempoRule) -> Result<(), TapAnchorError> {
    if rule.rule_id.trim().is_empty() {
        return Err(TapAnchorError::EmptyRuleId);
    }
    if rule.min_taps < 2 {
        return Err(TapAnchorError::InsufficientTapSamples {
            required: 2,
            actual: rule.min_taps,
        });
    }
    if rule.min_bpm == 0 || rule.max_bpm == 0 || rule.min_bpm >= rule.max_bpm {
        return Err(TapAnchorError::InvalidBpmRange {
            min_bpm: rule.min_bpm,
            max_bpm: rule.max_bpm,
        });
    }
    if rule.max_jitter_ms == 0 {
        return Err(TapAnchorError::InvalidJitterLimit {
            max_jitter_ms: rule.max_jitter_ms,
        });
    }
    if rule.anchor_tolerance_ms == 0 {
        return Err(TapAnchorError::InvalidAnchorTolerance {
            tolerance_ms: rule.anchor_tolerance_ms,
        });
    }
    if rule.min_confidence_bps == 0 || rule.min_confidence_bps > 10_000 {
        return Err(TapAnchorError::InvalidConfidenceThreshold {
            value_bps: rule.min_confidence_bps,
        });
    }
    if rule.beats_per_bar == 0 || rule.ticks_per_beat == 0 {
        return Err(TapAnchorError::InvalidGridSubdivision {
            beats_per_bar: rule.beats_per_bar,
            ticks_per_beat: rule.ticks_per_beat,
        });
    }
    if rule.outlier_reject_pct > 45 {
        return Err(TapAnchorError::InvalidOutlierRejectPct {
            reject_pct: rule.outlier_reject_pct,
        });
    }
    Ok(())
}

pub fn validate_samples(samples: &[TapSample], min_taps: usize) -> Result<(), TapAnchorError> {
    if samples.is_empty() {
        return Err(TapAnchorError::EmptyTapSamples);
    }
    if samples.len() < min_taps {
        return Err(TapAnchorError::InsufficientTapSamples {
            required: min_taps,
            actual: samples.len(),
        });
    }
    for index in 1..samples.len() {
        let previous_ms = samples[index - 1].timestamp_ms;
        let current_ms = samples[index].timestamp_ms;
        if current_ms <= previous_ms {
            return Err(TapAnchorError::NonMonotonicTimestamp {
                index,
                previous_ms,
                current_ms,
            });
        }
    }
    Ok(())
}

pub fn compute_intervals(samples: &[TapSample]) -> Vec<u64> {
    let mut intervals = Vec::with_capacity(samples.len().saturating_sub(1));
    for index in 1..samples.len() {
        intervals.push(samples[index].timestamp_ms - samples[index - 1].timestamp_ms);
    }
    intervals
}

pub fn filter_outlier_intervals(intervals: &[u64], reject_pct: u8) -> (Vec<u64>, usize) {
    if intervals.len() <= 2 || reject_pct == 0 {
        return (intervals.to_vec(), 0);
    }
    let mut sorted = intervals.to_vec();
    sorted.sort_unstable();
    let trim = (sorted.len() * usize::from(reject_pct)) / 100;
    let max_trim = (sorted.len() - 1) / 2;
    let effective_trim = trim.min(max_trim);
    if effective_trim == 0 {
        return (sorted, 0);
    }
    let start = effective_trim;
    let end = sorted.len() - effective_trim;
    (sorted[start..end].to_vec(), effective_trim * 2)
}

pub fn median_u64(sorted: &[u64]) -> u64 {
    if sorted.is_empty() {
        return 0;
    }
    let mid = sorted.len() / 2;
    if sorted.len() % 2 == 1 {
        sorted[mid]
    } else {
        (sorted[mid - 1] + sorted[mid]) / 2
    }
}

pub fn mean_abs_deviation_u64(values: &[u64], center: u64) -> u64 {
    if values.is_empty() {
        return 0;
    }
    let sum: u128 = values
        .iter()
        .map(|value| u128::from(value.abs_diff(center)))
        .sum();
    (sum / values.len() as u128) as u64
}

pub fn estimate_bpm_x100(interval_ms: u64) -> u32 {
    if interval_ms == 0 {
        return 0;
    }
    let scaled = 6_000_000_u128 / u128::from(interval_ms);
    if scaled > u128::from(u32::MAX) {
        u32::MAX
    } else {
        scaled as u32
    }
}

pub fn classify_confidence(confidence_bps: u16, min_confidence_bps: u16) -> ConfidenceGrade {
    if confidence_bps < min_confidence_bps {
        ConfidenceGrade::Rejected
    } else if confidence_bps >= 9000 {
        ConfidenceGrade::High
    } else if confidence_bps >= 7500 {
        ConfidenceGrade::Medium
    } else {
        ConfidenceGrade::Low
    }
}

pub fn snap_beat_index(
    raw_ms: u64,
    origin_ms: u64,
    period_ms: u64,
    beats_per_bar: u32,
    mode: AnchorSnapMode,
) -> u64 {
    if period_ms == 0 || beats_per_bar == 0 {
        return 0;
    }
    let elapsed = raw_ms.saturating_sub(origin_ms);
    let base_beat = match mode {
        AnchorSnapMode::FloorBeat => elapsed / period_ms,
        AnchorSnapMode::CeilBeat => {
            if elapsed % period_ms == 0 {
                elapsed / period_ms
            } else {
                elapsed / period_ms + 1
            }
        }
        AnchorSnapMode::NearestBeat => (elapsed + period_ms / 2) / period_ms,
        AnchorSnapMode::DownbeatOnly => {
            let bar_ms = period_ms.saturating_mul(u64::from(beats_per_bar));
            if bar_ms == 0 {
                0
            } else {
                ((elapsed + bar_ms / 2) / bar_ms).saturating_mul(u64::from(beats_per_bar))
            }
        }
    };
    base_beat
}

fn compute_confidence_bps(
    sample_count: usize,
    jitter_ms: u64,
    max_jitter_ms: u64,
    aligned_count: usize,
) -> u16 {
    if sample_count == 0 || max_jitter_ms == 0 {
        return 0;
    }
    let jitter_penalty =
        (u128::from(jitter_ms.min(max_jitter_ms)) * 6000) / u128::from(max_jitter_ms);
    let jitter_score = 6000_u128.saturating_sub(jitter_penalty);
    let align_score = (aligned_count as u128 * 3000) / sample_count as u128;
    let density_bonus = (sample_count.min(8) as u128 * 1000) / 8;
    let total = jitter_score + align_score + density_bonus;
    total.min(10_000) as u16
}

fn select_anchor_origin_ms(samples: &[TapSample], origin_offset_ms: u64) -> u64 {
    let first_accent = samples.iter().find(|sample| sample.is_accent);
    let base_ms = first_accent.map_or(samples[0].timestamp_ms, |sample| sample.timestamp_ms);
    base_ms.saturating_add(origin_offset_ms)
}

pub fn evaluate_tap_anchors(
    rule: &TapTempoRule,
    samples: &[TapSample],
    origin_offset_ms: u64,
) -> Result<TapAnchorReport, TapAnchorError> {
    validate_rule(rule)?;
    validate_samples(samples, rule.min_taps)?;

    let raw_intervals = compute_intervals(samples);
    let (mut kept_intervals, rejected_outlier_count) =
        filter_outlier_intervals(&raw_intervals, rule.outlier_reject_pct);
    kept_intervals.sort_unstable();

    let median_interval_ms = median_u64(&kept_intervals);
    let mean_sum: u128 = kept_intervals.iter().map(|v| u128::from(*v)).sum();
    let mean_interval_ms = if kept_intervals.is_empty() {
        0
    } else {
        (mean_sum / kept_intervals.len() as u128) as u64
    };
    let jitter_ms = mean_abs_deviation_u64(&kept_intervals, median_interval_ms);
    let estimated_bpm_x100 = estimate_bpm_x100(median_interval_ms);

    let min_bpm_x100 = rule.min_bpm.saturating_mul(100);
    let max_bpm_x100 = rule.max_bpm.saturating_mul(100);
    if estimated_bpm_x100 < min_bpm_x100 || estimated_bpm_x100 > max_bpm_x100 {
        return Err(TapAnchorError::InvalidEstimatedBpm {
            bpm_x100: estimated_bpm_x100,
            min_bpm: rule.min_bpm,
            max_bpm: rule.max_bpm,
        });
    }

    let anchor_origin_ms = select_anchor_origin_ms(samples, origin_offset_ms);
    let beats_per_bar = u64::from(rule.beats_per_bar);
    let ticks_per_beat = u64::from(rule.ticks_per_beat);

    let mut anchors = Vec::with_capacity(samples.len());
    let mut aligned_count = 0_usize;
    let mut out_of_tolerance_count = 0_usize;

    for sample in samples {
        let beat_index = snap_beat_index(
            sample.timestamp_ms,
            anchor_origin_ms,
            median_interval_ms,
            rule.beats_per_bar,
            rule.snap_mode,
        );
        let grid_time_ms =
            anchor_origin_ms.saturating_add(beat_index.saturating_mul(median_interval_ms));
        let offset_ms = if sample.timestamp_ms >= grid_time_ms {
            (sample.timestamp_ms - grid_time_ms).min(i64::MAX as u64) as i64
        } else {
            -((grid_time_ms - sample.timestamp_ms).min(i64::MAX as u64) as i64)
        };
        let within_tolerance = offset_ms.unsigned_abs() <= rule.anchor_tolerance_ms;
        if within_tolerance {
            aligned_count += 1;
        } else {
            out_of_tolerance_count += 1;
        }
        let bar_index = beat_index / beats_per_bar;
        let beat_in_bar = (beat_index % beats_per_bar) as u32;
        let grid_tick = beat_index.saturating_mul(ticks_per_beat);
        let is_downbeat = beat_in_bar == 0;
        anchors.push(BeatGridAnchor {
            beat_index,
            bar_index,
            beat_in_bar,
            grid_tick,
            grid_time_ms,
            raw_tap_ms: sample.timestamp_ms,
            offset_ms,
            within_tolerance,
            is_downbeat,
        });
    }

    let confidence_bps =
        compute_confidence_bps(samples.len(), jitter_ms, rule.max_jitter_ms, aligned_count);
    let confidence_grade = classify_confidence(confidence_bps, rule.min_confidence_bps);

    let mut warnings = Vec::new();
    if jitter_ms > rule.max_jitter_ms {
        warnings.push(format!(
            "拍速敲击抖动 {jitter_ms} 毫秒超过上限 {} 毫秒",
            rule.max_jitter_ms
        ));
    }
    if out_of_tolerance_count > 0 {
        warnings.push(format!(
            "存在 {out_of_tolerance_count} 个敲击点超出锚点容差 {} 毫秒",
            rule.anchor_tolerance_ms
        ));
    }
    if rejected_outlier_count > 0 {
        warnings.push(format!("已剔除 {rejected_outlier_count} 个离群间隔"));
    }

    let anchor_tick = anchors.first().map_or(0, |anchor| anchor.grid_tick);

    Ok(TapAnchorReport {
        rule_id: rule.rule_id.clone(),
        sample_count: samples.len(),
        kept_interval_count: kept_intervals.len(),
        rejected_outlier_count,
        estimated_bpm_x100,
        median_interval_ms,
        mean_interval_ms,
        jitter_ms,
        confidence_bps,
        confidence_grade,
        anchor_tick,
        anchor_origin_ms,
        anchors,
        aligned_count,
        out_of_tolerance_count,
        warnings,
    })
}

#[cfg(test)]
mod tests;
