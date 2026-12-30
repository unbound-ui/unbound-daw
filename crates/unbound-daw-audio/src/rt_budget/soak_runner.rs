use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread;

use thiserror::Error;
use unbound_daw_dsp::{CompiledRenderPlan, SILENCE_DBFS};

use crate::backend::AudioError;
use crate::bridge::{AudioEngineController, AudioRenderProcessor};
use crate::rt_budget::budget::{
    OverloadLevel, OverloadThresholds, RtBudgetError, VariableBufferPolicy,
};
use crate::rt_budget::stress_harness::{
    CallbackStepReport, RealtimeStressHarness, StressHarnessConfig,
};
use crate::rt_budget::telemetry::{RealtimePerfSnapshot, TelemetrySubscriber};
use crate::snapshot::EngineSnapshot;

pub const DEFAULT_SOAK_FRAME_PATTERN: [u32; 5] = [64, 128, 192, 256, 512];
pub const DEFAULT_SUSTAINED_BACKPRESSURE_WINDOWS: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SoakClockMode {
    WallClock,
    DeterministicScale { budget_fraction: f64 },
}

#[derive(Debug, Clone, PartialEq, Error)]
pub enum SoakRunnerError {
    #[error(transparent)]
    Budget(#[from] RtBudgetError),
    #[error("soak frame pattern must not be empty")]
    EmptyFramePattern,
    #[error("soak total_callbacks must be greater than zero")]
    ZeroTotalCallbacks,
    #[error("soak trend_window_callbacks must be greater than zero")]
    ZeroTrendWindowCallbacks,
    #[error("invalid max_p99_budget_ratio: {0}")]
    InvalidMaxP99BudgetRatio(f64),
    #[error("soak sustained_backpressure_windows must be greater than zero")]
    ZeroBackpressureWindowThreshold,
    #[error("invalid deterministic clock budget_fraction: {0}")]
    InvalidClockBudgetFraction(f64),
}

#[derive(Debug, Clone, PartialEq)]
pub struct SoakRunnerConfig {
    buffer_policy: VariableBufferPolicy,
    channels: usize,
    telemetry_decimation: u32,
    thresholds: OverloadThresholds,
    frame_pattern: Vec<u32>,
    total_callbacks: u64,
    trend_window_callbacks: u64,
    plan_swap_interval: u64,
    snapshot_flush_interval: u64,
    sustained_backpressure_windows: usize,
    clock_mode: SoakClockMode,
}

impl SoakRunnerConfig {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        buffer_policy: VariableBufferPolicy,
        channels: usize,
        telemetry_decimation: u32,
        thresholds: OverloadThresholds,
        frame_pattern: Vec<u32>,
        total_callbacks: u64,
        trend_window_callbacks: u64,
        plan_swap_interval: u64,
        snapshot_flush_interval: u64,
        sustained_backpressure_windows: usize,
        clock_mode: SoakClockMode,
    ) -> Result<Self, SoakRunnerError> {
        let _ =
            StressHarnessConfig::new(buffer_policy, channels, telemetry_decimation, thresholds)?;
        if frame_pattern.is_empty() {
            return Err(SoakRunnerError::EmptyFramePattern);
        }
        for &frames in &frame_pattern {
            buffer_policy.validate_callback_frames(frames)?;
        }
        if total_callbacks == 0 {
            return Err(SoakRunnerError::ZeroTotalCallbacks);
        }
        if trend_window_callbacks == 0 {
            return Err(SoakRunnerError::ZeroTrendWindowCallbacks);
        }
        if sustained_backpressure_windows == 0 {
            return Err(SoakRunnerError::ZeroBackpressureWindowThreshold);
        }
        if let SoakClockMode::DeterministicScale { budget_fraction } = clock_mode
            && (!budget_fraction.is_finite() || budget_fraction <= 0.0)
        {
            return Err(SoakRunnerError::InvalidClockBudgetFraction(budget_fraction));
        }
        Ok(Self {
            buffer_policy,
            channels,
            telemetry_decimation,
            thresholds,
            frame_pattern,
            total_callbacks,
            trend_window_callbacks,
            plan_swap_interval,
            snapshot_flush_interval,
            sustained_backpressure_windows,
            clock_mode,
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

    pub fn frame_pattern(&self) -> &[u32] {
        &self.frame_pattern
    }

    pub const fn total_callbacks(&self) -> u64 {
        self.total_callbacks
    }

    pub const fn trend_window_callbacks(&self) -> u64 {
        self.trend_window_callbacks
    }

    pub const fn plan_swap_interval(&self) -> u64 {
        self.plan_swap_interval
    }

    pub const fn snapshot_flush_interval(&self) -> u64 {
        self.snapshot_flush_interval
    }

    pub const fn sustained_backpressure_windows(&self) -> usize {
        self.sustained_backpressure_windows
    }

    pub const fn clock_mode(&self) -> SoakClockMode {
        self.clock_mode
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SoakStepSample {
    pub step: CallbackStepReport,
    pub nan_inf_samples: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SoakTrendWindow {
    pub window_index: u32,
    pub callbacks_completed: u64,
    pub total_frames_rendered: u64,
    pub p50_us: f64,
    pub p95_us: f64,
    pub p99_us: f64,
    pub max_us: f64,
    pub xrun_count: u64,
    pub nan_inf_count: u64,
    pub swap_deferred_count: u64,
    pub swap_deferred_delta: u64,
    pub active_revision: u64,
    pub peak_cpu_load_pct: f32,
    pub overload_level: OverloadLevel,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SoakGateThresholds {
    max_xrun_count: u64,
    max_nan_inf_count: u64,
    max_p99_budget_ratio: f64,
    forbid_sustained_backpressure: bool,
}

impl SoakGateThresholds {
    pub fn new(
        max_xrun_count: u64,
        max_nan_inf_count: u64,
        max_p99_budget_ratio: f64,
        forbid_sustained_backpressure: bool,
    ) -> Result<Self, SoakRunnerError> {
        if !max_p99_budget_ratio.is_finite() || max_p99_budget_ratio <= 0.0 {
            return Err(SoakRunnerError::InvalidMaxP99BudgetRatio(
                max_p99_budget_ratio,
            ));
        }
        Ok(Self {
            max_xrun_count,
            max_nan_inf_count,
            max_p99_budget_ratio,
            forbid_sustained_backpressure,
        })
    }

    pub const fn max_xrun_count(&self) -> u64 {
        self.max_xrun_count
    }

    pub const fn max_nan_inf_count(&self) -> u64 {
        self.max_nan_inf_count
    }

    pub const fn max_p99_budget_ratio(&self) -> f64 {
        self.max_p99_budget_ratio
    }

    pub const fn forbid_sustained_backpressure(&self) -> bool {
        self.forbid_sustained_backpressure
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SoakGateVerdict {
    pub passed: bool,
    pub xrun_exceeded: bool,
    pub nan_inf_exceeded: bool,
    pub p99_budget_exceeded: bool,
    pub sustained_backpressure_detected: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SoakReport {
    pub callbacks_executed: u64,
    pub total_frames_rendered: u64,
    pub simulated_audio_seconds: f64,
    pub observed_min_frames: u32,
    pub observed_max_frames: u32,
    pub p50_us: f64,
    pub p95_us: f64,
    pub p99_us: f64,
    pub max_us: f64,
    pub budget_us: f64,
    pub p99_budget_ratio: f64,
    pub peak_cpu_load_pct: f32,
    pub max_true_peak_dbtp: f32,
    pub xrun_count: u64,
    pub max_consecutive_xruns: u32,
    pub nan_inf_count: u64,
    pub swap_deferred_count: u64,
    pub plan_swaps_requested: u64,
    pub plan_swaps_rejected_queue_full: u64,
    pub plans_retired: u64,
    pub snapshots_flushed: u64,
    pub published_telemetry_snapshots: u64,
    pub final_active_revision: u64,
    pub final_overload_level: OverloadLevel,
    pub sustained_backpressure: bool,
    pub trend_windows: Vec<SoakTrendWindow>,
}

impl SoakReport {
    pub fn evaluate_gate(&self, thresholds: SoakGateThresholds) -> SoakGateVerdict {
        let xrun_exceeded = self.xrun_count > thresholds.max_xrun_count();
        let nan_inf_exceeded = self.nan_inf_count > thresholds.max_nan_inf_count();
        let p99_budget_exceeded = self.p99_budget_ratio > thresholds.max_p99_budget_ratio();
        let sustained_backpressure_detected =
            thresholds.forbid_sustained_backpressure() && self.sustained_backpressure;
        let passed = !xrun_exceeded
            && !nan_inf_exceeded
            && !p99_budget_exceeded
            && !sustained_backpressure_detected;
        SoakGateVerdict {
            passed,
            xrun_exceeded,
            nan_inf_exceeded,
            p99_budget_exceeded,
            sustained_backpressure_detected,
        }
    }

    pub fn to_json(&self) -> String {
        let mut windows_json = String::from("[");
        for (idx, w) in self.trend_windows.iter().enumerate() {
            if idx > 0 {
                windows_json.push(',');
            }
            windows_json.push_str(&format!(
                concat!(
                    "{{\"window_index\":{},\"callbacks_completed\":{},\"total_frames_rendered\":{},",
                    "\"p50_us\":{},\"p95_us\":{},\"p99_us\":{},\"max_us\":{},",
                    "\"xrun_count\":{},\"nan_inf_count\":{},\"swap_deferred_count\":{},",
                    "\"swap_deferred_delta\":{},\"active_revision\":{},\"peak_cpu_load_pct\":{},",
                    "\"overload_level\":\"{}\"}}"
                ),
                w.window_index,
                w.callbacks_completed,
                w.total_frames_rendered,
                finite_f64(w.p50_us),
                finite_f64(w.p95_us),
                finite_f64(w.p99_us),
                finite_f64(w.max_us),
                w.xrun_count,
                w.nan_inf_count,
                w.swap_deferred_count,
                w.swap_deferred_delta,
                w.active_revision,
                finite_f32(w.peak_cpu_load_pct),
                w.overload_level.as_str(),
            ));
        }
        windows_json.push(']');

        format!(
            concat!(
                "{{\"callbacks_executed\":{},\"total_frames_rendered\":{},",
                "\"simulated_audio_seconds\":{},\"observed_min_frames\":{},\"observed_max_frames\":{},",
                "\"p50_us\":{},\"p95_us\":{},\"p99_us\":{},\"max_us\":{},\"budget_us\":{},",
                "\"p99_budget_ratio\":{},\"peak_cpu_load_pct\":{},\"max_true_peak_dbtp\":{},",
                "\"xrun_count\":{},\"max_consecutive_xruns\":{},\"nan_inf_count\":{},",
                "\"swap_deferred_count\":{},\"plan_swaps_requested\":{},",
                "\"plan_swaps_rejected_queue_full\":{},\"plans_retired\":{},",
                "\"snapshots_flushed\":{},\"published_telemetry_snapshots\":{},",
                "\"final_active_revision\":{},\"final_overload_level\":\"{}\",",
                "\"sustained_backpressure\":{},\"trend_windows\":{}}}"
            ),
            self.callbacks_executed,
            self.total_frames_rendered,
            finite_f64(self.simulated_audio_seconds),
            self.observed_min_frames,
            self.observed_max_frames,
            finite_f64(self.p50_us),
            finite_f64(self.p95_us),
            finite_f64(self.p99_us),
            finite_f64(self.max_us),
            finite_f64(self.budget_us),
            finite_f64(self.p99_budget_ratio),
            finite_f32(self.peak_cpu_load_pct),
            finite_f32(self.max_true_peak_dbtp),
            self.xrun_count,
            self.max_consecutive_xruns,
            self.nan_inf_count,
            self.swap_deferred_count,
            self.plan_swaps_requested,
            self.plan_swaps_rejected_queue_full,
            self.plans_retired,
            self.snapshots_flushed,
            self.published_telemetry_snapshots,
            self.final_active_revision,
            self.final_overload_level.as_str(),
            self.sustained_backpressure,
            windows_json,
        )
    }
}

pub struct SoakRunner {
    config: SoakRunnerConfig,
    harness: RealtimeStressHarness,
    subscriber: TelemetrySubscriber,
}

impl SoakRunner {
    pub fn new(config: SoakRunnerConfig) -> Result<Self, SoakRunnerError> {
        let harness_cfg = StressHarnessConfig::new(
            config.buffer_policy(),
            config.channels(),
            config.telemetry_decimation(),
            config.thresholds(),
        )?;
        let (harness, subscriber) = RealtimeStressHarness::new(harness_cfg)?;
        Ok(Self {
            config,
            harness,
            subscriber,
        })
    }

    pub const fn config(&self) -> &SoakRunnerConfig {
        &self.config
    }

    pub fn latest_telemetry_snapshot(&mut self) -> RealtimePerfSnapshot {
        self.subscriber.latest()
    }

    pub fn run_rt_step(
        &mut self,
        processor: &mut AudioRenderProcessor,
        callback_frames: u32,
        active_voices: u32,
        simulated_elapsed_us: Option<f64>,
    ) -> Result<SoakStepSample, SoakRunnerError> {
        let step = self.harness.run_callback_step(
            processor,
            callback_frames,
            active_voices,
            simulated_elapsed_us,
        )?;
        let sample_count = (callback_frames as usize).saturating_mul(self.config.channels());
        let rendered = &self.harness.scratch_interleaved()[..sample_count];
        let mut nan_inf_samples = 0_u64;
        for &sample in rendered {
            if !sample.is_finite() {
                nan_inf_samples = nan_inf_samples.saturating_add(1);
            }
        }
        Ok(SoakStepSample {
            step,
            nan_inf_samples,
        })
    }

    pub fn run_deterministic<FPlan, FFlush>(
        &mut self,
        processor: &mut AudioRenderProcessor,
        controller: &mut AudioEngineController,
        mut plan_provider: FPlan,
        mut snapshot_flusher: FFlush,
    ) -> Result<SoakReport, SoakRunnerError>
    where
        FPlan: FnMut(u64) -> Option<Box<CompiledRenderPlan>>,
        FFlush: FnMut(u64, EngineSnapshot, RealtimePerfSnapshot),
    {
        let total_callbacks = self.config.total_callbacks();
        let trend_interval = self.config.trend_window_callbacks();
        let swap_interval = self.config.plan_swap_interval();
        let flush_interval = self.config.snapshot_flush_interval();
        let pattern = self.config.frame_pattern().to_vec();
        let pattern_len = pattern.len();

        let mut total_frames_rendered = 0_u64;
        let mut max_true_peak_dbtp = SILENCE_DBFS as f32;
        let mut rendered_nan_inf_count = 0_u64;
        let mut plan_swaps_requested = 0_u64;
        let mut plan_swaps_rejected_queue_full = 0_u64;
        let mut plans_retired = 0_u64;
        let mut snapshots_flushed = 0_u64;
        let mut published_telemetry_snapshots = 0_u64;
        let mut last_swap_deferred = 0_u64;
        let mut trend_windows = Vec::new();

        for step_idx in 1_u64..=total_callbacks {
            if swap_interval > 0 && step_idx % swap_interval == 0 {
                plans_retired =
                    plans_retired.saturating_add(controller.drain_retired_plans() as u64);
                if let Some(plan) = plan_provider(step_idx) {
                    plan_swaps_requested = plan_swaps_requested.saturating_add(1);
                    if let Err(AudioError::PlanQueueFull) = controller.push_plan(plan) {
                        plan_swaps_rejected_queue_full =
                            plan_swaps_rejected_queue_full.saturating_add(1);
                    }
                }
            }

            let frames = pattern[((step_idx - 1) as usize) % pattern_len];
            let simulated_elapsed_us = self.simulated_elapsed_us_for_frames(frames);
            let pre_snap = controller.latest_snapshot();
            let sample = self.run_rt_step(
                processor,
                frames,
                pre_snap.active_voices,
                simulated_elapsed_us,
            )?;
            total_frames_rendered = total_frames_rendered.saturating_add(u64::from(frames));
            rendered_nan_inf_count = rendered_nan_inf_count.saturating_add(sample.nan_inf_samples);
            if sample.step.true_peak_dbtp > max_true_peak_dbtp {
                max_true_peak_dbtp = sample.step.true_peak_dbtp;
            }
            if sample.step.published_snapshot {
                published_telemetry_snapshots = published_telemetry_snapshots.saturating_add(1);
            }

            if flush_interval > 0 && step_idx % flush_interval == 0 {
                let eng_snap = controller.latest_snapshot();
                let perf_snap = self.subscriber.latest();
                snapshot_flusher(step_idx, eng_snap, perf_snap);
                snapshots_flushed = snapshots_flushed.saturating_add(1);
            }

            if step_idx % trend_interval == 0 || step_idx == total_callbacks {
                plans_retired =
                    plans_retired.saturating_add(controller.drain_retired_plans() as u64);
                let eng_snap = controller.latest_snapshot();
                let swap_deferred_delta = eng_snap
                    .swap_deferred_count
                    .saturating_sub(last_swap_deferred);
                last_swap_deferred = eng_snap.swap_deferred_count;
                let window_index = trend_windows.len() as u32;
                let monitor = self.harness.monitor();
                trend_windows.push(SoakTrendWindow {
                    window_index,
                    callbacks_completed: step_idx,
                    total_frames_rendered,
                    p50_us: monitor.p50_us(),
                    p95_us: monitor.p95_us(),
                    p99_us: monitor.p99_us(),
                    max_us: monitor.max_us(),
                    xrun_count: monitor.xrun_count(),
                    nan_inf_count: eng_snap.nan_inf_count.max(rendered_nan_inf_count),
                    swap_deferred_count: eng_snap.swap_deferred_count,
                    swap_deferred_delta,
                    active_revision: eng_snap.active_revision,
                    peak_cpu_load_pct: monitor.peak_cpu_load_pct(),
                    overload_level: monitor.overload_level(),
                });
            }
        }

        plans_retired = plans_retired.saturating_add(controller.drain_retired_plans() as u64);
        let final_eng_snap = controller.latest_snapshot();
        Ok(self.build_report(
            total_frames_rendered,
            max_true_peak_dbtp,
            final_eng_snap.nan_inf_count.max(rendered_nan_inf_count),
            final_eng_snap.swap_deferred_count,
            plan_swaps_requested,
            plan_swaps_rejected_queue_full,
            plans_retired,
            snapshots_flushed,
            published_telemetry_snapshots,
            final_eng_snap.active_revision,
            trend_windows,
        ))
    }

    pub fn run_concurrent<FPlan, FFlush>(
        &mut self,
        processor: &mut AudioRenderProcessor,
        controller: &mut AudioEngineController,
        plan_provider: FPlan,
        snapshot_flusher: FFlush,
    ) -> Result<SoakReport, SoakRunnerError>
    where
        FPlan: FnMut(u64) -> Option<Box<CompiledRenderPlan>> + Send,
        FFlush: FnMut(u64, EngineSnapshot, RealtimePerfSnapshot) + Send,
    {
        let total_callbacks = self.config.total_callbacks();
        let trend_interval = self.config.trend_window_callbacks();
        let swap_interval = self.config.plan_swap_interval();
        let flush_interval = self.config.snapshot_flush_interval();
        let pattern = self.config.frame_pattern().to_vec();
        let pattern_len = pattern.len();

        let completed_callbacks = AtomicU64::new(0);
        let done = AtomicBool::new(false);
        let latest_swap_deferred = AtomicU64::new(0);
        let latest_engine_nan_inf = AtomicU64::new(0);
        let latest_active_revision = AtomicU64::new(0);
        let latest_active_voices = AtomicU64::new(0);

        let (
            rt_result,
            (
                plan_swaps_requested,
                plan_swaps_rejected_queue_full,
                plans_retired,
                snapshots_flushed,
                final_eng_snap,
            ),
        ) = thread::scope(|scope| {
            let completed_ref = &completed_callbacks;
            let done_ref = &done;
            let deferred_ref = &latest_swap_deferred;
            let nan_ref = &latest_engine_nan_inf;
            let rev_ref = &latest_active_revision;
            let voices_ref = &latest_active_voices;

            let control_handle = scope.spawn(move || {
                let mut plan_provider = plan_provider;
                let mut snapshot_flusher = snapshot_flusher;
                let mut swaps_requested = 0_u64;
                let mut swaps_rejected = 0_u64;
                let mut retired = 0_u64;
                let mut flushed = 0_u64;
                let mut next_swap_at = if swap_interval > 0 {
                    swap_interval
                } else {
                    u64::MAX
                };
                let mut next_flush_at = if flush_interval > 0 {
                    flush_interval
                } else {
                    u64::MAX
                };

                loop {
                    let current = completed_ref.load(Ordering::Acquire);
                    retired = retired.saturating_add(controller.drain_retired_plans() as u64);

                    let eng_snap = controller.latest_snapshot();
                    deferred_ref.store(eng_snap.swap_deferred_count, Ordering::Release);
                    nan_ref.store(eng_snap.nan_inf_count, Ordering::Release);
                    rev_ref.store(eng_snap.active_revision, Ordering::Release);
                    voices_ref.store(u64::from(eng_snap.active_voices), Ordering::Release);

                    while current >= next_swap_at && next_swap_at <= total_callbacks {
                        retired = retired.saturating_add(controller.drain_retired_plans() as u64);
                        if let Some(plan) = plan_provider(next_swap_at) {
                            swaps_requested = swaps_requested.saturating_add(1);
                            if let Err(AudioError::PlanQueueFull) = controller.push_plan(plan) {
                                swaps_rejected = swaps_rejected.saturating_add(1);
                            }
                        }
                        next_swap_at = next_swap_at.saturating_add(swap_interval);
                    }

                    while current >= next_flush_at && next_flush_at <= total_callbacks {
                        let snap = controller.latest_snapshot();
                        let perf = controller.latest_perf_snapshot();
                        snapshot_flusher(next_flush_at, snap, perf);
                        flushed = flushed.saturating_add(1);
                        next_flush_at = next_flush_at.saturating_add(flush_interval);
                    }

                    if done_ref.load(Ordering::Acquire) {
                        retired = retired.saturating_add(controller.drain_retired_plans() as u64);
                        break;
                    }
                    thread::yield_now();
                }

                let final_snap = controller.latest_snapshot();
                (
                    swaps_requested,
                    swaps_rejected,
                    retired,
                    flushed,
                    final_snap,
                )
            });

            let mut total_frames_rendered = 0_u64;
            let mut max_true_peak_dbtp = SILENCE_DBFS as f32;
            let mut rendered_nan_inf_count = 0_u64;
            let mut published_telemetry_snapshots = 0_u64;
            let mut last_swap_deferred = 0_u64;
            let mut trend_windows = Vec::new();

            let mut rt_err: Option<SoakRunnerError> = None;

            for step_idx in 1_u64..=total_callbacks {
                let frames = pattern[((step_idx - 1) as usize) % pattern_len];
                let simulated_elapsed_us = self.simulated_elapsed_us_for_frames(frames);
                let voices = latest_active_voices.load(Ordering::Acquire) as u32;
                match self.run_rt_step(processor, frames, voices, simulated_elapsed_us) {
                    Ok(sample) => {
                        total_frames_rendered =
                            total_frames_rendered.saturating_add(u64::from(frames));
                        rendered_nan_inf_count =
                            rendered_nan_inf_count.saturating_add(sample.nan_inf_samples);
                        if sample.step.true_peak_dbtp > max_true_peak_dbtp {
                            max_true_peak_dbtp = sample.step.true_peak_dbtp;
                        }
                        if sample.step.published_snapshot {
                            published_telemetry_snapshots =
                                published_telemetry_snapshots.saturating_add(1);
                        }
                    }
                    Err(err) => {
                        rt_err = Some(err);
                        break;
                    }
                }

                completed_callbacks.store(step_idx, Ordering::Release);

                if step_idx % trend_interval == 0 || step_idx == total_callbacks {
                    let deferred_now = latest_swap_deferred.load(Ordering::Acquire);
                    let eng_nan_now = latest_engine_nan_inf.load(Ordering::Acquire);
                    let rev_now = latest_active_revision.load(Ordering::Acquire);
                    let swap_deferred_delta = deferred_now.saturating_sub(last_swap_deferred);
                    last_swap_deferred = deferred_now;
                    let window_index = trend_windows.len() as u32;
                    let monitor = self.harness.monitor();
                    trend_windows.push(SoakTrendWindow {
                        window_index,
                        callbacks_completed: step_idx,
                        total_frames_rendered,
                        p50_us: monitor.p50_us(),
                        p95_us: monitor.p95_us(),
                        p99_us: monitor.p99_us(),
                        max_us: monitor.max_us(),
                        xrun_count: monitor.xrun_count(),
                        nan_inf_count: eng_nan_now.max(rendered_nan_inf_count),
                        swap_deferred_count: deferred_now,
                        swap_deferred_delta,
                        active_revision: rev_now,
                        peak_cpu_load_pct: monitor.peak_cpu_load_pct(),
                        overload_level: monitor.overload_level(),
                    });
                }
            }

            done.store(true, Ordering::Release);
            let control_stats = control_handle.join().unwrap_or_default();

            let rt_outcome = match rt_err {
                Some(err) => Err(err),
                None => Ok((
                    total_frames_rendered,
                    max_true_peak_dbtp,
                    rendered_nan_inf_count,
                    published_telemetry_snapshots,
                    trend_windows,
                )),
            };

            (rt_outcome, control_stats)
        });

        let (
            total_frames_rendered,
            max_true_peak_dbtp,
            rendered_nan_inf_count,
            published_telemetry_snapshots,
            trend_windows,
        ) = rt_result?;

        Ok(self.build_report(
            total_frames_rendered,
            max_true_peak_dbtp,
            final_eng_snap.nan_inf_count.max(rendered_nan_inf_count),
            final_eng_snap.swap_deferred_count,
            plan_swaps_requested,
            plan_swaps_rejected_queue_full,
            plans_retired,
            snapshots_flushed,
            published_telemetry_snapshots,
            final_eng_snap.active_revision,
            trend_windows,
        ))
    }

    fn simulated_elapsed_us_for_frames(&self, frames: u32) -> Option<f64> {
        match self.config.clock_mode() {
            SoakClockMode::WallClock => None,
            SoakClockMode::DeterministicScale { budget_fraction } => Some(
                self.config
                    .buffer_policy()
                    .nominal()
                    .budget_us_for_frames(frames)
                    * budget_fraction,
            ),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn build_report(
        &self,
        total_frames_rendered: u64,
        max_true_peak_dbtp: f32,
        nan_inf_count: u64,
        swap_deferred_count: u64,
        plan_swaps_requested: u64,
        plan_swaps_rejected_queue_full: u64,
        plans_retired: u64,
        snapshots_flushed: u64,
        published_telemetry_snapshots: u64,
        final_active_revision: u64,
        trend_windows: Vec<SoakTrendWindow>,
    ) -> SoakReport {
        let monitor = self.harness.monitor();
        let nominal = self.config.buffer_policy().nominal();
        let budget_us = nominal.budget_us();
        let p99_us = monitor.p99_us();
        let p99_budget_ratio = if budget_us > 0.0 {
            p99_us / budget_us
        } else {
            0.0
        };
        let simulated_audio_seconds =
            (total_frames_rendered as f64) / f64::from(nominal.sample_rate_hz());
        let sustained_backpressure = detect_sustained_backpressure(
            &trend_windows,
            self.config.sustained_backpressure_windows(),
        );

        SoakReport {
            callbacks_executed: monitor.callback_count(),
            total_frames_rendered,
            simulated_audio_seconds,
            observed_min_frames: monitor.observed_min_frames(),
            observed_max_frames: monitor.observed_max_frames(),
            p50_us: monitor.p50_us(),
            p95_us: monitor.p95_us(),
            p99_us,
            max_us: monitor.max_us(),
            budget_us,
            p99_budget_ratio,
            peak_cpu_load_pct: monitor.peak_cpu_load_pct(),
            max_true_peak_dbtp,
            xrun_count: monitor.xrun_count(),
            max_consecutive_xruns: monitor.max_consecutive_xruns(),
            nan_inf_count,
            swap_deferred_count,
            plan_swaps_requested,
            plan_swaps_rejected_queue_full,
            plans_retired,
            snapshots_flushed,
            published_telemetry_snapshots,
            final_active_revision,
            final_overload_level: monitor.overload_level(),
            sustained_backpressure,
            trend_windows,
        }
    }
}

pub fn detect_sustained_backpressure(
    windows: &[SoakTrendWindow],
    consecutive_threshold: usize,
) -> bool {
    if consecutive_threshold == 0 {
        return false;
    }
    let mut consecutive = 0_usize;
    for w in windows {
        if w.swap_deferred_delta > 0 {
            consecutive = consecutive.saturating_add(1);
            if consecutive >= consecutive_threshold {
                return true;
            }
        } else {
            consecutive = 0;
        }
    }
    false
}

fn finite_f32(v: f32) -> f32 {
    if v.is_finite() { v } else { 0.0 }
}

fn finite_f64(v: f64) -> f64 {
    if v.is_finite() { v } else { 0.0 }
}
