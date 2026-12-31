use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

const DEFAULT_P99_TO_P50_JITTER_RATIO_LIMIT: f64 = 3.0;
const DEFAULT_MAX_CONSECUTIVE_SWAP_DEFERRED: u32 = 3;
const DEFAULT_MAX_RSS_GROWTH_PERCENT: f64 = 5.0;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 768_000;
const MIN_BUFFER_FRAMES: u32 = 16;
const MAX_BUFFER_FRAMES: u32 = 8_192;
const FLOAT_TOLERANCE: f64 = 1e-9;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RtJitterBudgetError {
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidBufferFrames {
        buffer_frames: u32,
    },
    NonFiniteMetric {
        field: &'static str,
    },
    NegativeMetric {
        field: &'static str,
        value: String,
    },
    EmptySampleWindow,
    InvalidTrackCount {
        track_count: u32,
    },
    InconsistentBudgetOrdering {
        detail: String,
    },
    InvalidProfileName {
        name: String,
    },
    UnsupportedPreset {
        sample_rate_hz: u32,
        buffer_frames: u32,
    },
    InvalidDeadlineRatio {
        ratio: String,
    },
    InvalidPercentThreshold {
        field: &'static str,
        value: String,
    },
}

impl fmt::Display for RtJitterBudgetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率超出允许范围 [{MIN_SAMPLE_RATE_HZ}, {MAX_SAMPLE_RATE_HZ}] Hz: {sample_rate_hz}"
                )
            }
            Self::InvalidBufferFrames { buffer_frames } => {
                write!(
                    f,
                    "缓冲帧数超出允许范围 [{MIN_BUFFER_FRAMES}, {MAX_BUFFER_FRAMES}]: {buffer_frames}"
                )
            }
            Self::NonFiniteMetric { field } => {
                write!(f, "指标字段 `{field}` 包含非有限浮点数")
            }
            Self::NegativeMetric { field, value } => {
                write!(f, "指标字段 `{field}` 不得为负数: {value}")
            }
            Self::EmptySampleWindow => write!(f, "实时回调耗时采样窗口不能为空"),
            Self::InvalidTrackCount { track_count } => {
                write!(f, "不支持的轨数档位: {track_count}（仅支持 32 或 64）")
            }
            Self::InconsistentBudgetOrdering { detail } => {
                write!(f, "实时延迟预算约束顺序不一致: {detail}")
            }
            Self::InvalidProfileName { name } => {
                write!(f, "实时预算档位名称不能为空或仅含空白字符: `{name}`")
            }
            Self::UnsupportedPreset {
                sample_rate_hz,
                buffer_frames,
            } => {
                write!(
                    f,
                    "未找到对应的商业级实时基准档位: {sample_rate_hz} Hz / {buffer_frames} 帧"
                )
            }
            Self::InvalidDeadlineRatio { ratio } => {
                write!(f, "实时因子上限必须在 (0, 1] 区间内: {ratio}")
            }
            Self::InvalidPercentThreshold { field, value } => {
                write!(f, "百分比阈值 `{field}` 必须在 [0, 100] 区间内: {value}")
            }
        }
    }
}

impl Error for RtJitterBudgetError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RtTrackTier {
    Tracks32,
    Tracks64,
}

impl RtTrackTier {
    pub fn track_count(self) -> u32 {
        match self {
            Self::Tracks32 => 32,
            Self::Tracks64 => 64,
        }
    }

    pub fn from_track_count(track_count: u32) -> Result<Self, RtJitterBudgetError> {
        match track_count {
            32 => Ok(Self::Tracks32),
            64 => Ok(Self::Tracks64),
            _ => Err(RtJitterBudgetError::InvalidTrackCount { track_count }),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct RtJitterProfile {
    pub name: String,
    pub sample_rate_hz: u32,
    pub buffer_frames: u32,
    pub hardware_period_us: f64,
    pub rtf_32_limit: f64,
    pub rtf_64_limit: f64,
    pub p99_us_limit_64: f64,
    pub max_us_limit_64: f64,
    pub p99_to_p50_jitter_ratio_limit: f64,
    pub max_consecutive_swap_deferred: u32,
    pub max_xrun_count: u32,
    pub max_nan_inf_count: u64,
    pub max_rss_growth_percent: f64,
}

impl RtJitterProfile {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        name: String,
        sample_rate_hz: u32,
        buffer_frames: u32,
        hardware_period_us: f64,
        rtf_32_limit: f64,
        rtf_64_limit: f64,
        p99_us_limit_64: f64,
        max_us_limit_64: f64,
        p99_to_p50_jitter_ratio_limit: f64,
        max_consecutive_swap_deferred: u32,
        max_xrun_count: u32,
        max_nan_inf_count: u64,
        max_rss_growth_percent: f64,
    ) -> Result<Self, RtJitterBudgetError> {
        if name.trim().is_empty() {
            return Err(RtJitterBudgetError::InvalidProfileName { name });
        }
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
            return Err(RtJitterBudgetError::InvalidSampleRate { sample_rate_hz });
        }
        if !(MIN_BUFFER_FRAMES..=MAX_BUFFER_FRAMES).contains(&buffer_frames) {
            return Err(RtJitterBudgetError::InvalidBufferFrames { buffer_frames });
        }
        require_positive_finite("hardware_period_us", hardware_period_us)?;
        require_positive_finite("rtf_32_limit", rtf_32_limit)?;
        require_positive_finite("rtf_64_limit", rtf_64_limit)?;
        require_positive_finite("p99_us_limit_64", p99_us_limit_64)?;
        require_positive_finite("max_us_limit_64", max_us_limit_64)?;
        require_positive_finite(
            "p99_to_p50_jitter_ratio_limit",
            p99_to_p50_jitter_ratio_limit,
        )?;
        require_finite("max_rss_growth_percent", max_rss_growth_percent)?;

        if rtf_32_limit > 1.0 + FLOAT_TOLERANCE {
            return Err(RtJitterBudgetError::InvalidDeadlineRatio {
                ratio: format!("{rtf_32_limit:.4}"),
            });
        }
        if rtf_64_limit > 1.0 + FLOAT_TOLERANCE {
            return Err(RtJitterBudgetError::InvalidDeadlineRatio {
                ratio: format!("{rtf_64_limit:.4}"),
            });
        }
        if rtf_32_limit > rtf_64_limit + FLOAT_TOLERANCE {
            return Err(RtJitterBudgetError::InconsistentBudgetOrdering {
                detail: format!(
                    "32 轨 RTF 上限 ({rtf_32_limit:.3}) 不得高于 64 轨 RTF 上限 ({rtf_64_limit:.3})"
                ),
            });
        }
        if p99_us_limit_64 > max_us_limit_64 + FLOAT_TOLERANCE {
            return Err(RtJitterBudgetError::InconsistentBudgetOrdering {
                detail: format!(
                    "64 轨 P99 上限 ({p99_us_limit_64:.1} µs) 不得高于最坏上限 ({max_us_limit_64:.1} µs)"
                ),
            });
        }
        if max_us_limit_64 > hardware_period_us + FLOAT_TOLERANCE {
            return Err(RtJitterBudgetError::InconsistentBudgetOrdering {
                detail: format!(
                    "64 轨最坏上限 ({max_us_limit_64:.1} µs) 不得超过硬件周期 ({hardware_period_us:.1} µs)"
                ),
            });
        }
        if !(0.0..=100.0).contains(&max_rss_growth_percent) {
            return Err(RtJitterBudgetError::InvalidPercentThreshold {
                field: "max_rss_growth_percent",
                value: format!("{max_rss_growth_percent:.2}"),
            });
        }

        Ok(Self {
            name,
            sample_rate_hz,
            buffer_frames,
            hardware_period_us,
            rtf_32_limit,
            rtf_64_limit,
            p99_us_limit_64,
            max_us_limit_64,
            p99_to_p50_jitter_ratio_limit,
            max_consecutive_swap_deferred,
            max_xrun_count,
            max_nan_inf_count,
            max_rss_growth_percent,
        })
    }

    pub fn computed_period_us(&self) -> f64 {
        (f64::from(self.buffer_frames) / f64::from(self.sample_rate_hz)) * 1_000_000.0
    }

    pub fn rtf_limit_for_tier(&self, tier: RtTrackTier) -> f64 {
        match tier {
            RtTrackTier::Tracks32 => self.rtf_32_limit,
            RtTrackTier::Tracks64 => self.rtf_64_limit,
        }
    }

    pub fn headroom_us_at_max(&self) -> f64 {
        (self.hardware_period_us - self.max_us_limit_64).max(0.0)
    }

    pub fn deadline_utilization_at_max(&self) -> f64 {
        self.max_us_limit_64 / self.hardware_period_us
    }
}

pub fn commercial_rt_jitter_profiles() -> Vec<RtJitterProfile> {
    let specs = [
        (
            "44.1kHz/128帧",
            44_100,
            128,
            2_902.0,
            0.25,
            0.45,
            1_350.0,
            1_900.0,
        ),
        (
            "48kHz/128帧",
            48_000,
            128,
            2_667.0,
            0.28,
            0.48,
            1_300.0,
            1_800.0,
        ),
        (
            "48kHz/64帧",
            48_000,
            64,
            1_333.0,
            0.32,
            0.55,
            780.0,
            1_000.0,
        ),
        (
            "96kHz/256帧",
            96_000,
            256,
            2_667.0,
            0.42,
            0.68,
            1_850.0,
            2_200.0,
        ),
        (
            "96kHz/128帧",
            96_000,
            128,
            1_333.0,
            0.45,
            0.72,
            960.0,
            1_120.0,
        ),
        ("96kHz/64帧", 96_000, 64, 667.0, 0.55, 0.80, 520.0, 580.0),
    ];

    let mut profiles = Vec::with_capacity(specs.len());
    for (name, sample_rate_hz, buffer_frames, period_us, rtf_32, rtf_64, p99_64, max_64) in specs {
        profiles.push(RtJitterProfile {
            name: name.to_string(),
            sample_rate_hz,
            buffer_frames,
            hardware_period_us: period_us,
            rtf_32_limit: rtf_32,
            rtf_64_limit: rtf_64,
            p99_us_limit_64: p99_64,
            max_us_limit_64: max_64,
            p99_to_p50_jitter_ratio_limit: DEFAULT_P99_TO_P50_JITTER_RATIO_LIMIT,
            max_consecutive_swap_deferred: DEFAULT_MAX_CONSECUTIVE_SWAP_DEFERRED,
            max_xrun_count: 0,
            max_nan_inf_count: 0,
            max_rss_growth_percent: DEFAULT_MAX_RSS_GROWTH_PERCENT,
        });
    }
    profiles
}

pub fn find_commercial_rt_profile(
    sample_rate_hz: u32,
    buffer_frames: u32,
) -> Result<RtJitterProfile, RtJitterBudgetError> {
    commercial_rt_jitter_profiles()
        .into_iter()
        .find(|p| p.sample_rate_hz == sample_rate_hz && p.buffer_frames == buffer_frames)
        .ok_or(RtJitterBudgetError::UnsupportedPreset {
            sample_rate_hz,
            buffer_frames,
        })
}

#[derive(Clone, Debug, PartialEq)]
pub struct RtCallbackSampleWindow {
    sorted_durations_us: Vec<f64>,
    mean_us: f64,
    std_dev_us: f64,
}

impl RtCallbackSampleWindow {
    pub fn from_durations_us(durations_us: &[f64]) -> Result<Self, RtJitterBudgetError> {
        if durations_us.is_empty() {
            return Err(RtJitterBudgetError::EmptySampleWindow);
        }
        let mut sorted = Vec::with_capacity(durations_us.len());
        let mut sum = 0.0;
        for &value in durations_us {
            require_non_negative_finite("callback_duration_us", value)?;
            sorted.push(value);
            sum += value;
        }
        sorted.sort_by(f64::total_cmp);

        let count_f = sorted.len() as f64;
        let mean_us = sum / count_f;
        let mut variance_sum = 0.0;
        for &value in &sorted {
            let diff = value - mean_us;
            variance_sum += diff * diff;
        }
        let std_dev_us = (variance_sum / count_f).sqrt();

        Ok(Self {
            sorted_durations_us: sorted,
            mean_us,
            std_dev_us,
        })
    }

    pub fn count(&self) -> usize {
        self.sorted_durations_us.len()
    }

    pub fn min_us(&self) -> f64 {
        self.sorted_durations_us.first().copied().unwrap_or(0.0)
    }

    pub fn max_us(&self) -> f64 {
        self.sorted_durations_us.last().copied().unwrap_or(0.0)
    }

    pub fn mean_us(&self) -> f64 {
        self.mean_us
    }

    pub fn std_dev_us(&self) -> f64 {
        self.std_dev_us
    }

    pub fn percentile_us(&self, quantile: f64) -> f64 {
        let len = self.sorted_durations_us.len();
        if len == 0 {
            return 0.0;
        }
        let clamped = quantile.clamp(0.0, 1.0);
        let scaled = clamped * ((len - 1) as f64);
        let lower_idx = scaled.floor() as usize;
        let upper_idx = scaled.ceil() as usize;
        let lower = self
            .sorted_durations_us
            .get(lower_idx)
            .copied()
            .unwrap_or(0.0);
        let upper = self
            .sorted_durations_us
            .get(upper_idx)
            .copied()
            .unwrap_or(lower);
        let weight = scaled - (lower_idx as f64);
        lower + (upper - lower) * weight
    }

    pub fn p50_us(&self) -> f64 {
        self.percentile_us(0.50)
    }

    pub fn p95_us(&self) -> f64 {
        self.percentile_us(0.95)
    }

    pub fn p99_us(&self) -> f64 {
        self.percentile_us(0.99)
    }

    pub fn p999_us(&self) -> f64 {
        self.percentile_us(0.999)
    }

    pub fn worst_case_jitter_us(&self) -> f64 {
        (self.max_us() - self.p50_us()).max(0.0)
    }

    pub fn p95_jitter_us(&self) -> f64 {
        (self.p95_us() - self.p50_us()).max(0.0)
    }

    pub fn p99_to_p50_ratio(&self) -> f64 {
        let p50 = self.p50_us();
        if p50 <= FLOAT_TOLERANCE {
            return if self.p99_us() <= FLOAT_TOLERANCE {
                1.0
            } else {
                f64::INFINITY
            };
        }
        self.p99_us() / p50
    }

    pub fn mean_rtf(&self, hardware_period_us: f64) -> Result<f64, RtJitterBudgetError> {
        require_positive_finite("hardware_period_us", hardware_period_us)?;
        Ok(self.mean_us / hardware_period_us)
    }

    pub fn peak_rtf(&self, hardware_period_us: f64) -> Result<f64, RtJitterBudgetError> {
        require_positive_finite("hardware_period_us", hardware_period_us)?;
        Ok(self.max_us() / hardware_period_us)
    }

    pub fn deadline_miss_count(&self, hardware_period_us: f64) -> Result<u32, RtJitterBudgetError> {
        require_positive_finite("hardware_period_us", hardware_period_us)?;
        let mut misses = 0u32;
        for &duration in &self.sorted_durations_us {
            if duration > hardware_period_us + FLOAT_TOLERANCE {
                misses = misses.saturating_add(1);
            }
        }
        Ok(misses)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct RtSafetyCounters {
    pub alloc_calls: u64,
    pub alloc_bytes: u64,
    pub dealloc_calls: u64,
    pub dealloc_bytes: u64,
    pub lock_contention_count: u64,
    pub xrun_count: u32,
    pub nan_inf_count: u64,
    pub clip_sample_count: u64,
    pub max_consecutive_swap_deferred: u32,
    pub rss_growth_percent: f64,
}

impl Default for RtSafetyCounters {
    fn default() -> Self {
        Self {
            alloc_calls: 0,
            alloc_bytes: 0,
            dealloc_calls: 0,
            dealloc_bytes: 0,
            lock_contention_count: 0,
            xrun_count: 0,
            nan_inf_count: 0,
            clip_sample_count: 0,
            max_consecutive_swap_deferred: 0,
            rss_growth_percent: 0.0,
        }
    }
}

impl RtSafetyCounters {
    pub fn validate(&self) -> Result<(), RtJitterBudgetError> {
        require_finite("rss_growth_percent", self.rss_growth_percent)?;
        Ok(())
    }

    pub fn is_zero_alloc_clean(&self) -> bool {
        self.alloc_calls == 0
            && self.alloc_bytes == 0
            && self.dealloc_calls == 0
            && self.dealloc_bytes == 0
    }

    pub fn is_numeric_clean(&self) -> bool {
        self.nan_inf_count == 0 && self.clip_sample_count == 0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RtViolationCode {
    MeanRtfExceeded,
    P99LatencyExceeded,
    WorstCaseLatencyExceeded,
    JitterRatioExceeded,
    XRunDetected,
    HeapAllocationDetected,
    LockContentionDetected,
    SwapBackpressureExceeded,
    NonFiniteAudioSampleDetected,
    ClipSampleDetected,
    RssGrowthExceeded,
}

impl RtViolationCode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::MeanRtfExceeded => "平均实时因子超限",
            Self::P99LatencyExceeded => "P99 回调延迟超限",
            Self::WorstCaseLatencyExceeded => "最坏回调延迟超限",
            Self::JitterRatioExceeded => "P99/P50 抖动比超限",
            Self::XRunDetected => "音频欠载/超载超限",
            Self::HeapAllocationDetected => "音频线程检测到堆分配或释放",
            Self::LockContentionDetected => "音频线程检测到锁争用",
            Self::SwapBackpressureExceeded => "连续计划切换推迟周期超限",
            Self::NonFiniteAudioSampleDetected => "检测到非有限音频采样值",
            Self::ClipSampleDetected => "检测到削波采样点",
            Self::RssGrowthExceeded => "长时运行 RSS 内存增长超限",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RtViolation {
    pub code: RtViolationCode,
    pub message: String,
    pub measured: String,
    pub limit: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RtJitterVerdict {
    Pass,
    Fail,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RtJitterEvaluationReport {
    pub profile_name: String,
    pub track_tier: RtTrackTier,
    pub verdict: RtJitterVerdict,
    pub sample_count: usize,
    pub p50_us: f64,
    pub p95_us: f64,
    pub p99_us: f64,
    pub max_us: f64,
    pub mean_rtf: f64,
    pub peak_rtf: f64,
    pub worst_case_jitter_us: f64,
    pub p99_to_p50_ratio: f64,
    pub deadline_miss_count: u32,
    pub margin_to_max_us: f64,
    pub violations: Vec<RtViolation>,
    pub violation_counts_by_code: BTreeMap<RtViolationCode, usize>,
}

impl RtJitterEvaluationReport {
    pub fn passed(&self) -> bool {
        self.verdict == RtJitterVerdict::Pass
    }

    pub fn summary_zh(&self) -> String {
        let status = if self.passed() { "通过" } else { "失败" };
        format!(
            "[{}] {} ({} 轨): P50={:.1}µs P99={:.1}µs Max={:.1}µs RTF={:.3} 抖动={:.1}µs 违规={} 项",
            status,
            self.profile_name,
            self.track_tier.track_count(),
            self.p50_us,
            self.p99_us,
            self.max_us,
            self.mean_rtf,
            self.worst_case_jitter_us,
            self.violations.len()
        )
    }
}

pub fn evaluate_rt_jitter_budget(
    profile: &RtJitterProfile,
    tier: RtTrackTier,
    window: &RtCallbackSampleWindow,
    safety: &RtSafetyCounters,
) -> Result<RtJitterEvaluationReport, RtJitterBudgetError> {
    safety.validate()?;

    let p50_us = window.p50_us();
    let p95_us = window.p95_us();
    let p99_us = window.p99_us();
    let max_us = window.max_us();
    let mean_rtf = window.mean_rtf(profile.hardware_period_us)?;
    let peak_rtf = window.peak_rtf(profile.hardware_period_us)?;
    let worst_case_jitter_us = window.worst_case_jitter_us();
    let p99_to_p50_ratio = window.p99_to_p50_ratio();
    let deadline_miss_count = window.deadline_miss_count(profile.hardware_period_us)?;
    let margin_to_max_us = profile.max_us_limit_64 - max_us;

    let mut violations = Vec::new();

    let rtf_limit = profile.rtf_limit_for_tier(tier);
    if mean_rtf > rtf_limit + FLOAT_TOLERANCE {
        record_violation(
            &mut violations,
            RtViolationCode::MeanRtfExceeded,
            format!(
                "{} 轨平均实时因子 {:.4} 超过上限 {:.4}",
                tier.track_count(),
                mean_rtf,
                rtf_limit
            ),
            format!("{mean_rtf:.4}"),
            format!("{rtf_limit:.4}"),
        );
    }

    if p99_us > profile.p99_us_limit_64 + FLOAT_TOLERANCE {
        record_violation(
            &mut violations,
            RtViolationCode::P99LatencyExceeded,
            format!(
                "P99 回调耗时 {:.1} µs 超过上限 {:.1} µs",
                p99_us, profile.p99_us_limit_64
            ),
            format!("{p99_us:.1} µs"),
            format!("{:.1} µs", profile.p99_us_limit_64),
        );
    }

    if max_us > profile.max_us_limit_64 + FLOAT_TOLERANCE {
        record_violation(
            &mut violations,
            RtViolationCode::WorstCaseLatencyExceeded,
            format!(
                "最坏回调耗时 {:.1} µs 超过上限 {:.1} µs",
                max_us, profile.max_us_limit_64
            ),
            format!("{max_us:.1} µs"),
            format!("{:.1} µs", profile.max_us_limit_64),
        );
    }

    if p99_to_p50_ratio > profile.p99_to_p50_jitter_ratio_limit + FLOAT_TOLERANCE {
        let ratio_text = if p99_to_p50_ratio.is_finite() {
            format!("{p99_to_p50_ratio:.3}")
        } else {
            "无穷大".to_string()
        };
        record_violation(
            &mut violations,
            RtViolationCode::JitterRatioExceeded,
            format!(
                "P99/P50 抖动比 {ratio_text} 超过上限 {:.3}",
                profile.p99_to_p50_jitter_ratio_limit
            ),
            ratio_text,
            format!("{:.3}", profile.p99_to_p50_jitter_ratio_limit),
        );
    }

    if safety.xrun_count > profile.max_xrun_count {
        record_violation(
            &mut violations,
            RtViolationCode::XRunDetected,
            format!(
                "检测到 {} 次 XRun，超过允许上限 {}",
                safety.xrun_count, profile.max_xrun_count
            ),
            safety.xrun_count.to_string(),
            profile.max_xrun_count.to_string(),
        );
    }

    if !safety.is_zero_alloc_clean() {
        record_violation(
            &mut violations,
            RtViolationCode::HeapAllocationDetected,
            format!(
                "实时回调违反零分配契约: alloc={} 次/{} 字节, dealloc={} 次/{} 字节",
                safety.alloc_calls, safety.alloc_bytes, safety.dealloc_calls, safety.dealloc_bytes
            ),
            format!(
                "alloc:{}/dealloc:{}",
                safety.alloc_calls, safety.dealloc_calls
            ),
            "0".to_string(),
        );
    }

    if safety.lock_contention_count > 0 {
        record_violation(
            &mut violations,
            RtViolationCode::LockContentionDetected,
            format!("实时回调检测到 {} 次锁争用", safety.lock_contention_count),
            safety.lock_contention_count.to_string(),
            "0".to_string(),
        );
    }

    if safety.max_consecutive_swap_deferred > profile.max_consecutive_swap_deferred {
        record_violation(
            &mut violations,
            RtViolationCode::SwapBackpressureExceeded,
            format!(
                "连续计划切换推迟 {} 个周期，超过阈值 {}",
                safety.max_consecutive_swap_deferred, profile.max_consecutive_swap_deferred
            ),
            safety.max_consecutive_swap_deferred.to_string(),
            profile.max_consecutive_swap_deferred.to_string(),
        );
    }

    if safety.nan_inf_count > profile.max_nan_inf_count {
        record_violation(
            &mut violations,
            RtViolationCode::NonFiniteAudioSampleDetected,
            format!(
                "检测到 {} 个 NaN/Inf 采样点，超过允许上限 {}",
                safety.nan_inf_count, profile.max_nan_inf_count
            ),
            safety.nan_inf_count.to_string(),
            profile.max_nan_inf_count.to_string(),
        );
    }

    if safety.clip_sample_count > 0 {
        record_violation(
            &mut violations,
            RtViolationCode::ClipSampleDetected,
            format!("检测到 {} 个削波采样点", safety.clip_sample_count),
            safety.clip_sample_count.to_string(),
            "0".to_string(),
        );
    }

    if safety.rss_growth_percent > profile.max_rss_growth_percent + FLOAT_TOLERANCE {
        record_violation(
            &mut violations,
            RtViolationCode::RssGrowthExceeded,
            format!(
                "RSS 驻留内存增长 {:.2}% 超过上限 {:.2}%",
                safety.rss_growth_percent, profile.max_rss_growth_percent
            ),
            format!("{:.2}%", safety.rss_growth_percent),
            format!("{:.2}%", profile.max_rss_growth_percent),
        );
    }

    let mut violation_counts_by_code = BTreeMap::new();
    for item in &violations {
        let entry = violation_counts_by_code.entry(item.code).or_insert(0usize);
        *entry += 1;
    }

    let verdict = if violations.is_empty() {
        RtJitterVerdict::Pass
    } else {
        RtJitterVerdict::Fail
    };

    Ok(RtJitterEvaluationReport {
        profile_name: profile.name.clone(),
        track_tier: tier,
        verdict,
        sample_count: window.count(),
        p50_us,
        p95_us,
        p99_us,
        max_us,
        mean_rtf,
        peak_rtf,
        worst_case_jitter_us,
        p99_to_p50_ratio,
        deadline_miss_count,
        margin_to_max_us,
        violations,
        violation_counts_by_code,
    })
}

#[derive(Clone, Debug, PartialEq)]
pub struct RtJitterObservation {
    pub sample_rate_hz: u32,
    pub buffer_frames: u32,
    pub track_tier: RtTrackTier,
    pub window: RtCallbackSampleWindow,
    pub safety: RtSafetyCounters,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RtJitterMatrixReport {
    pub reports: Vec<RtJitterEvaluationReport>,
    pub pass_count: usize,
    pub fail_count: usize,
    pub violation_totals: BTreeMap<RtViolationCode, usize>,
}

impl RtJitterMatrixReport {
    pub fn all_passed(&self) -> bool {
        self.fail_count == 0
    }
}

pub fn evaluate_commercial_matrix(
    observations: &[RtJitterObservation],
) -> Result<RtJitterMatrixReport, RtJitterBudgetError> {
    let mut reports = Vec::with_capacity(observations.len());
    let mut pass_count = 0usize;
    let mut fail_count = 0usize;
    let mut violation_totals = BTreeMap::new();

    for obs in observations {
        let profile = find_commercial_rt_profile(obs.sample_rate_hz, obs.buffer_frames)?;
        let report = evaluate_rt_jitter_budget(&profile, obs.track_tier, &obs.window, &obs.safety)?;
        if report.passed() {
            pass_count += 1;
        } else {
            fail_count += 1;
        }
        for (&code, &count) in &report.violation_counts_by_code {
            let total = violation_totals.entry(code).or_insert(0usize);
            *total += count;
        }
        reports.push(report);
    }

    Ok(RtJitterMatrixReport {
        reports,
        pass_count,
        fail_count,
        violation_totals,
    })
}

fn record_violation(
    violations: &mut Vec<RtViolation>,
    code: RtViolationCode,
    message: String,
    measured: String,
    limit: String,
) {
    violations.push(RtViolation {
        code,
        message,
        measured,
        limit,
    });
}

fn require_finite(field: &'static str, value: f64) -> Result<(), RtJitterBudgetError> {
    if !value.is_finite() {
        return Err(RtJitterBudgetError::NonFiniteMetric { field });
    }
    Ok(())
}

fn require_non_negative_finite(field: &'static str, value: f64) -> Result<(), RtJitterBudgetError> {
    require_finite(field, value)?;
    if value < 0.0 {
        return Err(RtJitterBudgetError::NegativeMetric {
            field,
            value: format!("{value:.4}"),
        });
    }
    Ok(())
}

fn require_positive_finite(field: &'static str, value: f64) -> Result<(), RtJitterBudgetError> {
    require_non_negative_finite(field, value)?;
    if value <= FLOAT_TOLERANCE {
        return Err(RtJitterBudgetError::InconsistentBudgetOrdering {
            detail: format!("字段 `{field}` 必须大于 0"),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests;
