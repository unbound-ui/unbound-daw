use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const DEFAULT_MAX_POSITIVE_DELAY_MS: f64 = 2_000.0;
const DEFAULT_MAX_NEGATIVE_DELAY_MS: f64 = 500.0;
const DEFAULT_MAX_POSITIVE_DELAY_SAMPLES: i64 = 384_000;
const DEFAULT_MAX_NEGATIVE_DELAY_SAMPLES: i64 = 96_000;
const DEFAULT_MAX_TOTAL_PDC_BUDGET_SAMPLES: u64 = 131_072;
const DEFAULT_MAX_TRACK_PRE_READ_SAMPLES: u64 = 65_536;
const DEFAULT_MAX_PRE_ROLL_WINDOW_SAMPLES: u64 = 96_000;
const DEFAULT_MAX_TRACKS: usize = 512;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 768_000.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub u64);

impl TrackId {
    pub fn get(self) -> u64 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TrackDelayUnit {
    #[default]
    Milliseconds,
    Samples,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackDelayMode {
    Bypassed,
    PositiveDelay,
    NegativePreRead,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrackDelaySpec {
    pub track_id: TrackId,
    pub unit: TrackDelayUnit,
    pub value_ms: f64,
    pub value_samples: i64,
    pub enabled: bool,
    pub allow_pre_roll_borrow: bool,
}

impl TrackDelaySpec {
    pub fn bypassed(track_id: TrackId) -> Self {
        Self {
            track_id,
            unit: TrackDelayUnit::Milliseconds,
            value_ms: 0.0,
            value_samples: 0,
            enabled: false,
            allow_pre_roll_borrow: false,
        }
    }

    pub fn from_ms(track_id: TrackId, value_ms: f64, allow_pre_roll_borrow: bool) -> Self {
        Self {
            track_id,
            unit: TrackDelayUnit::Milliseconds,
            value_ms,
            value_samples: 0,
            enabled: true,
            allow_pre_roll_borrow,
        }
    }

    pub fn from_samples(
        track_id: TrackId,
        value_samples: i64,
        allow_pre_roll_borrow: bool,
    ) -> Self {
        Self {
            track_id,
            unit: TrackDelayUnit::Samples,
            value_ms: 0.0,
            value_samples,
            enabled: true,
            allow_pre_roll_borrow,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrackDelayLimits {
    pub max_positive_delay_ms: f64,
    pub max_negative_delay_ms: f64,
    pub max_positive_delay_samples: i64,
    pub max_negative_delay_samples: i64,
    pub max_total_pdc_budget_samples: u64,
    pub max_track_pre_read_samples: u64,
    pub max_pre_roll_window_samples: u64,
    pub max_tracks: usize,
}

impl Default for TrackDelayLimits {
    fn default() -> Self {
        Self {
            max_positive_delay_ms: DEFAULT_MAX_POSITIVE_DELAY_MS,
            max_negative_delay_ms: DEFAULT_MAX_NEGATIVE_DELAY_MS,
            max_positive_delay_samples: DEFAULT_MAX_POSITIVE_DELAY_SAMPLES,
            max_negative_delay_samples: DEFAULT_MAX_NEGATIVE_DELAY_SAMPLES,
            max_total_pdc_budget_samples: DEFAULT_MAX_TOTAL_PDC_BUDGET_SAMPLES,
            max_track_pre_read_samples: DEFAULT_MAX_TRACK_PRE_READ_SAMPLES,
            max_pre_roll_window_samples: DEFAULT_MAX_PRE_ROLL_WINDOW_SAMPLES,
            max_tracks: DEFAULT_MAX_TRACKS,
        }
    }
}

impl TrackDelayLimits {
    pub fn validate(&self) -> Result<(), TrackDelayError> {
        if !self.max_positive_delay_ms.is_finite() || self.max_positive_delay_ms < 0.0 {
            return Err(TrackDelayError::InvalidLimitConfig {
                detail: "正向毫秒偏移上限必须为非负有限数值".to_string(),
            });
        }
        if !self.max_negative_delay_ms.is_finite() || self.max_negative_delay_ms < 0.0 {
            return Err(TrackDelayError::InvalidLimitConfig {
                detail: "负向毫秒偏移上限必须为非负有限数值".to_string(),
            });
        }
        if self.max_positive_delay_samples < 0 || self.max_negative_delay_samples < 0 {
            return Err(TrackDelayError::InvalidLimitConfig {
                detail: "采样偏移上限必须为非负整数".to_string(),
            });
        }
        if self.max_total_pdc_budget_samples == 0 || self.max_tracks == 0 {
            return Err(TrackDelayError::InvalidLimitConfig {
                detail: "总补偿预算与最大轨道数必须大于零".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrackPdcInput {
    pub track_id: TrackId,
    pub plugin_pdc_samples: u64,
    pub bus_chain_pdc_samples: u64,
    pub delay_spec: TrackDelaySpec,
    pub clip_start_sample: u64,
    pub available_pre_roll_samples: u64,
    pub is_live_input_armed: bool,
    pub frozen: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrackOffsetEvaluation {
    pub track_id: TrackId,
    pub mode: TrackDelayMode,
    pub raw_offset_samples: i64,
    pub raw_offset_ms: f64,
    pub positive_delay_samples: u64,
    pub negative_pre_read_samples: u64,
    pub plugin_pdc_samples: u64,
    pub bus_chain_pdc_samples: u64,
    pub combined_pdc_demand_samples: u64,
    pub effective_read_start_sample: u64,
    pub borrowed_pre_roll_samples: u64,
    pub pre_roll_shortfall_samples: u64,
    pub live_monitor_conflict: bool,
    pub compensation_delay_samples: u64,
    pub within_track_pre_read_limit: bool,
    pub within_total_budget: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SessionPdcBudgetReport {
    pub sample_rate_hz: f64,
    pub max_session_pdc_samples: u64,
    pub total_budget_samples: u64,
    pub remaining_budget_samples: u64,
    pub utilization_ratio: f64,
    pub tracks: BTreeMap<TrackId, TrackOffsetEvaluation>,
    pub over_budget_tracks: BTreeSet<TrackId>,
    pub pre_read_limit_tracks: BTreeSet<TrackId>,
    pub live_conflict_tracks: BTreeSet<TrackId>,
    pub pre_roll_shortfall_tracks: BTreeSet<TrackId>,
    pub alignment_verified: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrackDelayError {
    InvalidSampleRate,
    InvalidLimitConfig {
        detail: String,
    },
    NonFiniteDelayValue {
        track_id: TrackId,
    },
    TrackIdMismatch {
        expected: TrackId,
        actual: TrackId,
    },
    DuplicateTrack {
        track_id: TrackId,
    },
    TrackNotFound {
        track_id: TrackId,
    },
    TrackFrozen {
        track_id: TrackId,
    },
    TrackCapacityExceeded {
        max_tracks: usize,
    },
    DelayOutOfRange {
        track_id: TrackId,
        detail: String,
    },
    ArithmeticOverflow {
        detail: String,
    },
    LiveInputPreReadConflict {
        track_id: TrackId,
        requested_samples: u64,
    },
    PreRollShortfall {
        track_id: TrackId,
        shortfall_samples: u64,
    },
    PreReadLimitExceeded {
        track_id: TrackId,
        requested_samples: u64,
        limit_samples: u64,
    },
    PdcBudgetExceeded {
        required_samples: u64,
        budget_samples: u64,
    },
}

impl fmt::Display for TrackDelayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate => write!(f, "采样率必须为 8000 至 768000 赫兹之间的有限正数"),
            Self::InvalidLimitConfig { detail } => write!(f, "轨道延迟限制配置无效：{detail}"),
            Self::NonFiniteDelayValue { track_id } => {
                write!(f, "轨道 {} 的延迟参数包含非有限数值", track_id.get())
            }
            Self::TrackIdMismatch { expected, actual } => write!(
                f,
                "轨道编号不匹配：期望 {}，实际 {}",
                expected.get(),
                actual.get()
            ),
            Self::DuplicateTrack { track_id } => {
                write!(f, "轨道 {} 已注册，无法重复添加", track_id.get())
            }
            Self::TrackNotFound { track_id } => {
                write!(f, "未找到轨道 {}", track_id.get())
            }
            Self::TrackFrozen { track_id } => {
                write!(f, "轨道 {} 已冻结，无法修改时间偏移", track_id.get())
            }
            Self::TrackCapacityExceeded { max_tracks } => {
                write!(f, "超出单工程最大轨道数上限（{max_tracks}）")
            }
            Self::DelayOutOfRange { track_id, detail } => {
                write!(
                    f,
                    "轨道 {} 的时间偏移超出允许范围：{detail}",
                    track_id.get()
                )
            }
            Self::ArithmeticOverflow { detail } => write!(f, "延迟补偿计算发生溢出：{detail}"),
            Self::LiveInputPreReadConflict {
                track_id,
                requested_samples,
            } => write!(
                f,
                "轨道 {} 处于实时录音监听武装状态，不支持提前读取 {} 个采样点",
                track_id.get(),
                requested_samples
            ),
            Self::PreRollShortfall {
                track_id,
                shortfall_samples,
            } => write!(
                f,
                "轨道 {} 的预卷余量不足，仍缺少 {} 个采样点",
                track_id.get(),
                shortfall_samples
            ),
            Self::PreReadLimitExceeded {
                track_id,
                requested_samples,
                limit_samples,
            } => write!(
                f,
                "轨道 {} 的负延迟提前读取量 {} 超出单轨上限 {}",
                track_id.get(),
                requested_samples,
                limit_samples
            ),
            Self::PdcBudgetExceeded {
                required_samples,
                budget_samples,
            } => write!(
                f,
                "叠加后总延迟补偿需求 {} 超出工程预算上限 {}",
                required_samples, budget_samples
            ),
        }
    }
}

impl std::error::Error for TrackDelayError {}

pub fn validate_sample_rate(sample_rate_hz: f64) -> Result<f64, TrackDelayError> {
    if !sample_rate_hz.is_finite()
        || sample_rate_hz < MIN_SAMPLE_RATE_HZ
        || sample_rate_hz > MAX_SAMPLE_RATE_HZ
    {
        return Err(TrackDelayError::InvalidSampleRate);
    }
    Ok(sample_rate_hz)
}

pub fn ms_to_samples(delay_ms: f64, sample_rate_hz: f64) -> Result<i64, TrackDelayError> {
    let sr = validate_sample_rate(sample_rate_hz)?;
    if !delay_ms.is_finite() {
        return Err(TrackDelayError::NonFiniteDelayValue {
            track_id: TrackId(0),
        });
    }
    let raw = (delay_ms * sr / 1_000.0).round();
    if !raw.is_finite() || raw < i64::MIN as f64 || raw > i64::MAX as f64 {
        return Err(TrackDelayError::ArithmeticOverflow {
            detail: "毫秒转采样点结果超出整数范围".to_string(),
        });
    }
    Ok(raw as i64)
}

pub fn samples_to_ms(delay_samples: i64, sample_rate_hz: f64) -> Result<f64, TrackDelayError> {
    let sr = validate_sample_rate(sample_rate_hz)?;
    let ms = (delay_samples as f64) * 1_000.0 / sr;
    if !ms.is_finite() {
        return Err(TrackDelayError::ArithmeticOverflow {
            detail: "采样点转毫秒结果非有限".to_string(),
        });
    }
    Ok(ms)
}

pub fn resolve_effective_offset_samples(
    spec: &TrackDelaySpec,
    sample_rate_hz: f64,
    limits: &TrackDelayLimits,
) -> Result<i64, TrackDelayError> {
    let sr = validate_sample_rate(sample_rate_hz)?;
    limits.validate()?;
    if !spec.enabled {
        return Ok(0);
    }
    match spec.unit {
        TrackDelayUnit::Milliseconds => {
            if !spec.value_ms.is_finite() {
                return Err(TrackDelayError::NonFiniteDelayValue {
                    track_id: spec.track_id,
                });
            }
            if spec.value_ms > limits.max_positive_delay_ms {
                return Err(TrackDelayError::DelayOutOfRange {
                    track_id: spec.track_id,
                    detail: "超过正向毫秒上限".to_string(),
                });
            }
            if spec.value_ms < -limits.max_negative_delay_ms {
                return Err(TrackDelayError::DelayOutOfRange {
                    track_id: spec.track_id,
                    detail: "超过负向毫秒上限".to_string(),
                });
            }
            let samples = ms_to_samples(spec.value_ms, sr)?;
            if samples > limits.max_positive_delay_samples {
                return Err(TrackDelayError::DelayOutOfRange {
                    track_id: spec.track_id,
                    detail: "换算后超过正向采样上限".to_string(),
                });
            }
            if samples < -limits.max_negative_delay_samples {
                return Err(TrackDelayError::DelayOutOfRange {
                    track_id: spec.track_id,
                    detail: "换算后超过负向采样上限".to_string(),
                });
            }
            Ok(samples)
        }
        TrackDelayUnit::Samples => {
            if spec.value_samples > limits.max_positive_delay_samples {
                return Err(TrackDelayError::DelayOutOfRange {
                    track_id: spec.track_id,
                    detail: "超过正向采样上限".to_string(),
                });
            }
            if spec.value_samples < -limits.max_negative_delay_samples {
                return Err(TrackDelayError::DelayOutOfRange {
                    track_id: spec.track_id,
                    detail: "超过负向采样上限".to_string(),
                });
            }
            Ok(spec.value_samples)
        }
    }
}

pub struct TrackDelayBudgetPlanner {
    sample_rate_hz: f64,
    limits: TrackDelayLimits,
    tracks: BTreeMap<TrackId, TrackPdcInput>,
}

impl TrackDelayBudgetPlanner {
    pub fn new(sample_rate_hz: f64, limits: TrackDelayLimits) -> Result<Self, TrackDelayError> {
        let sr = validate_sample_rate(sample_rate_hz)?;
        limits.validate()?;
        Ok(Self {
            sample_rate_hz: sr,
            limits,
            tracks: BTreeMap::new(),
        })
    }

    pub fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    pub fn limits(&self) -> &TrackDelayLimits {
        &self.limits
    }

    pub fn track_count(&self) -> usize {
        self.tracks.len()
    }

    pub fn set_sample_rate(&mut self, sample_rate_hz: f64) -> Result<(), TrackDelayError> {
        let sr = validate_sample_rate(sample_rate_hz)?;
        self.sample_rate_hz = sr;
        Ok(())
    }

    pub fn register_track(&mut self, input: TrackPdcInput) -> Result<(), TrackDelayError> {
        if input.track_id != input.delay_spec.track_id {
            return Err(TrackDelayError::TrackIdMismatch {
                expected: input.track_id,
                actual: input.delay_spec.track_id,
            });
        }
        if self.tracks.contains_key(&input.track_id) {
            return Err(TrackDelayError::DuplicateTrack {
                track_id: input.track_id,
            });
        }
        if self.tracks.len() >= self.limits.max_tracks {
            return Err(TrackDelayError::TrackCapacityExceeded {
                max_tracks: self.limits.max_tracks,
            });
        }
        let _ =
            resolve_effective_offset_samples(&input.delay_spec, self.sample_rate_hz, &self.limits)?;
        self.tracks.insert(input.track_id, input);
        Ok(())
    }

    pub fn update_track_delay(
        &mut self,
        track_id: TrackId,
        spec: TrackDelaySpec,
    ) -> Result<(), TrackDelayError> {
        if track_id != spec.track_id {
            return Err(TrackDelayError::TrackIdMismatch {
                expected: track_id,
                actual: spec.track_id,
            });
        }
        let Some(existing) = self.tracks.get_mut(&track_id) else {
            return Err(TrackDelayError::TrackNotFound { track_id });
        };
        if existing.frozen {
            return Err(TrackDelayError::TrackFrozen { track_id });
        }
        let _ = resolve_effective_offset_samples(&spec, self.sample_rate_hz, &self.limits)?;
        existing.delay_spec = spec;
        Ok(())
    }

    pub fn remove_track(&mut self, track_id: TrackId) -> Result<TrackPdcInput, TrackDelayError> {
        self.tracks
            .remove(&track_id)
            .ok_or(TrackDelayError::TrackNotFound { track_id })
    }

    pub fn evaluate_track(
        &self,
        track_id: TrackId,
    ) -> Result<TrackOffsetEvaluation, TrackDelayError> {
        let Some(input) = self.tracks.get(&track_id) else {
            return Err(TrackDelayError::TrackNotFound { track_id });
        };
        self.evaluate_input(input)
    }

    pub fn evaluate_session(&self) -> Result<SessionPdcBudgetReport, TrackDelayError> {
        let mut evaluations = BTreeMap::new();
        let mut max_session_pdc_samples = 0_u64;

        for (track_id, input) in &self.tracks {
            let eval = self.evaluate_input(input)?;
            if eval.combined_pdc_demand_samples > max_session_pdc_samples {
                max_session_pdc_samples = eval.combined_pdc_demand_samples;
            }
            evaluations.insert(*track_id, eval);
        }

        let mut over_budget_tracks = BTreeSet::new();
        let mut pre_read_limit_tracks = BTreeSet::new();
        let mut live_conflict_tracks = BTreeSet::new();
        let mut pre_roll_shortfall_tracks = BTreeSet::new();
        let mut alignment_verified = true;

        for (track_id, eval) in &mut evaluations {
            let comp = max_session_pdc_samples
                .checked_sub(eval.combined_pdc_demand_samples)
                .ok_or_else(|| TrackDelayError::ArithmeticOverflow {
                    detail: "对齐补偿差值计算下溢".to_string(),
                })?;
            eval.compensation_delay_samples = comp;
            let aligned_total = eval
                .combined_pdc_demand_samples
                .checked_add(eval.compensation_delay_samples)
                .ok_or_else(|| TrackDelayError::ArithmeticOverflow {
                    detail: "对齐校验总延迟溢出".to_string(),
                })?;
            if aligned_total != max_session_pdc_samples {
                alignment_verified = false;
            }
            eval.within_total_budget =
                eval.combined_pdc_demand_samples <= self.limits.max_total_pdc_budget_samples;
            if !eval.within_total_budget {
                over_budget_tracks.insert(*track_id);
            }
            if !eval.within_track_pre_read_limit {
                pre_read_limit_tracks.insert(*track_id);
            }
            if eval.live_monitor_conflict {
                live_conflict_tracks.insert(*track_id);
            }
            if eval.pre_roll_shortfall_samples > 0 {
                pre_roll_shortfall_tracks.insert(*track_id);
            }
        }

        let total_budget_samples = self.limits.max_total_pdc_budget_samples;
        let remaining_budget_samples = total_budget_samples.saturating_sub(max_session_pdc_samples);
        let utilization_ratio = (max_session_pdc_samples as f64) / (total_budget_samples as f64);

        Ok(SessionPdcBudgetReport {
            sample_rate_hz: self.sample_rate_hz,
            max_session_pdc_samples,
            total_budget_samples,
            remaining_budget_samples,
            utilization_ratio,
            tracks: evaluations,
            over_budget_tracks,
            pre_read_limit_tracks,
            live_conflict_tracks,
            pre_roll_shortfall_tracks,
            alignment_verified,
        })
    }

    pub fn validate_session_strict(&self) -> Result<SessionPdcBudgetReport, TrackDelayError> {
        let report = self.evaluate_session()?;
        if let Some(track_id) = report.live_conflict_tracks.iter().next().copied() {
            let requested_samples = report
                .tracks
                .get(&track_id)
                .map(|e| e.negative_pre_read_samples)
                .unwrap_or(0);
            return Err(TrackDelayError::LiveInputPreReadConflict {
                track_id,
                requested_samples,
            });
        }
        if let Some(track_id) = report.pre_read_limit_tracks.iter().next().copied() {
            let requested_samples = report
                .tracks
                .get(&track_id)
                .map(|e| e.negative_pre_read_samples)
                .unwrap_or(0);
            return Err(TrackDelayError::PreReadLimitExceeded {
                track_id,
                requested_samples,
                limit_samples: self.limits.max_track_pre_read_samples,
            });
        }
        if let Some(track_id) = report.pre_roll_shortfall_tracks.iter().next().copied() {
            let shortfall_samples = report
                .tracks
                .get(&track_id)
                .map(|e| e.pre_roll_shortfall_samples)
                .unwrap_or(0);
            return Err(TrackDelayError::PreRollShortfall {
                track_id,
                shortfall_samples,
            });
        }
        if report.max_session_pdc_samples > report.total_budget_samples {
            return Err(TrackDelayError::PdcBudgetExceeded {
                required_samples: report.max_session_pdc_samples,
                budget_samples: report.total_budget_samples,
            });
        }
        Ok(report)
    }

    pub fn compute_alignment_matrix(&self) -> Result<BTreeMap<TrackId, u64>, TrackDelayError> {
        let report = self.evaluate_session()?;
        let mut matrix = BTreeMap::new();
        for (track_id, eval) in report.tracks {
            matrix.insert(track_id, eval.compensation_delay_samples);
        }
        Ok(matrix)
    }

    fn evaluate_input(
        &self,
        input: &TrackPdcInput,
    ) -> Result<TrackOffsetEvaluation, TrackDelayError> {
        let raw_offset_samples =
            resolve_effective_offset_samples(&input.delay_spec, self.sample_rate_hz, &self.limits)?;
        let raw_offset_ms = samples_to_ms(raw_offset_samples, self.sample_rate_hz)?;

        let (mode, positive_delay_samples, negative_pre_read_samples) = if raw_offset_samples > 0 {
            (TrackDelayMode::PositiveDelay, raw_offset_samples as u64, 0)
        } else if raw_offset_samples < 0 {
            (
                TrackDelayMode::NegativePreRead,
                0,
                raw_offset_samples.unsigned_abs(),
            )
        } else {
            (TrackDelayMode::Bypassed, 0, 0)
        };

        let base_pdc = input
            .plugin_pdc_samples
            .checked_add(input.bus_chain_pdc_samples)
            .ok_or_else(|| TrackDelayError::ArithmeticOverflow {
                detail: "插件与总线延迟累加溢出".to_string(),
            })?;
        let combined_pdc_demand_samples = base_pdc
            .checked_add(negative_pre_read_samples)
            .ok_or_else(|| TrackDelayError::ArithmeticOverflow {
                detail: "总延迟补偿与负延迟提前读取量累加溢出".to_string(),
            })?;

        let (effective_read_start_sample, borrowed_pre_roll_samples, pre_roll_shortfall_samples) =
            if input.clip_start_sample >= negative_pre_read_samples {
                (input.clip_start_sample - negative_pre_read_samples, 0, 0)
            } else {
                let deficit = negative_pre_read_samples - input.clip_start_sample;
                if input.delay_spec.allow_pre_roll_borrow {
                    let max_borrow = input
                        .available_pre_roll_samples
                        .min(self.limits.max_pre_roll_window_samples);
                    let borrowed = deficit.min(max_borrow);
                    let shortfall = deficit - borrowed;
                    (0, borrowed, shortfall)
                } else {
                    (0, 0, deficit)
                }
            };

        let live_monitor_conflict = input.is_live_input_armed && negative_pre_read_samples > 0;
        let within_track_pre_read_limit =
            negative_pre_read_samples <= self.limits.max_track_pre_read_samples;
        let within_total_budget =
            combined_pdc_demand_samples <= self.limits.max_total_pdc_budget_samples;

        Ok(TrackOffsetEvaluation {
            track_id: input.track_id,
            mode,
            raw_offset_samples,
            raw_offset_ms,
            positive_delay_samples,
            negative_pre_read_samples,
            plugin_pdc_samples: input.plugin_pdc_samples,
            bus_chain_pdc_samples: input.bus_chain_pdc_samples,
            combined_pdc_demand_samples,
            effective_read_start_sample,
            borrowed_pre_roll_samples,
            pre_roll_shortfall_samples,
            live_monitor_conflict,
            compensation_delay_samples: 0,
            within_track_pre_read_limit,
            within_total_budget,
        })
    }
}

#[cfg(test)]
mod tests;
