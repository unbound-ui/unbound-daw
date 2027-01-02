use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;

const DEFAULT_MAX_DRIFT_PPM: f64 = 500.0;
const DEFAULT_MIN_WINDOW_NS: u64 = 50_000_000;
const DEFAULT_MAX_WINDOW_SAMPLES: usize = 64;
const DEFAULT_EMA_ALPHA: f64 = 0.2;
const DEFAULT_LOCK_THRESHOLD_PPM: f64 = 1.5;
const DEFAULT_RECENTER_THRESHOLD_FRAMES: f64 = 32.0;
const DEFAULT_TARGET_FILL_FRAMES: f64 = 128.0;
const DEFAULT_PI_KP: f64 = 0.35;
const DEFAULT_PI_KI: f64 = 0.02;
const DEFAULT_MAX_INTEGRAL_PPM: f64 = 200.0;
const NS_PER_SEC: f64 = 1_000_000_000.0;
const PPM_SCALE: f64 = 1_000_000.0;
const FLUSH_MULTIPLIER: f64 = 4.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClockDomainId(pub u32);

impl ClockDomainId {
    pub fn is_known(self) -> bool {
        self.0 != 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClockDomainPair {
    pub input_domain: ClockDomainId,
    pub output_domain: ClockDomainId,
    pub nominal_input_hz: f64,
    pub nominal_output_hz: f64,
}

impl ClockDomainPair {
    pub fn new(
        input_domain: ClockDomainId,
        output_domain: ClockDomainId,
        nominal_input_hz: f64,
        nominal_output_hz: f64,
    ) -> Result<Self, DriftSpecError> {
        if !nominal_input_hz.is_finite() || nominal_input_hz <= 0.0 {
            return Err(DriftSpecError::InvalidNominalRate(format!(
                "输入标称采样率无效：{nominal_input_hz}"
            )));
        }
        if !nominal_output_hz.is_finite() || nominal_output_hz <= 0.0 {
            return Err(DriftSpecError::InvalidNominalRate(format!(
                "输出标称采样率无效：{nominal_output_hz}"
            )));
        }
        Ok(Self {
            input_domain,
            output_domain,
            nominal_input_hz,
            nominal_output_hz,
        })
    }

    pub fn is_same_known_domain(&self) -> bool {
        self.input_domain.is_known() && self.input_domain == self.output_domain
    }

    pub fn nominal_ratio(&self) -> f64 {
        self.nominal_input_hz / self.nominal_output_hz
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimestampSample {
    pub host_time_ns: u64,
    pub input_frames: u64,
    pub output_frames: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ResamplerSyncMode {
    LockedPassthrough,
    AdaptivePllTrack,
    FastRecenter,
    HoldLastRatio,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DriftConfig {
    pub max_drift_ppm: f64,
    pub min_window_ns: u64,
    pub max_window_samples: usize,
    pub ema_alpha: f64,
    pub lock_threshold_ppm: f64,
    pub recenter_threshold_frames: f64,
    pub target_fill_frames: f64,
    pub pi_kp: f64,
    pub pi_ki: f64,
    pub max_integral_ppm: f64,
}

impl Default for DriftConfig {
    fn default() -> Self {
        Self {
            max_drift_ppm: DEFAULT_MAX_DRIFT_PPM,
            min_window_ns: DEFAULT_MIN_WINDOW_NS,
            max_window_samples: DEFAULT_MAX_WINDOW_SAMPLES,
            ema_alpha: DEFAULT_EMA_ALPHA,
            lock_threshold_ppm: DEFAULT_LOCK_THRESHOLD_PPM,
            recenter_threshold_frames: DEFAULT_RECENTER_THRESHOLD_FRAMES,
            target_fill_frames: DEFAULT_TARGET_FILL_FRAMES,
            pi_kp: DEFAULT_PI_KP,
            pi_ki: DEFAULT_PI_KI,
            max_integral_ppm: DEFAULT_MAX_INTEGRAL_PPM,
        }
    }
}

impl DriftConfig {
    pub fn validate(&self) -> Result<(), DriftSpecError> {
        if !self.max_drift_ppm.is_finite() || self.max_drift_ppm <= 0.0 {
            return Err(DriftSpecError::InvalidConfig(
                "最大允许漂移（ppm）必须为正的有限值".to_string(),
            ));
        }
        if self.min_window_ns == 0 {
            return Err(DriftSpecError::InvalidConfig(
                "最小估算窗口时长必须大于 0 纳秒".to_string(),
            ));
        }
        if self.max_window_samples < 2 {
            return Err(DriftSpecError::InvalidConfig(
                "滑动窗口样本容量至少需要 2 个采样点".to_string(),
            ));
        }
        if !self.ema_alpha.is_finite() || self.ema_alpha <= 0.0 || self.ema_alpha > 1.0 {
            return Err(DriftSpecError::InvalidConfig(
                "指数平滑系数 ema_alpha 必须位于 (0, 1] 区间内".to_string(),
            ));
        }
        if !self.lock_threshold_ppm.is_finite() || self.lock_threshold_ppm < 0.0 {
            return Err(DriftSpecError::InvalidConfig(
                "锁定阈值（ppm）必须为非负有限值".to_string(),
            ));
        }
        if !self.recenter_threshold_frames.is_finite() || self.recenter_threshold_frames <= 0.0 {
            return Err(DriftSpecError::InvalidConfig(
                "快速回中误差阈值（帧）必须为正的有限值".to_string(),
            ));
        }
        if !self.target_fill_frames.is_finite() || self.target_fill_frames < 0.0 {
            return Err(DriftSpecError::InvalidConfig(
                "目标缓冲水位（帧）必须为非负有限值".to_string(),
            ));
        }
        if !self.pi_kp.is_finite() || self.pi_kp < 0.0 {
            return Err(DriftSpecError::InvalidConfig(
                "比例增益 pi_kp 必须为非负有限值".to_string(),
            ));
        }
        if !self.pi_ki.is_finite() || self.pi_ki < 0.0 {
            return Err(DriftSpecError::InvalidConfig(
                "积分增益 pi_ki 必须为非负有限值".to_string(),
            ));
        }
        if !self.max_integral_ppm.is_finite() || self.max_integral_ppm <= 0.0 {
            return Err(DriftSpecError::InvalidConfig(
                "积分限幅（ppm）必须为正的有限值".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DriftSpecError {
    InvalidNominalRate(String),
    InvalidConfig(String),
    NonMonotonicTimestamp {
        prev_ns: u64,
        curr_ns: u64,
    },
    NonMonotonicSampleCount {
        channel: &'static str,
        prev: u64,
        curr: u64,
    },
    DriftOutOfBounds {
        drift_ppm: String,
        max_drift_ppm: String,
    },
    InvalidFillLevel(String),
    UnknownDevice(u32),
}

impl fmt::Display for DriftSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidNominalRate(detail) => write!(f, "标称采样率参数非法：{detail}"),
            Self::InvalidConfig(detail) => write!(f, "漂移估算配置非法：{detail}"),
            Self::NonMonotonicTimestamp { prev_ns, curr_ns } => {
                write!(
                    f,
                    "主机时间戳未严格递增：前值 {prev_ns} ns，当前 {curr_ns} ns"
                )
            }
            Self::NonMonotonicSampleCount {
                channel,
                prev,
                curr,
            } => {
                write!(f, "{channel} 采样帧计数出现回退：前值 {prev}，当前 {curr}")
            }
            Self::DriftOutOfBounds {
                drift_ppm,
                max_drift_ppm,
            } => {
                write!(
                    f,
                    "时钟漂移超出安全上限：当前 {drift_ppm} ppm，上限 {max_drift_ppm} ppm"
                )
            }
            Self::InvalidFillLevel(detail) => write!(f, "重采样缓冲水位非法：{detail}"),
            Self::UnknownDevice(device_id) => write!(f, "未注册的 CoreAudio 设备编号：{device_id}"),
        }
    }
}

impl std::error::Error for DriftSpecError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DriftEstimate {
    pub ratio: f64,
    pub nominal_ratio: f64,
    pub drift_ppm: f64,
    pub input_measured_hz: f64,
    pub output_measured_hz: f64,
    pub window_ns: u64,
    pub sample_count: usize,
    pub sync_mode: ResamplerSyncMode,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ResamplerControlOutput {
    pub resample_ratio: f64,
    pub applied_ppm: f64,
    pub fill_error_frames: f64,
    pub sync_mode: ResamplerSyncMode,
    pub requires_flush: bool,
}

#[derive(Debug, Clone)]
pub struct DeviceDriftTracker {
    pair: ClockDomainPair,
    config: DriftConfig,
    samples: VecDeque<TimestampSample>,
    smoothed_ratio: Option<f64>,
    last_estimate: Option<DriftEstimate>,
    integral_ppm: f64,
    hold_count: u64,
}

impl DeviceDriftTracker {
    pub fn new(pair: ClockDomainPair, config: DriftConfig) -> Result<Self, DriftSpecError> {
        config.validate()?;
        Ok(Self {
            pair,
            config,
            samples: VecDeque::with_capacity(config.max_window_samples),
            smoothed_ratio: None,
            last_estimate: None,
            integral_ppm: 0.0,
            hold_count: 0,
        })
    }

    pub fn pair(&self) -> ClockDomainPair {
        self.pair
    }

    pub fn config(&self) -> DriftConfig {
        self.config
    }

    pub fn last_estimate(&self) -> Option<DriftEstimate> {
        self.last_estimate
    }

    pub fn hold_count(&self) -> u64 {
        self.hold_count
    }

    pub fn reset(&mut self) {
        self.samples.clear();
        self.smoothed_ratio = None;
        self.last_estimate = None;
        self.integral_ppm = 0.0;
        self.hold_count = 0;
    }

    pub fn push_sample(
        &mut self,
        sample: TimestampSample,
    ) -> Result<Option<DriftEstimate>, DriftSpecError> {
        if let Some(prev) = self.samples.back() {
            if sample.host_time_ns <= prev.host_time_ns {
                self.hold_count = self.hold_count.saturating_add(1);
                return Err(DriftSpecError::NonMonotonicTimestamp {
                    prev_ns: prev.host_time_ns,
                    curr_ns: sample.host_time_ns,
                });
            }
            if sample.input_frames < prev.input_frames {
                self.hold_count = self.hold_count.saturating_add(1);
                return Err(DriftSpecError::NonMonotonicSampleCount {
                    channel: "输入",
                    prev: prev.input_frames,
                    curr: sample.input_frames,
                });
            }
            if sample.output_frames < prev.output_frames {
                self.hold_count = self.hold_count.saturating_add(1);
                return Err(DriftSpecError::NonMonotonicSampleCount {
                    channel: "输出",
                    prev: prev.output_frames,
                    curr: sample.output_frames,
                });
            }
        }

        if self.samples.len() == self.config.max_window_samples {
            self.samples.pop_front();
        }
        self.samples.push_back(sample);

        let first = match self.samples.front() {
            Some(item) => *item,
            None => return Ok(None),
        };
        let elapsed_ns = sample.host_time_ns.saturating_sub(first.host_time_ns);
        if self.samples.len() < 2 || elapsed_ns < self.config.min_window_ns {
            return Ok(None);
        }

        let input_delta = sample.input_frames.saturating_sub(first.input_frames) as f64;
        let output_delta = sample.output_frames.saturating_sub(first.output_frames) as f64;
        let elapsed_sec = elapsed_ns as f64 / NS_PER_SEC;
        let input_hz = input_delta / elapsed_sec;
        let output_hz = output_delta / elapsed_sec;
        if !input_hz.is_finite() || !output_hz.is_finite() || output_hz <= 0.0 || input_hz <= 0.0 {
            self.hold_count = self.hold_count.saturating_add(1);
            return Ok(None);
        }

        let raw_ratio = input_hz / output_hz;
        let nominal_ratio = self.pair.nominal_ratio();
        let raw_drift_ppm = ((raw_ratio / nominal_ratio) - 1.0) * PPM_SCALE;
        if !raw_drift_ppm.is_finite() || raw_drift_ppm.abs() > self.config.max_drift_ppm {
            self.hold_count = self.hold_count.saturating_add(1);
            return Err(DriftSpecError::DriftOutOfBounds {
                drift_ppm: format!("{raw_drift_ppm:.3}"),
                max_drift_ppm: format!("{:.3}", self.config.max_drift_ppm),
            });
        }

        let smoothed = match self.smoothed_ratio {
            Some(prev) => prev + self.config.ema_alpha * (raw_ratio - prev),
            None => raw_ratio,
        };
        self.smoothed_ratio = Some(smoothed);

        let drift_ppm = ((smoothed / nominal_ratio) - 1.0) * PPM_SCALE;
        let sync_mode = if self.pair.is_same_known_domain()
            && drift_ppm.abs() <= self.config.lock_threshold_ppm
        {
            ResamplerSyncMode::LockedPassthrough
        } else if drift_ppm.abs() <= self.config.lock_threshold_ppm {
            ResamplerSyncMode::LockedPassthrough
        } else {
            ResamplerSyncMode::AdaptivePllTrack
        };

        let estimate = DriftEstimate {
            ratio: smoothed,
            nominal_ratio,
            drift_ppm,
            input_measured_hz: input_hz,
            output_measured_hz: output_hz,
            window_ns: elapsed_ns,
            sample_count: self.samples.len(),
            sync_mode,
        };
        self.last_estimate = Some(estimate);
        Ok(Some(estimate))
    }

    pub fn compute_resampler_control(
        &mut self,
        current_fill_frames: f64,
    ) -> Result<ResamplerControlOutput, DriftSpecError> {
        if !current_fill_frames.is_finite() || current_fill_frames < 0.0 {
            return Err(DriftSpecError::InvalidFillLevel(format!(
                "当前缓冲水位无效：{current_fill_frames}"
            )));
        }

        let nominal_ratio = self.pair.nominal_ratio();
        let fill_error = current_fill_frames - self.config.target_fill_frames;
        let abs_error = fill_error.abs();

        let (base_ratio, base_mode) = match self.last_estimate {
            Some(est) => (est.ratio, est.sync_mode),
            None => (nominal_ratio, ResamplerSyncMode::HoldLastRatio),
        };

        let candidate_integral = self.integral_ppm + self.config.pi_ki * fill_error;
        self.integral_ppm =
            candidate_integral.clamp(-self.config.max_integral_ppm, self.config.max_integral_ppm);

        let pi_ppm = (self.config.pi_kp * fill_error + self.integral_ppm)
            .clamp(-self.config.max_drift_ppm, self.config.max_drift_ppm);

        let requires_flush = abs_error > self.config.recenter_threshold_frames * FLUSH_MULTIPLIER;
        let sync_mode = if requires_flush || abs_error > self.config.recenter_threshold_frames {
            ResamplerSyncMode::FastRecenter
        } else if base_mode == ResamplerSyncMode::HoldLastRatio {
            ResamplerSyncMode::HoldLastRatio
        } else if abs_error < 0.5 && base_mode == ResamplerSyncMode::LockedPassthrough {
            ResamplerSyncMode::LockedPassthrough
        } else {
            ResamplerSyncMode::AdaptivePllTrack
        };

        let applied_ppm = ((base_ratio / nominal_ratio) - 1.0) * PPM_SCALE + pi_ppm;
        let clamped_ppm = applied_ppm.clamp(-self.config.max_drift_ppm, self.config.max_drift_ppm);
        let resample_ratio = nominal_ratio * (1.0 + clamped_ppm / PPM_SCALE);

        if requires_flush {
            self.integral_ppm = 0.0;
        }

        Ok(ResamplerControlOutput {
            resample_ratio,
            applied_ppm: clamped_ppm,
            fill_error_frames: fill_error,
            sync_mode,
            requires_flush,
        })
    }
}

#[derive(Debug, Default)]
pub struct DriftRegistry {
    trackers: BTreeMap<u32, DeviceDriftTracker>,
}

impl DriftRegistry {
    pub fn new() -> Self {
        Self {
            trackers: BTreeMap::new(),
        }
    }

    pub fn register_device(
        &mut self,
        device_id: u32,
        pair: ClockDomainPair,
        config: DriftConfig,
    ) -> Result<(), DriftSpecError> {
        let tracker = DeviceDriftTracker::new(pair, config)?;
        self.trackers.insert(device_id, tracker);
        Ok(())
    }

    pub fn remove_device(&mut self, device_id: u32) -> bool {
        self.trackers.remove(&device_id).is_some()
    }

    pub fn device_count(&self) -> usize {
        self.trackers.len()
    }

    pub fn record_timestamp(
        &mut self,
        device_id: u32,
        sample: TimestampSample,
    ) -> Result<Option<DriftEstimate>, DriftSpecError> {
        let tracker = self
            .trackers
            .get_mut(&device_id)
            .ok_or(DriftSpecError::UnknownDevice(device_id))?;
        tracker.push_sample(sample)
    }

    pub fn update_resampler(
        &mut self,
        device_id: u32,
        current_fill_frames: f64,
    ) -> Result<ResamplerControlOutput, DriftSpecError> {
        let tracker = self
            .trackers
            .get_mut(&device_id)
            .ok_or(DriftSpecError::UnknownDevice(device_id))?;
        tracker.compute_resampler_control(current_fill_frames)
    }

    pub fn active_domain_ids(&self) -> BTreeSet<u32> {
        let mut domains = BTreeSet::new();
        for tracker in self.trackers.values() {
            if tracker.pair().input_domain.is_known() {
                domains.insert(tracker.pair().input_domain.0);
            }
            if tracker.pair().output_domain.is_known() {
                domains.insert(tracker.pair().output_domain.0);
            }
        }
        domains
    }

    pub fn summary_snapshot(&self) -> BTreeMap<u32, ResamplerSyncMode> {
        let mut out = BTreeMap::new();
        for (device_id, tracker) in &self.trackers {
            let mode = match tracker.last_estimate() {
                Some(est) => est.sync_mode,
                None => ResamplerSyncMode::HoldLastRatio,
            };
            out.insert(*device_id, mode);
        }
        out
    }
}

#[cfg(test)]
mod tests;
