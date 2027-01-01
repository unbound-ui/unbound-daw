use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_SAMPLE_RATE: u32 = 768_000;
const MAX_RETURN_TIME_MS: f64 = 10_000.0;
const EPSILON: f64 = 1e-9;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AutomationMode {
    Off,
    Read,
    Touch,
    Latch,
    Write,
    Trim,
    LatchPreview,
}

impl AutomationMode {
    pub fn writes_on_touch(self) -> bool {
        matches!(self, Self::Touch | Self::Latch | Self::Write | Self::Trim)
    }

    pub fn holds_after_release(self) -> bool {
        matches!(self, Self::Latch | Self::Write | Self::LatchPreview)
    }

    pub fn overwrites_continuously(self) -> bool {
        matches!(self, Self::Write)
    }

    pub fn is_relative_trim(self) -> bool {
        matches!(self, Self::Trim)
    }

    pub fn uses_return_glide(self) -> bool {
        matches!(self, Self::Touch | Self::Trim)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Off => "关闭",
            Self::Read => "读取",
            Self::Touch => "触摸",
            Self::Latch => "锁定",
            Self::Write => "覆写",
            Self::Trim => "微调",
            Self::LatchPreview => "锁定预览",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReturnCurve {
    Step,
    Linear,
    Exponential,
    SCurve,
}

impl ReturnCurve {
    pub fn evaluate(self, progress: f64) -> f64 {
        let t = if progress.is_finite() {
            progress.clamp(0.0, 1.0)
        } else {
            1.0
        };
        match self {
            Self::Step => {
                if t >= 1.0 {
                    1.0
                } else {
                    0.0
                }
            }
            Self::Linear => t,
            Self::Exponential => {
                let rate = 5.0_f64;
                let denom = 1.0 - (-rate).exp();
                if denom.abs() <= EPSILON {
                    t
                } else {
                    (1.0 - (-rate * t).exp()) / denom
                }
            }
            Self::SCurve => t * t * (3.0 - 2.0 * t),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TouchPhase {
    Idle,
    Tracking,
    Latched,
    Returning,
    PreviewHolding,
}

#[derive(Debug, Clone, PartialEq)]
pub enum AutoSpecError {
    InvalidSampleRate(u32),
    InvalidReturnTime(f64),
    InvalidValueRange { min: f64, max: f64 },
    InvalidTrimLimit(f64),
    NonFiniteValue,
    InvalidTimestamp { sample: u64, previous: u64 },
    EmptyLaneName,
    LaneNotFound(String),
    DuplicateLaneName(String),
    TransportNotRunning,
    IncompatibleModeTransition,
    InvalidReturnFallbackMode,
}

impl fmt::Display for AutoSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate(rate) => {
                write!(f, "采样率无效：{rate}，必须在 1 到 {MAX_SAMPLE_RATE} 之间")
            }
            Self::InvalidReturnTime(ms) => {
                write!(
                    f,
                    "平滑回落时长无效：{ms} 毫秒，必须为 0 到 {MAX_RETURN_TIME_MS} 之间的有限值"
                )
            }
            Self::InvalidValueRange { min, max } => {
                write!(f, "参数取值范围无效：最小值 {min} 必须小于最大值 {max}")
            }
            Self::InvalidTrimLimit(limit) => {
                write!(f, "微调偏移上限无效：{limit}，必须为非负有限值")
            }
            Self::NonFiniteValue => write!(f, "自动化参数值必须为有限实数"),
            Self::InvalidTimestamp { sample, previous } => {
                write!(f, "采样时间戳无效：{sample} 小于上一位置 {previous}")
            }
            Self::EmptyLaneName => write!(f, "自动化轨道名称不能为空"),
            Self::LaneNotFound(name) => write!(f, "未找到指定的自动化轨道：{name}"),
            Self::DuplicateLaneName(name) => write!(f, "自动化轨道名称重复：{name}"),
            Self::TransportNotRunning => write!(f, "走带未处于运行状态，无法执行自动化写入"),
            Self::IncompatibleModeTransition => write!(f, "当前状态不允许执行该自动化模式切换"),
            Self::InvalidReturnFallbackMode => {
                write!(f, "覆写模式停止后的回落目标不能为覆写或锁定预览")
            }
        }
    }
}

impl Error for AutoSpecError {}

#[derive(Debug, Clone, PartialEq)]
pub struct AutomationConfig {
    pub sample_rate: u32,
    pub return_time_ms: f64,
    pub return_curve: ReturnCurve,
    pub min_value: f64,
    pub max_value: f64,
    pub trim_limit_abs: f64,
    pub write_stop_mode_fallback: AutomationMode,
}

impl AutomationConfig {
    pub fn default_normalized(sample_rate: u32) -> Result<Self, AutoSpecError> {
        let cfg = Self {
            sample_rate,
            return_time_ms: 250.0,
            return_curve: ReturnCurve::Exponential,
            min_value: 0.0,
            max_value: 1.0,
            trim_limit_abs: 0.5,
            write_stop_mode_fallback: AutomationMode::Touch,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), AutoSpecError> {
        if self.sample_rate == 0 || self.sample_rate > MAX_SAMPLE_RATE {
            return Err(AutoSpecError::InvalidSampleRate(self.sample_rate));
        }
        if !self.return_time_ms.is_finite()
            || self.return_time_ms < 0.0
            || self.return_time_ms > MAX_RETURN_TIME_MS
        {
            return Err(AutoSpecError::InvalidReturnTime(self.return_time_ms));
        }
        if !self.min_value.is_finite()
            || !self.max_value.is_finite()
            || self.min_value >= self.max_value
        {
            return Err(AutoSpecError::InvalidValueRange {
                min: self.min_value,
                max: self.max_value,
            });
        }
        if !self.trim_limit_abs.is_finite() || self.trim_limit_abs < 0.0 {
            return Err(AutoSpecError::InvalidTrimLimit(self.trim_limit_abs));
        }
        if matches!(
            self.write_stop_mode_fallback,
            AutomationMode::Write | AutomationMode::LatchPreview
        ) {
            return Err(AutoSpecError::InvalidReturnFallbackMode);
        }
        Ok(())
    }

    pub fn return_samples(&self) -> u64 {
        let raw = (self.return_time_ms / 1000.0) * f64::from(self.sample_rate);
        if raw.is_finite() && raw > 0.0 {
            raw.round() as u64
        } else {
            0
        }
    }

    pub fn clamp_value(&self, value: f64) -> Result<f64, AutoSpecError> {
        if !value.is_finite() {
            return Err(AutoSpecError::NonFiniteValue);
        }
        Ok(value.clamp(self.min_value, self.max_value))
    }

    pub fn clamp_trim_delta(&self, delta: f64) -> Result<f64, AutoSpecError> {
        if !delta.is_finite() {
            return Err(AutoSpecError::NonFiniteValue);
        }
        Ok(delta.clamp(-self.trim_limit_abs, self.trim_limit_abs))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutomationPoint {
    pub sample: u64,
    pub value: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrimOffset {
    pub sample: u64,
    pub delta: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PassSummary {
    pub lane_name: String,
    pub final_mode: AutomationMode,
    pub captured_count: usize,
    pub trim_count: usize,
    pub committed_at_sample: u64,
}

#[derive(Debug, Clone)]
pub struct AutomationLaneState {
    name: String,
    mode: AutomationMode,
    phase: TouchPhase,
    is_touched: bool,
    is_transport_running: bool,
    current_sample: u64,
    current_value: f64,
    base_value: f64,
    active_value: f64,
    return_start_value: f64,
    return_target_value: f64,
    return_start_sample: u64,
    return_duration_samples: u64,
    pending_trim_delta: f64,
    captured_points: Vec<AutomationPoint>,
    baseline_points: Vec<AutomationPoint>,
    trim_history: Vec<TrimOffset>,
    config: AutomationConfig,
}

impl AutomationLaneState {
    pub fn new(
        name: impl Into<String>,
        config: AutomationConfig,
        initial_value: f64,
    ) -> Result<Self, AutoSpecError> {
        config.validate()?;
        let lane_name = name.into();
        if lane_name.trim().is_empty() {
            return Err(AutoSpecError::EmptyLaneName);
        }
        let clamped = config.clamp_value(initial_value)?;
        Ok(Self {
            name: lane_name,
            mode: AutomationMode::Read,
            phase: TouchPhase::Idle,
            is_touched: false,
            is_transport_running: false,
            current_sample: 0,
            current_value: clamped,
            base_value: clamped,
            active_value: clamped,
            return_start_value: clamped,
            return_target_value: clamped,
            return_start_sample: 0,
            return_duration_samples: config.return_samples(),
            pending_trim_delta: 0.0,
            captured_points: Vec::new(),
            baseline_points: Vec::new(),
            trim_history: Vec::new(),
            config,
        })
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn mode(&self) -> AutomationMode {
        self.mode
    }

    pub fn phase(&self) -> TouchPhase {
        self.phase
    }

    pub fn is_touched(&self) -> bool {
        self.is_touched
    }

    pub fn is_transport_running(&self) -> bool {
        self.is_transport_running
    }

    pub fn current_sample(&self) -> u64 {
        self.current_sample
    }

    pub fn current_value(&self) -> f64 {
        self.current_value
    }

    pub fn pending_trim_delta(&self) -> f64 {
        self.pending_trim_delta
    }

    pub fn captured_points(&self) -> &[AutomationPoint] {
        &self.captured_points
    }

    pub fn baseline_points(&self) -> &[AutomationPoint] {
        &self.baseline_points
    }

    pub fn trim_history(&self) -> &[TrimOffset] {
        &self.trim_history
    }

    pub fn config(&self) -> &AutomationConfig {
        &self.config
    }

    pub fn set_mode(&mut self, mode: AutomationMode) -> Result<(), AutoSpecError> {
        if self.phase == TouchPhase::PreviewHolding && mode == AutomationMode::Write {
            return Err(AutoSpecError::IncompatibleModeTransition);
        }
        self.mode = mode;
        if mode == AutomationMode::Off || mode == AutomationMode::Read {
            self.is_touched = false;
            self.phase = TouchPhase::Idle;
            self.pending_trim_delta = 0.0;
        }
        Ok(())
    }

    pub fn set_baseline(&mut self, points: Vec<AutomationPoint>) -> Result<(), AutoSpecError> {
        let mut prev_sample: Option<u64> = None;
        let mut validated = Vec::with_capacity(points.len());
        for pt in points {
            if let Some(prev) = prev_sample
                && pt.sample < prev
            {
                return Err(AutoSpecError::InvalidTimestamp {
                    sample: pt.sample,
                    previous: prev,
                });
            }
            let value = self.config.clamp_value(pt.value)?;
            prev_sample = Some(pt.sample);
            validated.push(AutomationPoint {
                sample: pt.sample,
                value,
            });
        }
        self.baseline_points = validated;
        Ok(())
    }

    pub fn sample_baseline(&self, sample: u64) -> f64 {
        if self.baseline_points.is_empty() {
            return self.base_value;
        }
        let Some(first) = self.baseline_points.first() else {
            return self.base_value;
        };
        if sample <= first.sample {
            return first.value;
        }
        let Some(last) = self.baseline_points.last() else {
            return self.base_value;
        };
        if sample >= last.sample {
            return last.value;
        }
        for pair in self.baseline_points.windows(2) {
            let left = pair[0];
            let right = pair[1];
            if sample >= left.sample && sample <= right.sample {
                let span = right.sample.saturating_sub(left.sample);
                if span == 0 {
                    return right.value;
                }
                let ratio = sample.saturating_sub(left.sample) as f64 / span as f64;
                return left.value + (right.value - left.value) * ratio;
            }
        }
        self.base_value
    }

    pub fn start_transport(&mut self, sample: u64) -> Result<(), AutoSpecError> {
        self.is_transport_running = true;
        self.current_sample = sample;
        let baseline = self.sample_baseline(sample);
        if self.mode == AutomationMode::Write {
            self.phase = TouchPhase::Latched;
            self.active_value = self.current_value;
            self.record_point(sample, self.active_value);
        } else {
            self.phase = TouchPhase::Idle;
            self.current_value = baseline;
            self.active_value = baseline;
        }
        Ok(())
    }

    pub fn stop_transport(&mut self, sample: u64) -> Result<PassSummary, AutoSpecError> {
        if sample < self.current_sample {
            return Err(AutoSpecError::InvalidTimestamp {
                sample,
                previous: self.current_sample,
            });
        }
        self.current_sample = sample;
        if self.is_transport_running {
            match self.phase {
                TouchPhase::Returning => {
                    let target = self.sample_baseline(sample);
                    self.current_value = target;
                    self.active_value = target;
                    self.record_point(sample, target);
                }
                TouchPhase::Latched | TouchPhase::Tracking => {
                    if self.mode.is_relative_trim() {
                        self.record_trim(sample, self.pending_trim_delta);
                    } else if self.mode.writes_on_touch() {
                        self.record_point(sample, self.active_value);
                    }
                }
                TouchPhase::Idle | TouchPhase::PreviewHolding => {}
            }
        }
        self.is_transport_running = false;
        self.is_touched = false;
        if self.mode == AutomationMode::Write {
            self.mode = self.config.write_stop_mode_fallback;
        }
        if self.phase != TouchPhase::PreviewHolding {
            self.phase = TouchPhase::Idle;
            self.pending_trim_delta = 0.0;
        }
        Ok(PassSummary {
            lane_name: self.name.clone(),
            final_mode: self.mode,
            captured_count: self.captured_points.len(),
            trim_count: self.trim_history.len(),
            committed_at_sample: sample,
        })
    }

    pub fn touch(&mut self, sample: u64, value: f64) -> Result<(), AutoSpecError> {
        self.ensure_monotonic_sample(sample)?;
        let clamped = self.config.clamp_value(value)?;
        self.current_sample = sample;
        self.is_touched = true;
        if self.mode == AutomationMode::Off || self.mode == AutomationMode::Read {
            self.current_value = clamped;
            self.active_value = clamped;
            return Ok(());
        }
        if !self.is_transport_running {
            return Err(AutoSpecError::TransportNotRunning);
        }
        let baseline = self.sample_baseline(sample);
        if self.mode.is_relative_trim() {
            let delta = self.config.clamp_trim_delta(clamped - baseline)?;
            self.pending_trim_delta = delta;
            self.active_value = self.config.clamp_value(baseline + delta)?;
            self.current_value = self.active_value;
            self.phase = TouchPhase::Tracking;
            self.record_trim(sample, delta);
        } else if self.mode == AutomationMode::LatchPreview {
            self.active_value = clamped;
            self.current_value = clamped;
            self.phase = TouchPhase::PreviewHolding;
        } else {
            self.active_value = clamped;
            self.current_value = clamped;
            self.phase = TouchPhase::Tracking;
            self.record_point(sample, clamped);
        }
        Ok(())
    }

    pub fn move_control(&mut self, sample: u64, value: f64) -> Result<(), AutoSpecError> {
        self.ensure_monotonic_sample(sample)?;
        let clamped = self.config.clamp_value(value)?;
        self.current_sample = sample;
        if !self.is_touched {
            if self.mode == AutomationMode::LatchPreview && self.phase == TouchPhase::PreviewHolding
            {
                self.active_value = clamped;
                self.current_value = clamped;
            }
            return Ok(());
        }
        if !self.is_transport_running {
            return Err(AutoSpecError::TransportNotRunning);
        }
        let baseline = self.sample_baseline(sample);
        if self.mode.is_relative_trim() {
            let delta = self.config.clamp_trim_delta(clamped - baseline)?;
            self.pending_trim_delta = delta;
            self.active_value = self.config.clamp_value(baseline + delta)?;
            self.current_value = self.active_value;
            self.record_trim(sample, delta);
        } else if self.mode == AutomationMode::LatchPreview {
            self.active_value = clamped;
            self.current_value = clamped;
        } else if self.mode.writes_on_touch() {
            self.active_value = clamped;
            self.current_value = clamped;
            self.record_point(sample, clamped);
        }
        Ok(())
    }

    pub fn release(&mut self, sample: u64) -> Result<(), AutoSpecError> {
        self.ensure_monotonic_sample(sample)?;
        self.current_sample = sample;
        self.is_touched = false;
        if !self.is_transport_running {
            return Ok(());
        }
        match self.mode {
            AutomationMode::Off | AutomationMode::Read => {
                self.phase = TouchPhase::Idle;
            }
            AutomationMode::Latch | AutomationMode::Write => {
                self.phase = TouchPhase::Latched;
                self.record_point(sample, self.active_value);
            }
            AutomationMode::LatchPreview => {
                self.phase = TouchPhase::PreviewHolding;
            }
            AutomationMode::Touch | AutomationMode::Trim => {
                let target = self.sample_baseline(sample);
                let duration = self.config.return_samples();
                self.return_start_sample = sample;
                self.return_duration_samples = duration;
                self.return_start_value = if self.mode.is_relative_trim() {
                    self.pending_trim_delta
                } else {
                    self.active_value
                };
                self.return_target_value = if self.mode.is_relative_trim() {
                    0.0
                } else {
                    target
                };
                if duration == 0 {
                    self.pending_trim_delta = 0.0;
                    self.active_value = target;
                    self.current_value = target;
                    self.phase = TouchPhase::Idle;
                    if self.mode.is_relative_trim() {
                        self.record_trim(sample, 0.0);
                    } else {
                        self.record_point(sample, target);
                    }
                } else {
                    self.phase = TouchPhase::Returning;
                }
            }
        }
        Ok(())
    }

    pub fn advance_to(&mut self, sample: u64) -> Result<f64, AutoSpecError> {
        self.ensure_monotonic_sample(sample)?;
        self.current_sample = sample;
        if !self.is_transport_running {
            return Ok(self.current_value);
        }
        let baseline = self.sample_baseline(sample);
        match self.phase {
            TouchPhase::Idle => {
                if self.mode != AutomationMode::Off {
                    self.current_value = baseline;
                    self.active_value = baseline;
                }
            }
            TouchPhase::Tracking => {
                if self.mode.is_relative_trim() {
                    let v = self
                        .config
                        .clamp_value(baseline + self.pending_trim_delta)?;
                    self.active_value = v;
                    self.current_value = v;
                    self.record_trim(sample, self.pending_trim_delta);
                } else if self.mode.writes_on_touch() {
                    self.record_point(sample, self.active_value);
                    self.current_value = self.active_value;
                }
            }
            TouchPhase::Latched => {
                self.current_value = self.active_value;
                if self.mode.holds_after_release() && self.mode != AutomationMode::LatchPreview {
                    self.record_point(sample, self.active_value);
                }
            }
            TouchPhase::PreviewHolding => {
                self.current_value = self.active_value;
            }
            TouchPhase::Returning => {
                let elapsed = sample.saturating_sub(self.return_start_sample);
                let progress = if self.return_duration_samples == 0 {
                    1.0
                } else {
                    (elapsed as f64 / self.return_duration_samples as f64).clamp(0.0, 1.0)
                };
                let shaped = self.config.return_curve.evaluate(progress);
                if self.mode.is_relative_trim() {
                    let delta = self.return_start_value
                        + (self.return_target_value - self.return_start_value) * shaped;
                    self.pending_trim_delta = delta;
                    let v = self.config.clamp_value(baseline + delta)?;
                    self.active_value = v;
                    self.current_value = v;
                    self.record_trim(sample, delta);
                    if progress >= 1.0 {
                        self.pending_trim_delta = 0.0;
                        self.phase = TouchPhase::Idle;
                    }
                } else {
                    let target = baseline;
                    let v = self.return_start_value + (target - self.return_start_value) * shaped;
                    let clamped = self.config.clamp_value(v)?;
                    self.active_value = clamped;
                    self.current_value = clamped;
                    self.record_point(sample, clamped);
                    if progress >= 1.0 {
                        self.phase = TouchPhase::Idle;
                    }
                }
            }
        }
        Ok(self.current_value)
    }

    pub fn commit_preview(&mut self, sample: u64) -> Result<usize, AutoSpecError> {
        self.ensure_monotonic_sample(sample)?;
        if self.mode != AutomationMode::LatchPreview || self.phase != TouchPhase::PreviewHolding {
            return Err(AutoSpecError::IncompatibleModeTransition);
        }
        self.current_sample = sample;
        self.record_point(sample, self.active_value);
        self.phase = TouchPhase::Idle;
        Ok(self.captured_points.len())
    }

    pub fn consolidate_captured(&mut self, tolerance: f64) -> usize {
        if self.captured_points.len() <= 2 || !tolerance.is_finite() || tolerance < 0.0 {
            return 0;
        }
        let original_len = self.captured_points.len();
        let mut kept = Vec::with_capacity(original_len);
        kept.push(self.captured_points[0]);
        for idx in 1..(original_len - 1) {
            let prev = kept[kept.len() - 1];
            let curr = self.captured_points[idx];
            let next = self.captured_points[idx + 1];
            let span = next.sample.saturating_sub(prev.sample);
            let interpolated = if span == 0 {
                prev.value
            } else {
                let ratio = curr.sample.saturating_sub(prev.sample) as f64 / span as f64;
                prev.value + (next.value - prev.value) * ratio
            };
            if (curr.value - interpolated).abs() > tolerance {
                kept.push(curr);
            }
        }
        kept.push(self.captured_points[original_len - 1]);
        self.captured_points = kept;
        original_len.saturating_sub(self.captured_points.len())
    }

    pub fn apply_trim_to_baseline(&self) -> Vec<AutomationPoint> {
        if self.baseline_points.is_empty() && self.trim_history.is_empty() {
            return Vec::new();
        }
        let mut timeline: BTreeMap<u64, f64> = BTreeMap::new();
        for pt in &self.baseline_points {
            timeline.insert(pt.sample, pt.value);
        }
        for offset in &self.trim_history {
            let base = self.sample_baseline(offset.sample);
            let merged = (base + offset.delta).clamp(self.config.min_value, self.config.max_value);
            timeline.insert(offset.sample, merged);
        }
        timeline
            .into_iter()
            .map(|(sample, value)| AutomationPoint { sample, value })
            .collect()
    }

    fn ensure_monotonic_sample(&self, sample: u64) -> Result<(), AutoSpecError> {
        if sample < self.current_sample {
            return Err(AutoSpecError::InvalidTimestamp {
                sample,
                previous: self.current_sample,
            });
        }
        Ok(())
    }

    fn record_point(&mut self, sample: u64, value: f64) {
        if let Some(last) = self.captured_points.last_mut()
            && last.sample == sample
        {
            last.value = value;
            return;
        }
        self.captured_points.push(AutomationPoint { sample, value });
    }

    fn record_trim(&mut self, sample: u64, delta: f64) {
        if let Some(last) = self.trim_history.last_mut()
            && last.sample == sample
        {
            last.delta = delta;
            return;
        }
        self.trim_history.push(TrimOffset { sample, delta });
    }
}

#[derive(Debug, Default)]
pub struct AutomationPassCoordinator {
    lanes: BTreeMap<String, AutomationLaneState>,
    touched_lanes: BTreeSet<String>,
}

impl AutomationPassCoordinator {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_lane(&mut self, state: AutomationLaneState) -> Result<(), AutoSpecError> {
        let key = state.name().to_string();
        if self.lanes.contains_key(&key) {
            return Err(AutoSpecError::DuplicateLaneName(key));
        }
        if state.is_touched() {
            self.touched_lanes.insert(key.clone());
        }
        self.lanes.insert(key, state);
        Ok(())
    }

    pub fn lane(&self, name: &str) -> Option<&AutomationLaneState> {
        self.lanes.get(name)
    }

    pub fn lane_mut(&mut self, name: &str) -> Option<&mut AutomationLaneState> {
        self.lanes.get_mut(name)
    }

    pub fn lane_count(&self) -> usize {
        self.lanes.len()
    }

    pub fn touched_count(&self) -> usize {
        self.touched_lanes.len()
    }

    pub fn snapshot_modes(&self) -> BTreeMap<String, AutomationMode> {
        self.lanes
            .iter()
            .map(|(k, v)| (k.clone(), v.mode()))
            .collect()
    }

    pub fn start_all(&mut self, sample: u64) -> Result<(), AutoSpecError> {
        for lane in self.lanes.values_mut() {
            lane.start_transport(sample)?;
        }
        Ok(())
    }

    pub fn stop_all(
        &mut self,
        sample: u64,
    ) -> Result<BTreeMap<String, PassSummary>, AutoSpecError> {
        let mut summaries = BTreeMap::new();
        for (name, lane) in &mut self.lanes {
            let summary = lane.stop_transport(sample)?;
            summaries.insert(name.clone(), summary);
        }
        self.touched_lanes.clear();
        Ok(summaries)
    }

    pub fn touch_lane(&mut self, name: &str, sample: u64, value: f64) -> Result<(), AutoSpecError> {
        let Some(lane) = self.lanes.get_mut(name) else {
            return Err(AutoSpecError::LaneNotFound(name.to_string()));
        };
        lane.touch(sample, value)?;
        if lane.is_touched() {
            self.touched_lanes.insert(name.to_string());
        }
        Ok(())
    }

    pub fn release_lane(&mut self, name: &str, sample: u64) -> Result<(), AutoSpecError> {
        let Some(lane) = self.lanes.get_mut(name) else {
            return Err(AutoSpecError::LaneNotFound(name.to_string()));
        };
        lane.release(sample)?;
        self.touched_lanes.remove(name);
        Ok(())
    }

    pub fn advance_all(&mut self, sample: u64) -> Result<BTreeMap<String, f64>, AutoSpecError> {
        let mut values = BTreeMap::new();
        for (name, lane) in &mut self.lanes {
            let value = lane.advance_to(sample)?;
            values.insert(name.clone(), value);
        }
        Ok(values)
    }
}

#[cfg(test)]
mod tests;
