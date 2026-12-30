use thiserror::Error;
use unbound_daw_core::timebase::SampleRate;

use crate::rt_budget::histogram::CallbackDurationHistogram;
use crate::rt_budget::telemetry::RealtimePerfSnapshot;

pub const SLIDING_WINDOW_CAPACITY: usize = 64;
pub const ALLOWED_BUFFER_FRAMES: [u32; 6] = [32, 64, 128, 256, 512, 1024];
pub const ALLOWED_SAMPLE_RATES: [u32; 6] = [44_100, 48_000, 88_200, 96_000, 176_400, 192_000];
pub const MAX_VARIABLE_CALLBACK_FRAMES: u32 = 4096;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum RtBudgetError {
    #[error("unsupported sample rate: {0} Hz")]
    UnsupportedSampleRate(u32),
    #[error("unsupported low-latency buffer frame size: {0}")]
    UnsupportedBufferFrames(u32),
    #[error("invalid variable callback frame bounds: min={min_frames}, max={max_frames}")]
    InvalidVariableFrameBounds { min_frames: u32, max_frames: u32 },
    #[error("invalid channel count: {0}")]
    InvalidChannelCount(usize),
    #[error(
        "invalid overload thresholds: elevated={elevated_cpu_pct}, critical={critical_cpu_pct}, xruns={critical_consecutive_xruns}"
    )]
    InvalidOverloadThresholds {
        elevated_cpu_pct: String,
        critical_cpu_pct: String,
        critical_consecutive_xruns: u32,
    },
    #[error("invalid telemetry decimation factor: {0}")]
    InvalidTelemetryDecimation(u32),
    #[error("callback schedule must not be empty")]
    EmptyCallbackSchedule,
    #[error("callback frames {frames} out of bounds [{min_frames}, {max_frames}]")]
    CallbackFramesOutOfBounds {
        frames: u32,
        min_frames: u32,
        max_frames: u32,
    },
    #[error("failed to deserialize realtime perf snapshot: {0}")]
    SnapshotDeserialization(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverloadLevel {
    Healthy,
    Elevated,
    Critical,
}

impl OverloadLevel {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Healthy => "healthy",
            Self::Elevated => "elevated",
            Self::Critical => "critical",
        }
    }

    pub fn parse_str(value: &str) -> Result<Self, RtBudgetError> {
        match value {
            "healthy" => Ok(Self::Healthy),
            "elevated" => Ok(Self::Elevated),
            "critical" => Ok(Self::Critical),
            other => Err(RtBudgetError::SnapshotDeserialization(format!(
                "unknown overload_level '{other}'"
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OverloadThresholds {
    elevated_cpu_pct: f32,
    critical_cpu_pct: f32,
    critical_consecutive_xruns: u32,
}

impl OverloadThresholds {
    pub fn new(
        elevated_cpu_pct: f32,
        critical_cpu_pct: f32,
        critical_consecutive_xruns: u32,
    ) -> Result<Self, RtBudgetError> {
        let valid_elevated = elevated_cpu_pct.is_finite() && elevated_cpu_pct > 0.0;
        let valid_critical = critical_cpu_pct.is_finite()
            && critical_cpu_pct > elevated_cpu_pct
            && critical_cpu_pct <= 100.0;
        if !valid_elevated || !valid_critical || critical_consecutive_xruns == 0 {
            return Err(RtBudgetError::InvalidOverloadThresholds {
                elevated_cpu_pct: elevated_cpu_pct.to_string(),
                critical_cpu_pct: critical_cpu_pct.to_string(),
                critical_consecutive_xruns,
            });
        }
        Ok(Self {
            elevated_cpu_pct,
            critical_cpu_pct,
            critical_consecutive_xruns,
        })
    }

    pub const fn standard() -> Self {
        Self {
            elevated_cpu_pct: 70.0,
            critical_cpu_pct: 90.0,
            critical_consecutive_xruns: 1,
        }
    }

    pub const fn elevated_cpu_pct(&self) -> f32 {
        self.elevated_cpu_pct
    }

    pub const fn critical_cpu_pct(&self) -> f32 {
        self.critical_cpu_pct
    }

    pub const fn critical_consecutive_xruns(&self) -> u32 {
        self.critical_consecutive_xruns
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StreamBufferConfig {
    sample_rate: SampleRate,
    buffer_frames: u32,
}

impl StreamBufferConfig {
    pub const fn fallback_for(sample_rate: SampleRate) -> Self {
        Self {
            sample_rate,
            buffer_frames: 128,
        }
    }

    pub fn new(sample_rate_hz: u32, buffer_frames: u32) -> Result<Self, RtBudgetError> {
        if !ALLOWED_SAMPLE_RATES.contains(&sample_rate_hz) {
            return Err(RtBudgetError::UnsupportedSampleRate(sample_rate_hz));
        }
        let sample_rate = SampleRate::new(sample_rate_hz)
            .map_err(|_| RtBudgetError::UnsupportedSampleRate(sample_rate_hz))?;
        if !ALLOWED_BUFFER_FRAMES.contains(&buffer_frames) {
            return Err(RtBudgetError::UnsupportedBufferFrames(buffer_frames));
        }
        Ok(Self {
            sample_rate,
            buffer_frames,
        })
    }

    pub const fn sample_rate(&self) -> SampleRate {
        self.sample_rate
    }

    pub const fn sample_rate_hz(&self) -> u32 {
        self.sample_rate.get()
    }

    pub const fn buffer_frames(&self) -> u32 {
        self.buffer_frames
    }

    pub fn budget_us(&self) -> f64 {
        self.budget_us_for_frames(self.buffer_frames)
    }

    pub fn budget_us_for_frames(&self, frames: u32) -> f64 {
        (f64::from(frames) / f64::from(self.sample_rate.get())) * 1_000_000.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VariableBufferPolicy {
    nominal: StreamBufferConfig,
    min_frames: u32,
    max_frames: u32,
}

impl VariableBufferPolicy {
    pub fn new(
        nominal: StreamBufferConfig,
        min_frames: u32,
        max_frames: u32,
    ) -> Result<Self, RtBudgetError> {
        let nominal_frames = nominal.buffer_frames();
        if min_frames == 0
            || min_frames > nominal_frames
            || max_frames < nominal_frames
            || max_frames > MAX_VARIABLE_CALLBACK_FRAMES
        {
            return Err(RtBudgetError::InvalidVariableFrameBounds {
                min_frames,
                max_frames,
            });
        }
        Ok(Self {
            nominal,
            min_frames,
            max_frames,
        })
    }

    pub const fn nominal(&self) -> StreamBufferConfig {
        self.nominal
    }

    pub const fn min_frames(&self) -> u32 {
        self.min_frames
    }

    pub const fn max_frames(&self) -> u32 {
        self.max_frames
    }

    pub fn validate_callback_frames(&self, frames: u32) -> Result<(), RtBudgetError> {
        if frames < self.min_frames || frames > self.max_frames {
            return Err(RtBudgetError::CallbackFramesOutOfBounds {
                frames,
                min_frames: self.min_frames,
                max_frames: self.max_frames,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CallbackSampleOutcome {
    pub callback_frames: u32,
    pub budget_us: f64,
    pub elapsed_us: f64,
    pub cpu_load_pct: f32,
    pub window_cpu_load_pct: f32,
    pub is_xrun: bool,
    pub consecutive_xruns: u32,
    pub total_xruns: u64,
    pub overload_level: OverloadLevel,
}

#[derive(Debug, Clone, Copy)]
pub struct RealtimeBudgetMonitor {
    config: StreamBufferConfig,
    thresholds: OverloadThresholds,
    histogram: CallbackDurationHistogram,
    window_loads: [f32; SLIDING_WINDOW_CAPACITY],
    window_cursor: usize,
    window_len: usize,
    window_sum: f64,
    current_cpu_load_pct: f32,
    peak_cpu_load_pct: f32,
    last_callback_frames: u32,
    last_budget_us: f64,
    observed_min_frames: u32,
    observed_max_frames: u32,
    xrun_count: u64,
    consecutive_xruns: u32,
    max_consecutive_xruns: u32,
    overload_level: OverloadLevel,
}

impl RealtimeBudgetMonitor {
    pub fn new(config: StreamBufferConfig, thresholds: OverloadThresholds) -> Self {
        Self {
            config,
            thresholds,
            histogram: CallbackDurationHistogram::new(),
            window_loads: [0.0; SLIDING_WINDOW_CAPACITY],
            window_cursor: 0,
            window_len: 0,
            window_sum: 0.0,
            current_cpu_load_pct: 0.0,
            peak_cpu_load_pct: 0.0,
            last_callback_frames: config.buffer_frames(),
            last_budget_us: config.budget_us(),
            observed_min_frames: 0,
            observed_max_frames: 0,
            xrun_count: 0,
            consecutive_xruns: 0,
            max_consecutive_xruns: 0,
            overload_level: OverloadLevel::Healthy,
        }
    }

    pub fn record_callback(&mut self, block_frames: u32, elapsed_us: f64) -> CallbackSampleOutcome {
        let effective_frames = if block_frames == 0 {
            self.config.buffer_frames()
        } else {
            block_frames
        };
        let sanitized_elapsed_us = if elapsed_us.is_finite() && elapsed_us >= 0.0 {
            elapsed_us
        } else {
            0.0
        };
        let budget_us = self.config.budget_us_for_frames(effective_frames);
        let cpu_load_pct = if budget_us > 0.0 {
            ((sanitized_elapsed_us / budget_us) * 100.0) as f32
        } else {
            0.0
        };

        self.histogram.record_us(sanitized_elapsed_us);
        self.last_callback_frames = effective_frames;
        self.last_budget_us = budget_us;
        if self.observed_min_frames == 0 || effective_frames < self.observed_min_frames {
            self.observed_min_frames = effective_frames;
        }
        if effective_frames > self.observed_max_frames {
            self.observed_max_frames = effective_frames;
        }

        if self.window_len == SLIDING_WINDOW_CAPACITY {
            self.window_sum -= f64::from(self.window_loads[self.window_cursor]);
        } else {
            self.window_len += 1;
        }
        self.window_loads[self.window_cursor] = cpu_load_pct;
        self.window_sum += f64::from(cpu_load_pct);
        if self.window_sum < 0.0 {
            self.window_sum = 0.0;
        }
        self.window_cursor = (self.window_cursor + 1) % SLIDING_WINDOW_CAPACITY;

        self.current_cpu_load_pct = cpu_load_pct;
        if cpu_load_pct > self.peak_cpu_load_pct {
            self.peak_cpu_load_pct = cpu_load_pct;
        }

        let is_xrun = sanitized_elapsed_us > budget_us;
        if is_xrun {
            self.xrun_count = self.xrun_count.saturating_add(1);
            self.consecutive_xruns = self.consecutive_xruns.saturating_add(1);
            if self.consecutive_xruns > self.max_consecutive_xruns {
                self.max_consecutive_xruns = self.consecutive_xruns;
            }
        } else {
            self.consecutive_xruns = 0;
        }

        let window_cpu_load_pct = self.window_cpu_load_pct();
        self.overload_level = self.evaluate_overload_level(cpu_load_pct, window_cpu_load_pct);

        CallbackSampleOutcome {
            callback_frames: effective_frames,
            budget_us,
            elapsed_us: sanitized_elapsed_us,
            cpu_load_pct,
            window_cpu_load_pct,
            is_xrun,
            consecutive_xruns: self.consecutive_xruns,
            total_xruns: self.xrun_count,
            overload_level: self.overload_level,
        }
    }

    pub fn record_external_xrun(&mut self) {
        self.xrun_count = self.xrun_count.saturating_add(1);
        self.consecutive_xruns = self.consecutive_xruns.saturating_add(1);
        if self.consecutive_xruns > self.max_consecutive_xruns {
            self.max_consecutive_xruns = self.consecutive_xruns;
        }
        let window_cpu_load_pct = self.window_cpu_load_pct();
        self.overload_level =
            self.evaluate_overload_level(self.current_cpu_load_pct, window_cpu_load_pct);
    }

    pub fn reset(&mut self) {
        self.histogram.reset();
        self.window_loads = [0.0; SLIDING_WINDOW_CAPACITY];
        self.window_cursor = 0;
        self.window_len = 0;
        self.window_sum = 0.0;
        self.current_cpu_load_pct = 0.0;
        self.peak_cpu_load_pct = 0.0;
        self.last_callback_frames = self.config.buffer_frames();
        self.last_budget_us = self.config.budget_us();
        self.observed_min_frames = 0;
        self.observed_max_frames = 0;
        self.xrun_count = 0;
        self.consecutive_xruns = 0;
        self.max_consecutive_xruns = 0;
        self.overload_level = OverloadLevel::Healthy;
    }

    pub const fn config(&self) -> StreamBufferConfig {
        self.config
    }

    pub const fn thresholds(&self) -> OverloadThresholds {
        self.thresholds
    }

    pub const fn histogram(&self) -> &CallbackDurationHistogram {
        &self.histogram
    }

    pub const fn current_cpu_load_pct(&self) -> f32 {
        self.current_cpu_load_pct
    }

    pub fn window_cpu_load_pct(&self) -> f32 {
        if self.window_len == 0 {
            0.0
        } else {
            (self.window_sum / (self.window_len as f64)) as f32
        }
    }

    pub const fn peak_cpu_load_pct(&self) -> f32 {
        self.peak_cpu_load_pct
    }

    pub const fn last_callback_frames(&self) -> u32 {
        self.last_callback_frames
    }

    pub const fn last_budget_us(&self) -> f64 {
        self.last_budget_us
    }

    pub const fn observed_min_frames(&self) -> u32 {
        self.observed_min_frames
    }

    pub const fn observed_max_frames(&self) -> u32 {
        self.observed_max_frames
    }

    pub const fn xrun_count(&self) -> u64 {
        self.xrun_count
    }

    pub const fn consecutive_xruns(&self) -> u32 {
        self.consecutive_xruns
    }

    pub const fn max_consecutive_xruns(&self) -> u32 {
        self.max_consecutive_xruns
    }

    pub const fn overload_level(&self) -> OverloadLevel {
        self.overload_level
    }

    pub const fn callback_count(&self) -> u64 {
        self.histogram.sample_count()
    }

    pub fn p50_us(&self) -> f64 {
        self.histogram.p50_us()
    }

    pub fn p95_us(&self) -> f64 {
        self.histogram.p95_us()
    }

    pub fn p99_us(&self) -> f64 {
        self.histogram.p99_us()
    }

    pub const fn max_us(&self) -> f64 {
        self.histogram.max_us()
    }

    pub fn build_snapshot(
        &self,
        active_voices: u32,
        true_peak_dbtp: f32,
        sequence: u64,
    ) -> RealtimePerfSnapshot {
        RealtimePerfSnapshot {
            sample_rate: self.config.sample_rate_hz(),
            buffer_frames: self.last_callback_frames,
            cpu_load_pct: self.current_cpu_load_pct,
            window_cpu_load_pct: self.window_cpu_load_pct(),
            callback_p50_us: self.histogram.p50_us(),
            callback_p95_us: self.histogram.p95_us(),
            callback_p99_us: self.histogram.p99_us(),
            callback_max_us: self.histogram.max_us(),
            budget_us: self.last_budget_us,
            active_voices,
            xrun_count: self.xrun_count,
            consecutive_xruns: self.consecutive_xruns,
            callback_count: self.histogram.sample_count(),
            true_peak_dbtp,
            overload_level: self.overload_level,
            sequence,
        }
    }

    fn evaluate_overload_level(&self, current_cpu_pct: f32, window_cpu_pct: f32) -> OverloadLevel {
        if self.consecutive_xruns >= self.thresholds.critical_consecutive_xruns()
            || current_cpu_pct >= self.thresholds.critical_cpu_pct()
            || window_cpu_pct >= self.thresholds.critical_cpu_pct()
        {
            OverloadLevel::Critical
        } else if current_cpu_pct >= self.thresholds.elevated_cpu_pct()
            || window_cpu_pct >= self.thresholds.elevated_cpu_pct()
        {
            OverloadLevel::Elevated
        } else {
            OverloadLevel::Healthy
        }
    }
}
