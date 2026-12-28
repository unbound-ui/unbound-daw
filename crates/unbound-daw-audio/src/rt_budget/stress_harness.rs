use std::time::Instant;

use unbound_daw_dsp::SILENCE_DBFS;

use crate::bridge::AudioRenderProcessor;
use crate::ring_adapter::VariableBlockAdapter;
use crate::rt_budget::budget::{
    CallbackSampleOutcome, OverloadLevel, OverloadThresholds, RealtimeBudgetMonitor, RtBudgetError,
    VariableBufferPolicy,
};
use crate::rt_budget::telemetry::{
    RealtimePerfSnapshot, TelemetryPublisher, TelemetrySubscriber, create_telemetry_channel,
};

const MAX_SUPPORTED_CHANNELS: usize = 8;
const TRUE_PEAK_FLOOR_LINEAR: f32 = 1e-12;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TruePeakMeter {
    history: [[f32; 4]; MAX_SUPPORTED_CHANNELS],
}

impl TruePeakMeter {
    pub const fn new() -> Self {
        Self {
            history: [[0.0; 4]; MAX_SUPPORTED_CHANNELS],
        }
    }

    pub fn reset(&mut self) {
        self.history = [[0.0; 4]; MAX_SUPPORTED_CHANNELS];
    }

    pub fn process_interleaved(&mut self, interleaved: &[f32], channels: usize) -> f32 {
        if channels == 0 || channels > MAX_SUPPORTED_CHANNELS || interleaved.is_empty() {
            return SILENCE_DBFS as f32;
        }
        let frames = interleaved.len() / channels;
        let mut max_linear = 0.0_f32;

        for frame in 0..frames {
            let base = frame * channels;
            for ch in 0..channels {
                let raw = interleaved[base + ch];
                let sample = if raw.is_finite() { raw } else { 0.0 };
                let hist = &mut self.history[ch];
                hist[0] = hist[1];
                hist[1] = hist[2];
                hist[2] = hist[3];
                hist[3] = sample;

                let y0 = hist[0];
                let y1 = hist[1];
                let y2 = hist[2];
                let y3 = hist[3];

                max_linear = max_linear.max(y1.abs()).max(y2.abs());
                for step in 1_u8..=3 {
                    let t = f32::from(step) * 0.25;
                    let interp = catmull_rom(y0, y1, y2, y3, t).abs();
                    if interp > max_linear {
                        max_linear = interp;
                    }
                }
            }
        }

        if max_linear <= TRUE_PEAK_FLOOR_LINEAR {
            SILENCE_DBFS as f32
        } else {
            (20.0 * max_linear.log10()).max(SILENCE_DBFS as f32)
        }
    }
}

impl Default for TruePeakMeter {
    fn default() -> Self {
        Self::new()
    }
}

fn catmull_rom(y0: f32, y1: f32, y2: f32, y3: f32, t: f32) -> f32 {
    let t2 = t * t;
    let t3 = t2 * t;
    let a = -0.5 * y0 + 1.5 * y1 - 1.5 * y2 + 0.5 * y3;
    let b = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
    let c = -0.5 * y0 + 0.5 * y2;
    let d = y1;
    a * t3 + b * t2 + c * t + d
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StressHarnessConfig {
    buffer_policy: VariableBufferPolicy,
    channels: usize,
    telemetry_decimation: u32,
    thresholds: OverloadThresholds,
}

impl StressHarnessConfig {
    pub fn new(
        buffer_policy: VariableBufferPolicy,
        channels: usize,
        telemetry_decimation: u32,
        thresholds: OverloadThresholds,
    ) -> Result<Self, RtBudgetError> {
        if channels == 0 || channels > MAX_SUPPORTED_CHANNELS {
            return Err(RtBudgetError::InvalidChannelCount(channels));
        }
        if telemetry_decimation == 0 {
            return Err(RtBudgetError::InvalidTelemetryDecimation(
                telemetry_decimation,
            ));
        }
        Ok(Self {
            buffer_policy,
            channels,
            telemetry_decimation,
            thresholds,
        })
    }

    pub const fn buffer_policy(&self) -> VariableBufferPolicy {
        self.buffer_policy
    }

    pub const fn channels(&self) -> usize {
        self.channels
    }

    pub const fn telemetry_decimation(&self) -> u32 {
        self.telemetry_decimation
    }

    pub const fn thresholds(&self) -> OverloadThresholds {
        self.thresholds
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CallbackStepReport {
    pub outcome: CallbackSampleOutcome,
    pub true_peak_dbtp: f32,
    pub published_snapshot: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StressRunSummary {
    pub callbacks_executed: u64,
    pub total_frames_rendered: u64,
    pub published_snapshots: u64,
    pub xrun_count: u64,
    pub max_consecutive_xruns: u32,
    pub observed_min_frames: u32,
    pub observed_max_frames: u32,
    pub p50_us: f64,
    pub p95_us: f64,
    pub p99_us: f64,
    pub max_us: f64,
    pub peak_cpu_load_pct: f32,
    pub max_true_peak_dbtp: f32,
    pub final_overload_level: OverloadLevel,
}

pub struct RealtimeStressHarness {
    config: StressHarnessConfig,
    adapter: VariableBlockAdapter,
    monitor: RealtimeBudgetMonitor,
    publisher: TelemetryPublisher,
    true_peak_meter: TruePeakMeter,
    scratch_interleaved: Vec<f32>,
}

impl RealtimeStressHarness {
    pub fn new(config: StressHarnessConfig) -> Result<(Self, TelemetrySubscriber), RtBudgetError> {
        let nominal = config.buffer_policy().nominal();
        let initial_snapshot = RealtimePerfSnapshot::initial(nominal);
        let (publisher, subscriber) =
            create_telemetry_channel(initial_snapshot, config.telemetry_decimation())?;
        let scratch_len = (config.buffer_policy().max_frames() as usize) * config.channels();
        let harness = Self {
            config,
            adapter: VariableBlockAdapter::new(),
            monitor: RealtimeBudgetMonitor::new(nominal, config.thresholds()),
            publisher,
            true_peak_meter: TruePeakMeter::new(),
            scratch_interleaved: vec![0.0_f32; scratch_len],
        };
        Ok((harness, subscriber))
    }

    pub fn run_callback_step(
        &mut self,
        processor: &mut AudioRenderProcessor,
        callback_frames: u32,
        active_voices: u32,
        simulated_elapsed_us: Option<f64>,
    ) -> Result<CallbackStepReport, RtBudgetError> {
        self.config
            .buffer_policy()
            .validate_callback_frames(callback_frames)?;
        let channels = self.config.channels();
        let sample_count = (callback_frames as usize) * channels;
        let slice = &mut self.scratch_interleaved[..sample_count];

        let start = Instant::now();
        self.adapter.fill_interleaved(processor, slice, channels);
        let measured_us = start.elapsed().as_secs_f64() * 1_000_000.0;
        let elapsed_us = simulated_elapsed_us.unwrap_or(measured_us);

        let true_peak_dbtp = self.true_peak_meter.process_interleaved(slice, channels);
        let outcome = self.monitor.record_callback(callback_frames, elapsed_us);
        let force_immediate = outcome.is_xrun || outcome.overload_level == OverloadLevel::Critical;
        let snapshot = self.monitor.build_snapshot(
            active_voices,
            true_peak_dbtp,
            self.publisher.next_sequence(),
        );
        let published_snapshot = self.publisher.publish_if_due(snapshot, force_immediate);

        Ok(CallbackStepReport {
            outcome,
            true_peak_dbtp,
            published_snapshot,
        })
    }

    pub fn run_schedule(
        &mut self,
        processor: &mut AudioRenderProcessor,
        schedule: &[u32],
        active_voices: u32,
    ) -> Result<StressRunSummary, RtBudgetError> {
        if schedule.is_empty() {
            return Err(RtBudgetError::EmptyCallbackSchedule);
        }
        let mut total_frames_rendered = 0_u64;
        let mut max_true_peak_dbtp = SILENCE_DBFS as f32;
        let mut last_true_peak_dbtp = SILENCE_DBFS as f32;
        let mut last_published = false;
        for &frames in schedule {
            let report = self.run_callback_step(processor, frames, active_voices, None)?;
            total_frames_rendered = total_frames_rendered.saturating_add(u64::from(frames));
            last_true_peak_dbtp = report.true_peak_dbtp;
            last_published = report.published_snapshot;
            if report.true_peak_dbtp > max_true_peak_dbtp {
                max_true_peak_dbtp = report.true_peak_dbtp;
            }
        }
        if !last_published {
            let snapshot = self.monitor.build_snapshot(
                active_voices,
                last_true_peak_dbtp,
                self.publisher.next_sequence(),
            );
            self.publisher.publish_immediate(snapshot);
        }
        Ok(StressRunSummary {
            callbacks_executed: self.monitor.callback_count(),
            total_frames_rendered,
            published_snapshots: self.publisher.published_count(),
            xrun_count: self.monitor.xrun_count(),
            max_consecutive_xruns: self.monitor.max_consecutive_xruns(),
            observed_min_frames: self.monitor.observed_min_frames(),
            observed_max_frames: self.monitor.observed_max_frames(),
            p50_us: self.monitor.p50_us(),
            p95_us: self.monitor.p95_us(),
            p99_us: self.monitor.p99_us(),
            max_us: self.monitor.max_us(),
            peak_cpu_load_pct: self.monitor.peak_cpu_load_pct(),
            max_true_peak_dbtp,
            final_overload_level: self.monitor.overload_level(),
        })
    }

    pub const fn monitor(&self) -> &RealtimeBudgetMonitor {
        &self.monitor
    }

    pub const fn config(&self) -> StressHarnessConfig {
        self.config
    }

    pub fn scratch_interleaved(&self) -> &[f32] {
        &self.scratch_interleaved
    }
}
