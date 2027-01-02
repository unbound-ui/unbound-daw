use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::PI;
use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum BypassSpecError {
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidChannelCount {
        channel_count: usize,
    },
    InvalidCrossfadeLength {
        samples: usize,
    },
    LatencyExceedsCapacity {
        requested: usize,
        max_capacity: usize,
    },
    InvalidTailThresholdDb {
        threshold_db: f64,
    },
    InvalidTailDrainWindow {
        min_quiet_samples: usize,
        max_drain_samples: usize,
    },
    InvalidRmsWindow {
        rms_window_samples: usize,
    },
    InvalidLatencyMorphLength {
        samples: usize,
    },
    InvalidClickStepLimit {
        limit: f64,
    },
    ChannelCountMismatch {
        actual: usize,
        target: usize,
    },
    ChannelBufferLengthMismatch {
        channel_index: usize,
        actual: usize,
        target: usize,
    },
    NonFiniteSample {
        channel_index: usize,
        frame_index: usize,
    },
    EmptyBlock,
    EmptySlotId,
    DuplicateSlotId {
        slot_id: String,
    },
    SlotNotFound {
        slot_id: String,
    },
}

impl fmt::Display for BypassSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率非法：{} Hz，必须在 8000 至 768000 Hz 之间",
                    sample_rate_hz
                )
            }
            Self::InvalidChannelCount { channel_count } => {
                write!(f, "声道数非法：{}，必须在 1 至 64 之间", channel_count)
            }
            Self::InvalidCrossfadeLength { samples } => {
                write!(f, "交叉淡变采样长度非法：{}，必须至少为 1 采样", samples)
            }
            Self::LatencyExceedsCapacity {
                requested,
                max_capacity,
            } => {
                write!(
                    f,
                    "插件报告延迟 {} 采样超出干路延迟线最大容量 {} 采样",
                    requested, max_capacity
                )
            }
            Self::InvalidTailThresholdDb { threshold_db } => {
                write!(
                    f,
                    "尾音排空能量阈值非法：{:.2} dBFS，必须为有限值且位于 -160.0 至 0.0 dBFS 之间",
                    threshold_db
                )
            }
            Self::InvalidTailDrainWindow {
                min_quiet_samples,
                max_drain_samples,
            } => {
                write!(
                    f,
                    "尾音排空窗口非法：连续静音采样数 {} 必须至少为 1 且不超过最大排空上限 {}",
                    min_quiet_samples, max_drain_samples
                )
            }
            Self::InvalidRmsWindow { rms_window_samples } => {
                write!(
                    f,
                    "尾音 RMS 滑动窗口长度非法：{}，必须至少为 1 采样",
                    rms_window_samples
                )
            }
            Self::InvalidLatencyMorphLength { samples } => {
                write!(
                    f,
                    "延迟变更无缝过渡长度非法：{}，必须至少为 1 采样",
                    samples
                )
            }
            Self::InvalidClickStepLimit { limit } => {
                write!(f, "咔嗒声跳变审计阈值非法：{}，必须为正有限值", limit)
            }
            Self::ChannelCountMismatch { actual, target } => {
                write!(
                    f,
                    "音频块声道数不匹配：实际 {} 声道，目标 {} 声道",
                    actual, target
                )
            }
            Self::ChannelBufferLengthMismatch {
                channel_index,
                actual,
                target,
            } => {
                write!(
                    f,
                    "第 {} 声道缓冲区帧数不匹配：实际 {} 帧，目标 {} 帧",
                    channel_index, actual, target
                )
            }
            Self::NonFiniteSample {
                channel_index,
                frame_index,
            } => {
                write!(
                    f,
                    "检测到非有限浮点采样值：第 {} 声道第 {} 帧",
                    channel_index, frame_index
                )
            }
            Self::EmptyBlock => write!(f, "音频处理块帧数为 0，无法推进软旁路状态机"),
            Self::EmptySlotId => write!(f, "插件槽位标识不能为空白字符串"),
            Self::DuplicateSlotId { slot_id } => {
                write!(f, "插件槽位标识重复：{}", slot_id)
            }
            Self::SlotNotFound { slot_id } => {
                write!(f, "未找到指定的插件槽位：{}", slot_id)
            }
        }
    }
}

impl std::error::Error for BypassSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BypassState {
    Active,
    FadingToBypass,
    SuspendedBypass,
    FadingToActive,
}

impl BypassState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Active => "激活处理",
            Self::FadingToBypass => "淡出旁路",
            Self::SuspendedBypass => "完全休眠",
            Self::FadingToActive => "淡入恢复",
        }
    }

    pub fn requires_plugin_dsp(self) -> bool {
        !matches!(self, Self::SuspendedBypass)
    }

    pub fn is_stable(self) -> bool {
        matches!(self, Self::Active | Self::SuspendedBypass)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CrossfadeCurve {
    EqualPowerCosine,
    EqualPowerSqrt,
    Linear,
    RaisedCosine,
}

impl CrossfadeCurve {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::EqualPowerCosine => "等功率余弦",
            Self::EqualPowerSqrt => "等功率平方根",
            Self::Linear => "线性交叉淡变",
            Self::RaisedCosine => "升余弦平滑",
        }
    }

    pub fn is_equal_power(self) -> bool {
        matches!(self, Self::EqualPowerCosine | Self::EqualPowerSqrt)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LatencyTransitionMode {
    DualTapCrossfade,
    DeferUntilStable,
}

impl LatencyTransitionMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::DualTapCrossfade => "双抽头无缝交叉过渡",
            Self::DeferUntilStable => "等待旁路稳态后切换",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TailDrainOutcome {
    NotRequired,
    InProgress,
    DrainedBelowThreshold,
    ForcedByTimeout,
    AbortedByReactivation,
}

impl TailDrainOutcome {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::NotRequired => "无需尾音排空",
            Self::InProgress => "尾音排空中",
            Self::DrainedBelowThreshold => "低于阈值安全排空",
            Self::ForcedByTimeout => "达到最大排空上限强制休眠",
            Self::AbortedByReactivation => "因重新激活中止排空",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BypassTargetCommand {
    EngageBypass,
    EngageActive,
}

impl BypassTargetCommand {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::EngageBypass => "请求软旁路",
            Self::EngageActive => "请求恢复激活",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DiagnosticSeverity {
    Info,
    Warning,
    Critical,
}

impl DiagnosticSeverity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Info => "信息",
            Self::Warning => "警告",
            Self::Critical => "严重",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CrossfadeConfig {
    pub curve: CrossfadeCurve,
    pub fade_to_bypass_samples: usize,
    pub fade_to_active_samples: usize,
    pub click_step_limit: f64,
}

impl CrossfadeConfig {
    pub fn default_for_sample_rate(sample_rate_hz: u32) -> Self {
        let ten_ms = ((sample_rate_hz as u64) * 10 / 1000).max(16) as usize;
        Self {
            curve: CrossfadeCurve::EqualPowerCosine,
            fade_to_bypass_samples: ten_ms,
            fade_to_active_samples: ten_ms,
            click_step_limit: 0.25,
        }
    }

    pub fn validate(&self) -> Result<(), BypassSpecError> {
        if self.fade_to_bypass_samples == 0 {
            return Err(BypassSpecError::InvalidCrossfadeLength {
                samples: self.fade_to_bypass_samples,
            });
        }
        if self.fade_to_active_samples == 0 {
            return Err(BypassSpecError::InvalidCrossfadeLength {
                samples: self.fade_to_active_samples,
            });
        }
        if !self.click_step_limit.is_finite() || self.click_step_limit <= 0.0 {
            return Err(BypassSpecError::InvalidClickStepLimit {
                limit: self.click_step_limit,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TailDrainConfig {
    pub enabled: bool,
    pub threshold_db: f64,
    pub min_quiet_samples: usize,
    pub max_drain_samples: usize,
    pub rms_window_samples: usize,
}

impl TailDrainConfig {
    pub fn default_for_sample_rate(sample_rate_hz: u32) -> Self {
        let quiet = ((sample_rate_hz as u64) * 20 / 1000).max(32) as usize;
        let max_drain = ((sample_rate_hz as u64) * 2).max(quiet as u64) as usize;
        let rms_win = ((sample_rate_hz as u64) * 5 / 1000).max(16) as usize;
        Self {
            enabled: true,
            threshold_db: -72.0,
            min_quiet_samples: quiet,
            max_drain_samples: max_drain,
            rms_window_samples: rms_win,
        }
    }

    pub fn validate(&self) -> Result<(), BypassSpecError> {
        if !self.threshold_db.is_finite() || self.threshold_db < -160.0 || self.threshold_db > 0.0 {
            return Err(BypassSpecError::InvalidTailThresholdDb {
                threshold_db: self.threshold_db,
            });
        }
        if self.min_quiet_samples == 0 || self.min_quiet_samples > self.max_drain_samples {
            return Err(BypassSpecError::InvalidTailDrainWindow {
                min_quiet_samples: self.min_quiet_samples,
                max_drain_samples: self.max_drain_samples,
            });
        }
        if self.rms_window_samples == 0 {
            return Err(BypassSpecError::InvalidRmsWindow {
                rms_window_samples: self.rms_window_samples,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LatencyAlignConfig {
    pub initial_latency_samples: usize,
    pub max_latency_samples: usize,
    pub transition_mode: LatencyTransitionMode,
    pub morph_samples: usize,
}

impl LatencyAlignConfig {
    pub fn default_for_sample_rate(sample_rate_hz: u32, initial_latency_samples: usize) -> Self {
        let morph = ((sample_rate_hz as u64) * 8 / 1000).max(16) as usize;
        let max_cap = initial_latency_samples.max(4096);
        Self {
            initial_latency_samples,
            max_latency_samples: max_cap,
            transition_mode: LatencyTransitionMode::DualTapCrossfade,
            morph_samples: morph,
        }
    }

    pub fn validate(&self) -> Result<(), BypassSpecError> {
        if self.initial_latency_samples > self.max_latency_samples {
            return Err(BypassSpecError::LatencyExceedsCapacity {
                requested: self.initial_latency_samples,
                max_capacity: self.max_latency_samples,
            });
        }
        if self.morph_samples == 0 {
            return Err(BypassSpecError::InvalidLatencyMorphLength {
                samples: self.morph_samples,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SoftBypassSpecConfig {
    pub sample_rate_hz: u32,
    pub channel_count: usize,
    pub crossfade: CrossfadeConfig,
    pub tail_drain: TailDrainConfig,
    pub latency_align: LatencyAlignConfig,
}

impl SoftBypassSpecConfig {
    pub fn validate(&self) -> Result<(), BypassSpecError> {
        if self.sample_rate_hz < 8_000 || self.sample_rate_hz > 768_000 {
            return Err(BypassSpecError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if self.channel_count == 0 || self.channel_count > 64 {
            return Err(BypassSpecError::InvalidChannelCount {
                channel_count: self.channel_count,
            });
        }
        self.crossfade.validate()?;
        self.tail_drain.validate()?;
        self.latency_align.validate()?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrossfadeGains {
    pub wet_gain: f64,
    pub dry_gain: f64,
    pub power_sum: f64,
    pub amplitude_sum: f64,
}

pub fn compute_crossfade_gains(curve: CrossfadeCurve, progress: f64) -> CrossfadeGains {
    let clamped = progress.clamp(0.0, 1.0);
    let (wet_gain, dry_gain) = match curve {
        CrossfadeCurve::EqualPowerCosine => {
            let theta = clamped * (PI * 0.5);
            (theta.cos(), theta.sin())
        }
        CrossfadeCurve::EqualPowerSqrt => ((1.0 - clamped).sqrt(), clamped.sqrt()),
        CrossfadeCurve::Linear => (1.0 - clamped, clamped),
        CrossfadeCurve::RaisedCosine => {
            let dry = 0.5 * (1.0 - (clamped * PI).cos());
            (1.0 - dry, dry)
        }
    };
    CrossfadeGains {
        wet_gain,
        dry_gain,
        power_sum: wet_gain * wet_gain + dry_gain * dry_gain,
        amplitude_sum: wet_gain + dry_gain,
    }
}

pub fn linear_to_dbfs(amplitude: f64) -> f64 {
    let abs_val = amplitude.abs();
    if abs_val <= 1.0e-10 {
        -200.0
    } else {
        20.0 * abs_val.log10()
    }
}

pub fn dbfs_to_linear(db: f64) -> f64 {
    if db <= -200.0 {
        0.0
    } else {
        10.0_f64.powf(db / 20.0)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BypassDiagnostic {
    pub frame_index: u64,
    pub severity: DiagnosticSeverity,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StateTransitionRecord {
    pub frame_index: u64,
    pub from_state: BypassState,
    pub to_state: BypassState,
    pub crossfade_progress: f64,
    pub reason_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LatencyChangeRecord {
    pub frame_index: u64,
    pub previous_latency_samples: usize,
    pub target_latency_samples: usize,
    pub deferred: bool,
    pub morph_samples: usize,
    pub note_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DryDelayLine {
    channel_count: usize,
    max_latency_samples: usize,
    ring_len: usize,
    buffers: Vec<Vec<f64>>,
    write_pos: usize,
    active_latency_samples: usize,
    previous_latency_samples: usize,
    morph_remaining_samples: usize,
    morph_total_samples: usize,
    pending_latency_samples: Option<usize>,
    total_morph_events: usize,
}

impl DryDelayLine {
    pub fn new(
        channel_count: usize,
        initial_latency_samples: usize,
        max_latency_samples: usize,
    ) -> Result<Self, BypassSpecError> {
        if channel_count == 0 || channel_count > 64 {
            return Err(BypassSpecError::InvalidChannelCount { channel_count });
        }
        if initial_latency_samples > max_latency_samples {
            return Err(BypassSpecError::LatencyExceedsCapacity {
                requested: initial_latency_samples,
                max_capacity: max_latency_samples,
            });
        }
        let ring_len = max_latency_samples + 1;
        let buffers = vec![vec![0.0; ring_len]; channel_count];
        Ok(Self {
            channel_count,
            max_latency_samples,
            ring_len,
            buffers,
            write_pos: 0,
            active_latency_samples: initial_latency_samples,
            previous_latency_samples: initial_latency_samples,
            morph_remaining_samples: 0,
            morph_total_samples: 0,
            pending_latency_samples: None,
            total_morph_events: 0,
        })
    }

    pub fn active_latency_samples(&self) -> usize {
        self.active_latency_samples
    }

    pub fn max_latency_samples(&self) -> usize {
        self.max_latency_samples
    }

    pub fn pending_latency_samples(&self) -> Option<usize> {
        self.pending_latency_samples
    }

    pub fn is_morphing(&self) -> bool {
        self.morph_remaining_samples > 0
    }

    pub fn morph_remaining_samples(&self) -> usize {
        self.morph_remaining_samples
    }

    pub fn total_morph_events(&self) -> usize {
        self.total_morph_events
    }

    pub fn reset(&mut self) {
        for ch in &mut self.buffers {
            for sample in ch.iter_mut() {
                *sample = 0.0;
            }
        }
        self.write_pos = 0;
        self.previous_latency_samples = self.active_latency_samples;
        self.morph_remaining_samples = 0;
        self.morph_total_samples = 0;
        self.pending_latency_samples = None;
    }

    pub fn schedule_latency_change(
        &mut self,
        new_latency_samples: usize,
        morph_samples: usize,
        defer_change: bool,
        frame_index: u64,
    ) -> Result<LatencyChangeRecord, BypassSpecError> {
        if new_latency_samples > self.max_latency_samples {
            return Err(BypassSpecError::LatencyExceedsCapacity {
                requested: new_latency_samples,
                max_capacity: self.max_latency_samples,
            });
        }
        if morph_samples == 0 {
            return Err(BypassSpecError::InvalidLatencyMorphLength {
                samples: morph_samples,
            });
        }
        if new_latency_samples == self.active_latency_samples
            && self.pending_latency_samples.is_none()
        {
            return Ok(LatencyChangeRecord {
                frame_index,
                previous_latency_samples: self.active_latency_samples,
                target_latency_samples: new_latency_samples,
                deferred: false,
                morph_samples: 0,
                note_zh: String::from("插件报告延迟未变化，保持当前干路对齐抽头"),
            });
        }
        if defer_change {
            self.pending_latency_samples = Some(new_latency_samples);
            return Ok(LatencyChangeRecord {
                frame_index,
                previous_latency_samples: self.active_latency_samples,
                target_latency_samples: new_latency_samples,
                deferred: true,
                morph_samples,
                note_zh: format!(
                    "当前处于旁路交叉淡变期间，暂缓将干路延迟由 {} 采样切换至 {} 采样",
                    self.active_latency_samples, new_latency_samples
                ),
            });
        }
        let previous = self.active_latency_samples;
        self.previous_latency_samples = previous;
        self.active_latency_samples = new_latency_samples;
        self.morph_total_samples = morph_samples;
        self.morph_remaining_samples = morph_samples;
        self.pending_latency_samples = None;
        self.total_morph_events += 1;
        Ok(LatencyChangeRecord {
            frame_index,
            previous_latency_samples: previous,
            target_latency_samples: new_latency_samples,
            deferred: false,
            morph_samples,
            note_zh: format!(
                "启动干路双抽头无缝交叉过渡：由 {} 采样平滑对齐至 {} 采样（耗时 {} 采样）",
                previous, new_latency_samples, morph_samples
            ),
        })
    }

    pub fn flush_deferred_if_any(
        &mut self,
        morph_samples: usize,
        frame_index: u64,
    ) -> Result<Option<LatencyChangeRecord>, BypassSpecError> {
        if let Some(target_latency) = self.pending_latency_samples.take() {
            let record =
                self.schedule_latency_change(target_latency, morph_samples, false, frame_index)?;
            return Ok(Some(record));
        }
        Ok(None)
    }

    pub fn push_and_read_frame(&mut self, dry_frame: &[f64], out_aligned: &mut [f64]) {
        let count = self
            .channel_count
            .min(dry_frame.len())
            .min(out_aligned.len());
        let wp = self.write_pos;
        for ch in 0..count {
            self.buffers[ch][wp] = dry_frame[ch];
        }
        let new_read_idx = (wp + self.ring_len - self.active_latency_samples) % self.ring_len;
        if self.morph_remaining_samples > 0 && self.morph_total_samples > 0 {
            let old_read_idx = (wp + self.ring_len - self.previous_latency_samples) % self.ring_len;
            let done = self.morph_total_samples - self.morph_remaining_samples + 1;
            let progress = (done as f64) / (self.morph_total_samples as f64);
            let blend_new = 0.5 * (1.0 - (progress * PI).cos());
            let blend_old = 1.0 - blend_new;
            for ch in 0..count {
                let s_old = self.buffers[ch][old_read_idx];
                let s_new = self.buffers[ch][new_read_idx];
                out_aligned[ch] = s_old * blend_old + s_new * blend_new;
            }
            self.morph_remaining_samples -= 1;
            if self.morph_remaining_samples == 0 {
                self.previous_latency_samples = self.active_latency_samples;
            }
        } else {
            for ch in 0..count {
                out_aligned[ch] = self.buffers[ch][new_read_idx];
            }
        }
        self.write_pos = (wp + 1) % self.ring_len;
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TailDrainAudit {
    pub active: bool,
    pub outcome: TailDrainOutcome,
    pub drained_samples: usize,
    pub consecutive_quiet_samples: usize,
    pub peak_dbfs: f64,
    pub rms_dbfs: f64,
    pub threshold_db: f64,
    pub forced_timeout: bool,
}

#[derive(Debug, Clone, PartialEq)]
struct TailDrainMonitor {
    config: TailDrainConfig,
    threshold_linear: f64,
    active: bool,
    outcome: TailDrainOutcome,
    drained_samples: usize,
    consecutive_quiet_samples: usize,
    peak_abs: f64,
    rms_ring: Vec<f64>,
    rms_pos: usize,
    rms_filled: usize,
    rms_sum_sq: f64,
    last_rms_linear: f64,
}

impl TailDrainMonitor {
    fn new(config: TailDrainConfig) -> Self {
        let threshold_linear = dbfs_to_linear(config.threshold_db);
        let rms_ring = vec![0.0; config.rms_window_samples];
        Self {
            config,
            threshold_linear,
            active: false,
            outcome: TailDrainOutcome::NotRequired,
            drained_samples: 0,
            consecutive_quiet_samples: 0,
            peak_abs: 0.0,
            rms_ring,
            rms_pos: 0,
            rms_filled: 0,
            rms_sum_sq: 0.0,
            last_rms_linear: 0.0,
        }
    }

    fn begin(&mut self) {
        self.active = true;
        self.outcome = TailDrainOutcome::InProgress;
        self.drained_samples = 0;
        self.consecutive_quiet_samples = 0;
        self.peak_abs = 0.0;
        for v in &mut self.rms_ring {
            *v = 0.0;
        }
        self.rms_pos = 0;
        self.rms_filled = 0;
        self.rms_sum_sq = 0.0;
        self.last_rms_linear = 0.0;
    }

    fn abort_by_reactivation(&mut self) {
        if self.active {
            self.active = false;
            self.outcome = TailDrainOutcome::AbortedByReactivation;
        }
    }

    fn mark_not_required(&mut self) {
        self.active = false;
        self.outcome = TailDrainOutcome::NotRequired;
        self.drained_samples = 0;
        self.consecutive_quiet_samples = 0;
    }

    fn observe_wet_frame(&mut self, wet_frame: &[f64]) -> Option<TailDrainOutcome> {
        if !self.active {
            return None;
        }
        let mut frame_peak = 0.0_f64;
        let mut frame_energy_sq = 0.0_f64;
        for &s in wet_frame {
            let a = s.abs();
            if a > frame_peak {
                frame_peak = a;
            }
            frame_energy_sq += s * s;
        }
        let mean_sq = if wet_frame.is_empty() {
            0.0
        } else {
            frame_energy_sq / (wet_frame.len() as f64)
        };
        if frame_peak > self.peak_abs {
            self.peak_abs = frame_peak;
        }
        let evicted = self.rms_ring[self.rms_pos];
        self.rms_ring[self.rms_pos] = mean_sq;
        self.rms_pos = (self.rms_pos + 1) % self.rms_ring.len();
        if self.rms_filled < self.rms_ring.len() {
            self.rms_filled += 1;
        }
        self.rms_sum_sq = (self.rms_sum_sq + mean_sq - evicted).max(0.0);
        let denom = self.rms_filled.max(1) as f64;
        self.last_rms_linear = (self.rms_sum_sq / denom).sqrt();

        self.drained_samples += 1;
        if frame_peak <= self.threshold_linear && self.last_rms_linear <= self.threshold_linear {
            self.consecutive_quiet_samples += 1;
        } else {
            self.consecutive_quiet_samples = 0;
        }

        if self.consecutive_quiet_samples >= self.config.min_quiet_samples {
            self.active = false;
            self.outcome = TailDrainOutcome::DrainedBelowThreshold;
            return Some(self.outcome);
        }
        if self.drained_samples >= self.config.max_drain_samples {
            self.active = false;
            self.outcome = TailDrainOutcome::ForcedByTimeout;
            return Some(self.outcome);
        }
        None
    }

    fn audit(&self) -> TailDrainAudit {
        TailDrainAudit {
            active: self.active,
            outcome: self.outcome,
            drained_samples: self.drained_samples,
            consecutive_quiet_samples: self.consecutive_quiet_samples,
            peak_dbfs: linear_to_dbfs(self.peak_abs),
            rms_dbfs: linear_to_dbfs(self.last_rms_linear),
            threshold_db: self.config.threshold_db,
            forced_timeout: self.outcome == TailDrainOutcome::ForcedByTimeout,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BlockProcessSummary {
    pub output_channels: Vec<Vec<f64>>,
    pub ending_state: BypassState,
    pub ending_progress: f64,
    pub ending_gains: CrossfadeGains,
    pub should_run_plugin_dsp: bool,
    pub tail_drain_active: bool,
    pub latency_morphing_active: bool,
    pub active_latency_samples: usize,
    pub block_max_transition_step: f64,
    pub block_click_violations: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SlotBypassAudit {
    pub state: BypassState,
    pub state_label_zh: &'static str,
    pub crossfade_curve: CrossfadeCurve,
    pub crossfade_progress: f64,
    pub current_gains: CrossfadeGains,
    pub active_latency_samples: usize,
    pub pending_latency_samples: Option<usize>,
    pub latency_morphing: bool,
    pub total_latency_morphs: usize,
    pub tail_drain: TailDrainAudit,
    pub total_frames_processed: u64,
    pub dsp_active_frames: u64,
    pub dsp_suspended_frames: u64,
    pub dsp_sleep_ratio: f64,
    pub max_transition_step: f64,
    pub click_violations: usize,
    pub click_free_verified: bool,
    pub transition_count: usize,
    pub diagnostic_count: usize,
    pub digest_fnv1a64: u64,
}

#[derive(Debug, Clone)]
pub struct PluginSoftBypassProcessor {
    config: SoftBypassSpecConfig,
    state: BypassState,
    crossfade_progress: f64,
    dry_delay: DryDelayLine,
    tail_drain: TailDrainMonitor,
    total_frames_processed: u64,
    dsp_active_frames: u64,
    dsp_suspended_frames: u64,
    last_output_frame: Vec<f64>,
    has_last_output: bool,
    max_transition_step: f64,
    click_violations: usize,
    transitions: Vec<StateTransitionRecord>,
    latency_changes: Vec<LatencyChangeRecord>,
    diagnostics: Vec<BypassDiagnostic>,
}

impl PluginSoftBypassProcessor {
    pub fn new(config: SoftBypassSpecConfig) -> Result<Self, BypassSpecError> {
        config.validate()?;
        let dry_delay = DryDelayLine::new(
            config.channel_count,
            config.latency_align.initial_latency_samples,
            config.latency_align.max_latency_samples,
        )?;
        let tail_drain = TailDrainMonitor::new(config.tail_drain.clone());
        let last_output_frame = vec![0.0; config.channel_count];
        Ok(Self {
            config,
            state: BypassState::Active,
            crossfade_progress: 0.0,
            dry_delay,
            tail_drain,
            total_frames_processed: 0,
            dsp_active_frames: 0,
            dsp_suspended_frames: 0,
            last_output_frame,
            has_last_output: false,
            max_transition_step: 0.0,
            click_violations: 0,
            transitions: Vec::new(),
            latency_changes: Vec::new(),
            diagnostics: Vec::new(),
        })
    }

    pub fn config(&self) -> &SoftBypassSpecConfig {
        &self.config
    }

    pub fn state(&self) -> BypassState {
        self.state
    }

    pub fn crossfade_progress(&self) -> f64 {
        self.crossfade_progress
    }

    pub fn active_latency_samples(&self) -> usize {
        self.dry_delay.active_latency_samples()
    }

    pub fn pending_latency_samples(&self) -> Option<usize> {
        self.dry_delay.pending_latency_samples()
    }

    pub fn is_tail_draining(&self) -> bool {
        self.tail_drain.active
    }

    pub fn should_run_plugin_dsp(&self) -> bool {
        self.state.requires_plugin_dsp()
    }

    pub fn transitions(&self) -> &[StateTransitionRecord] {
        &self.transitions
    }

    pub fn latency_changes(&self) -> &[LatencyChangeRecord] {
        &self.latency_changes
    }

    pub fn diagnostics(&self) -> &[BypassDiagnostic] {
        &self.diagnostics
    }

    pub fn issue_command(&mut self, command: BypassTargetCommand) {
        match command {
            BypassTargetCommand::EngageBypass => self.request_bypass(),
            BypassTargetCommand::EngageActive => self.request_active(),
        }
    }

    pub fn request_bypass(&mut self) {
        match self.state {
            BypassState::Active => {
                self.record_transition(
                    BypassState::FadingToBypass,
                    String::from("由激活态进入淡出旁路交叉淡变"),
                );
            }
            BypassState::FadingToActive => {
                self.record_transition(
                    BypassState::FadingToBypass,
                    String::from("淡入恢复中途反向切换为淡出旁路，保持当前增益连续无跳变"),
                );
            }
            BypassState::FadingToBypass | BypassState::SuspendedBypass => {}
        }
    }

    pub fn request_active(&mut self) {
        match self.state {
            BypassState::SuspendedBypass => {
                self.record_transition(
                    BypassState::FadingToActive,
                    String::from("由完全休眠态唤醒插件并进入淡入恢复"),
                );
            }
            BypassState::FadingToBypass => {
                if self.tail_drain.active {
                    self.tail_drain.abort_by_reactivation();
                    self.push_diagnostic(
                        DiagnosticSeverity::Info,
                        String::from("尾音排空尚未结束即收到恢复指令，已中止排空并平滑淡入恢复"),
                    );
                }
                self.record_transition(
                    BypassState::FadingToActive,
                    String::from("淡出旁路中途反向切换为淡入恢复，保持当前增益连续无跳变"),
                );
            }
            BypassState::Active | BypassState::FadingToActive => {}
        }
    }

    pub fn report_plugin_latency(
        &mut self,
        new_latency_samples: usize,
    ) -> Result<LatencyChangeRecord, BypassSpecError> {
        let defer = matches!(
            self.config.latency_align.transition_mode,
            LatencyTransitionMode::DeferUntilStable
        ) && !self.state.is_stable();
        let record = self.dry_delay.schedule_latency_change(
            new_latency_samples,
            self.config.latency_align.morph_samples,
            defer,
            self.total_frames_processed,
        )?;
        self.latency_changes.push(record.clone());
        if record.deferred {
            self.push_diagnostic(DiagnosticSeverity::Info, record.note_zh.clone());
        } else if record.morph_samples > 0 {
            self.push_diagnostic(DiagnosticSeverity::Info, record.note_zh.clone());
        }
        Ok(record)
    }

    pub fn process_block(
        &mut self,
        dry_channels: &[Vec<f64>],
        wet_channels: &[Vec<f64>],
    ) -> Result<BlockProcessSummary, BypassSpecError> {
        let frame_count = self.validate_buffers(dry_channels, wet_channels)?;
        let ch_count = self.config.channel_count;
        let mut output_channels = vec![vec![0.0; frame_count]; ch_count];
        let mut dry_frame = vec![0.0; ch_count];
        let mut wet_frame = vec![0.0; ch_count];
        let mut aligned_dry = vec![0.0; ch_count];
        let mut out_frame = vec![0.0; ch_count];
        let mut block_max_step = 0.0_f64;
        let mut block_click_violations = 0_usize;

        let bypass_step = 1.0 / (self.config.crossfade.fade_to_bypass_samples as f64);
        let active_step = 1.0 / (self.config.crossfade.fade_to_active_samples as f64);

        for frame_idx in 0..frame_count {
            for ch in 0..ch_count {
                dry_frame[ch] = dry_channels[ch][frame_idx];
                wet_frame[ch] = wet_channels[ch][frame_idx];
            }
            let morphing_now = self.dry_delay.is_morphing();
            self.dry_delay
                .push_and_read_frame(&dry_frame, &mut aligned_dry);

            let in_transition = !self.state.is_stable() || morphing_now;
            match self.state {
                BypassState::Active => {
                    self.crossfade_progress = 0.0;
                    self.dsp_active_frames += 1;
                    for ch in 0..ch_count {
                        out_frame[ch] = wet_frame[ch];
                    }
                }
                BypassState::SuspendedBypass => {
                    self.crossfade_progress = 1.0;
                    self.dsp_suspended_frames += 1;
                    for ch in 0..ch_count {
                        out_frame[ch] = aligned_dry[ch];
                    }
                }
                BypassState::FadingToBypass => {
                    self.dsp_active_frames += 1;
                    if self.tail_drain.active {
                        for ch in 0..ch_count {
                            out_frame[ch] = aligned_dry[ch];
                        }
                        if let Some(outcome) = self.tail_drain.observe_wet_frame(&wet_frame) {
                            match outcome {
                                TailDrainOutcome::DrainedBelowThreshold => {
                                    self.record_transition(
                                        BypassState::SuspendedBypass,
                                        String::from(
                                            "尾音能量连续低于阈值，安全排空完成并进入完全休眠",
                                        ),
                                    );
                                }
                                TailDrainOutcome::ForcedByTimeout => {
                                    self.push_diagnostic(
                                        DiagnosticSeverity::Warning,
                                        format!(
                                            "尾音排空已达最大上限 {} 采样仍未完全衰减，已强制转入完全休眠",
                                            self.config.tail_drain.max_drain_samples
                                        ),
                                    );
                                    self.record_transition(
                                        BypassState::SuspendedBypass,
                                        String::from("尾音排空触发上限保护，强制进入完全休眠"),
                                    );
                                }
                                TailDrainOutcome::NotRequired
                                | TailDrainOutcome::InProgress
                                | TailDrainOutcome::AbortedByReactivation => {}
                            }
                        }
                    } else {
                        self.crossfade_progress = (self.crossfade_progress + bypass_step).min(1.0);
                        let gains = compute_crossfade_gains(
                            self.config.crossfade.curve,
                            self.crossfade_progress,
                        );
                        for ch in 0..ch_count {
                            out_frame[ch] =
                                wet_frame[ch] * gains.wet_gain + aligned_dry[ch] * gains.dry_gain;
                        }
                        if self.crossfade_progress >= 1.0 {
                            self.crossfade_progress = 1.0;
                            if self.config.tail_drain.enabled {
                                self.tail_drain.begin();
                                self.push_diagnostic(
                                    DiagnosticSeverity::Info,
                                    String::from(
                                        "湿路淡出归零，进入休眠前尾音能量阈值排空审计阶段",
                                    ),
                                );
                            } else {
                                self.tail_drain.mark_not_required();
                                self.record_transition(
                                    BypassState::SuspendedBypass,
                                    String::from("淡出旁路完成且未启用尾音排空，直接进入完全休眠"),
                                );
                            }
                        }
                    }
                }
                BypassState::FadingToActive => {
                    self.dsp_active_frames += 1;
                    self.crossfade_progress = (self.crossfade_progress - active_step).max(0.0);
                    let gains = compute_crossfade_gains(
                        self.config.crossfade.curve,
                        self.crossfade_progress,
                    );
                    for ch in 0..ch_count {
                        out_frame[ch] =
                            wet_frame[ch] * gains.wet_gain + aligned_dry[ch] * gains.dry_gain;
                    }
                    if self.crossfade_progress <= 0.0 {
                        self.crossfade_progress = 0.0;
                        self.record_transition(
                            BypassState::Active,
                            String::from("淡入恢复完成，切回全湿路激活处理态"),
                        );
                    }
                }
            }

            if self.state.is_stable()
                && let Some(record) = self.dry_delay.flush_deferred_if_any(
                    self.config.latency_align.morph_samples,
                    self.total_frames_processed,
                )?
            {
                self.latency_changes.push(record.clone());
                self.push_diagnostic(DiagnosticSeverity::Info, record.note_zh);
            }

            if self.has_last_output && in_transition {
                let mut frame_step = 0.0_f64;
                for ch in 0..ch_count {
                    let delta = (out_frame[ch] - self.last_output_frame[ch]).abs();
                    if delta > frame_step {
                        frame_step = delta;
                    }
                }
                if frame_step > block_max_step {
                    block_max_step = frame_step;
                }
                if frame_step > self.max_transition_step {
                    self.max_transition_step = frame_step;
                }
                if frame_step > self.config.crossfade.click_step_limit {
                    block_click_violations += 1;
                    self.click_violations += 1;
                }
            }

            for ch in 0..ch_count {
                self.last_output_frame[ch] = out_frame[ch];
                output_channels[ch][frame_idx] = out_frame[ch];
            }
            self.has_last_output = true;
            self.total_frames_processed += 1;
        }

        if block_click_violations > 0 {
            self.push_diagnostic(
                DiagnosticSeverity::Warning,
                format!(
                    "过渡期间检测到 {} 次采样阶跃超过咔嗒声审计上限（最大阶跃 {:.4}）",
                    block_click_violations, block_max_step
                ),
            );
        }

        let ending_gains =
            compute_crossfade_gains(self.config.crossfade.curve, self.crossfade_progress);
        Ok(BlockProcessSummary {
            output_channels,
            ending_state: self.state,
            ending_progress: self.crossfade_progress,
            ending_gains,
            should_run_plugin_dsp: self.state.requires_plugin_dsp(),
            tail_drain_active: self.tail_drain.active,
            latency_morphing_active: self.dry_delay.is_morphing(),
            active_latency_samples: self.dry_delay.active_latency_samples(),
            block_max_transition_step: block_max_step,
            block_click_violations,
        })
    }

    pub fn audit_snapshot(&self) -> SlotBypassAudit {
        let current_gains =
            compute_crossfade_gains(self.config.crossfade.curve, self.crossfade_progress);
        let tail_drain = self.tail_drain.audit();
        let dsp_sleep_ratio = if self.total_frames_processed == 0 {
            0.0
        } else {
            (self.dsp_suspended_frames as f64) / (self.total_frames_processed as f64)
        };
        let digest = compute_slot_digest(
            self.state,
            self.config.crossfade.curve,
            self.crossfade_progress,
            self.dry_delay.active_latency_samples(),
            self.dry_delay.pending_latency_samples(),
            tail_drain.outcome,
            tail_drain.drained_samples,
            self.total_frames_processed,
            self.dsp_suspended_frames,
            self.click_violations,
        );
        SlotBypassAudit {
            state: self.state,
            state_label_zh: self.state.label_zh(),
            crossfade_curve: self.config.crossfade.curve,
            crossfade_progress: self.crossfade_progress,
            current_gains,
            active_latency_samples: self.dry_delay.active_latency_samples(),
            pending_latency_samples: self.dry_delay.pending_latency_samples(),
            latency_morphing: self.dry_delay.is_morphing(),
            total_latency_morphs: self.dry_delay.total_morph_events(),
            tail_drain,
            total_frames_processed: self.total_frames_processed,
            dsp_active_frames: self.dsp_active_frames,
            dsp_suspended_frames: self.dsp_suspended_frames,
            dsp_sleep_ratio,
            max_transition_step: self.max_transition_step,
            click_violations: self.click_violations,
            click_free_verified: self.click_violations == 0,
            transition_count: self.transitions.len(),
            diagnostic_count: self.diagnostics.len(),
            digest_fnv1a64: digest,
        }
    }

    fn validate_buffers(
        &self,
        dry_channels: &[Vec<f64>],
        wet_channels: &[Vec<f64>],
    ) -> Result<usize, BypassSpecError> {
        let target_ch = self.config.channel_count;
        if dry_channels.len() != target_ch {
            return Err(BypassSpecError::ChannelCountMismatch {
                actual: dry_channels.len(),
                target: target_ch,
            });
        }
        if wet_channels.len() != target_ch {
            return Err(BypassSpecError::ChannelCountMismatch {
                actual: wet_channels.len(),
                target: target_ch,
            });
        }
        let frame_count = dry_channels[0].len();
        if frame_count == 0 {
            return Err(BypassSpecError::EmptyBlock);
        }
        for ch in 0..target_ch {
            if dry_channels[ch].len() != frame_count {
                return Err(BypassSpecError::ChannelBufferLengthMismatch {
                    channel_index: ch,
                    actual: dry_channels[ch].len(),
                    target: frame_count,
                });
            }
            if wet_channels[ch].len() != frame_count {
                return Err(BypassSpecError::ChannelBufferLengthMismatch {
                    channel_index: ch,
                    actual: wet_channels[ch].len(),
                    target: frame_count,
                });
            }
            for frame_idx in 0..frame_count {
                if !dry_channels[ch][frame_idx].is_finite()
                    || !wet_channels[ch][frame_idx].is_finite()
                {
                    return Err(BypassSpecError::NonFiniteSample {
                        channel_index: ch,
                        frame_index: frame_idx,
                    });
                }
            }
        }
        Ok(frame_count)
    }

    fn record_transition(&mut self, to_state: BypassState, reason_zh: String) {
        let from_state = self.state;
        self.state = to_state;
        self.transitions.push(StateTransitionRecord {
            frame_index: self.total_frames_processed,
            from_state,
            to_state,
            crossfade_progress: self.crossfade_progress,
            reason_zh,
        });
    }

    fn push_diagnostic(&mut self, severity: DiagnosticSeverity, message_zh: String) {
        self.diagnostics.push(BypassDiagnostic {
            frame_index: self.total_frames_processed,
            severity,
            message_zh,
        });
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChainBypassAuditReport {
    pub slot_audits: BTreeMap<String, SlotBypassAudit>,
    pub suspended_slots: BTreeSet<String>,
    pub tail_draining_slots: BTreeSet<String>,
    pub latency_morphing_slots: BTreeSet<String>,
    pub total_chain_pdc_samples: usize,
    pub all_click_free: bool,
    pub chain_digest_fnv1a64: u64,
}

#[derive(Debug, Clone, Default)]
pub struct PluginBypassChainCoordinator {
    slots: BTreeMap<String, PluginSoftBypassProcessor>,
}

impl PluginBypassChainCoordinator {
    pub fn new() -> Self {
        Self {
            slots: BTreeMap::new(),
        }
    }

    pub fn register_slot(
        &mut self,
        slot_id: impl Into<String>,
        config: SoftBypassSpecConfig,
    ) -> Result<(), BypassSpecError> {
        let id = slot_id.into();
        if id.trim().is_empty() {
            return Err(BypassSpecError::EmptySlotId);
        }
        if self.slots.contains_key(&id) {
            return Err(BypassSpecError::DuplicateSlotId { slot_id: id });
        }
        let processor = PluginSoftBypassProcessor::new(config)?;
        self.slots.insert(id, processor);
        Ok(())
    }

    pub fn slot(&self, slot_id: &str) -> Result<&PluginSoftBypassProcessor, BypassSpecError> {
        match self.slots.get(slot_id) {
            Some(slot) => Ok(slot),
            None => Err(BypassSpecError::SlotNotFound {
                slot_id: String::from(slot_id),
            }),
        }
    }

    pub fn slot_mut(
        &mut self,
        slot_id: &str,
    ) -> Result<&mut PluginSoftBypassProcessor, BypassSpecError> {
        match self.slots.get_mut(slot_id) {
            Some(slot) => Ok(slot),
            None => Err(BypassSpecError::SlotNotFound {
                slot_id: String::from(slot_id),
            }),
        }
    }

    pub fn issue_slot_command(
        &mut self,
        slot_id: &str,
        command: BypassTargetCommand,
    ) -> Result<(), BypassSpecError> {
        let slot = self.slot_mut(slot_id)?;
        slot.issue_command(command);
        Ok(())
    }

    pub fn update_slot_latency(
        &mut self,
        slot_id: &str,
        new_latency_samples: usize,
    ) -> Result<LatencyChangeRecord, BypassSpecError> {
        let slot = self.slot_mut(slot_id)?;
        slot.report_plugin_latency(new_latency_samples)
    }

    pub fn total_chain_pdc_samples(&self) -> usize {
        self.slots
            .values()
            .map(PluginSoftBypassProcessor::active_latency_samples)
            .sum()
    }

    pub fn audit_chain(&self) -> ChainBypassAuditReport {
        let mut slot_audits = BTreeMap::new();
        let mut suspended_slots = BTreeSet::new();
        let mut tail_draining_slots = BTreeSet::new();
        let mut latency_morphing_slots = BTreeSet::new();
        let mut total_chain_pdc_samples = 0_usize;
        let mut all_click_free = true;
        let mut hash = fnv1a64_init();

        for (slot_id, processor) in &self.slots {
            let audit = processor.audit_snapshot();
            if audit.state == BypassState::SuspendedBypass {
                suspended_slots.insert(slot_id.clone());
            }
            if audit.tail_drain.active {
                tail_draining_slots.insert(slot_id.clone());
            }
            if audit.latency_morphing {
                latency_morphing_slots.insert(slot_id.clone());
            }
            total_chain_pdc_samples += audit.active_latency_samples;
            if !audit.click_free_verified {
                all_click_free = false;
            }
            hash = fnv1a64_bytes(hash, slot_id.as_bytes());
            hash = fnv1a64_u64(hash, audit.digest_fnv1a64);
            slot_audits.insert(slot_id.clone(), audit);
        }

        ChainBypassAuditReport {
            slot_audits,
            suspended_slots,
            tail_draining_slots,
            latency_morphing_slots,
            total_chain_pdc_samples,
            all_click_free,
            chain_digest_fnv1a64: hash,
        }
    }
}

fn fnv1a64_init() -> u64 {
    0xcbf2_9ce4_8422_2325
}

fn fnv1a64_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

fn fnv1a64_u64(hash: u64, value: u64) -> u64 {
    fnv1a64_bytes(hash, &value.to_le_bytes())
}

#[allow(clippy::too_many_arguments)]
fn compute_slot_digest(
    state: BypassState,
    curve: CrossfadeCurve,
    progress: f64,
    active_latency: usize,
    pending_latency: Option<usize>,
    tail_outcome: TailDrainOutcome,
    drained_samples: usize,
    total_frames: u64,
    suspended_frames: u64,
    click_violations: usize,
) -> u64 {
    let mut h = fnv1a64_init();
    let state_code = match state {
        BypassState::Active => 1_u64,
        BypassState::FadingToBypass => 2_u64,
        BypassState::SuspendedBypass => 3_u64,
        BypassState::FadingToActive => 4_u64,
    };
    let curve_code = match curve {
        CrossfadeCurve::EqualPowerCosine => 1_u64,
        CrossfadeCurve::EqualPowerSqrt => 2_u64,
        CrossfadeCurve::Linear => 3_u64,
        CrossfadeCurve::RaisedCosine => 4_u64,
    };
    let outcome_code = match tail_outcome {
        TailDrainOutcome::NotRequired => 0_u64,
        TailDrainOutcome::InProgress => 1_u64,
        TailDrainOutcome::DrainedBelowThreshold => 2_u64,
        TailDrainOutcome::ForcedByTimeout => 3_u64,
        TailDrainOutcome::AbortedByReactivation => 4_u64,
    };
    let progress_quantized = (progress.clamp(0.0, 1.0) * 1_000_000.0).round() as u64;
    let pending_code = match pending_latency {
        Some(v) => (v as u64).wrapping_add(1),
        None => 0,
    };
    h = fnv1a64_u64(h, state_code);
    h = fnv1a64_u64(h, curve_code);
    h = fnv1a64_u64(h, progress_quantized);
    h = fnv1a64_u64(h, active_latency as u64);
    h = fnv1a64_u64(h, pending_code);
    h = fnv1a64_u64(h, outcome_code);
    h = fnv1a64_u64(h, drained_samples as u64);
    h = fnv1a64_u64(h, total_frames);
    h = fnv1a64_u64(h, suspended_frames);
    fnv1a64_u64(h, click_violations as u64)
}

#[cfg(test)]
mod tests;
