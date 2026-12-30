use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use assert_no_alloc::assert_no_alloc;
use unbound_daw_audio::rt_budget::{
    DEFAULT_SOAK_FRAME_PATTERN, DEFAULT_SUSTAINED_BACKPRESSURE_WINDOWS, OverloadLevel,
    OverloadThresholds, RealtimePerfSnapshot, RtBudgetError, SoakClockMode, SoakGateThresholds,
    SoakRunner, SoakRunnerConfig, SoakRunnerError, SoakTrendWindow, StreamBufferConfig,
    VariableBufferPolicy, detect_sustained_backpressure,
};
use unbound_daw_audio::{BridgeConfig, EngineCommand, create_audio_bridge};
use unbound_daw_core::id::ProjectRevision;
use unbound_daw_core::timebase::SampleRate;
use unbound_daw_dsp::{CompiledRenderPlan, DspNodeRegistry, RenderSeed, build_demo_project};

fn profile_clock_mode() -> SoakClockMode {
    if cfg!(debug_assertions) {
        SoakClockMode::DeterministicScale {
            budget_fraction: 0.25,
        }
    } else {
        SoakClockMode::WallClock
    }
}

fn unique_temp_dir(tag: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let dir = std::env::temp_dir().join(format!(
        "unbound_daw_m9_soak_{tag}_{}_{}",
        std::process::id(),
        nanos
    ));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn compile_demo_plan(sr: SampleRate, seed_val: u64, revision: u64) -> Box<CompiledRenderPlan> {
    let mut project = (*build_demo_project().unwrap()).clone();
    project.revision = ProjectRevision::new(revision);
    let project = Arc::new(project);
    let registry = DspNodeRegistry::new();
    let seed = RenderSeed::new(seed_val);
    Box::new(CompiledRenderPlan::compile(&project, sr, seed, &registry).unwrap())
}

#[test]
fn soak_config_and_gate_thresholds_fail_fast_on_invalid_inputs() {
    let nominal = StreamBufferConfig::new(48_000, 128).unwrap();
    let policy = VariableBufferPolicy::new(nominal, 64, 512).unwrap();
    let thresholds = OverloadThresholds::standard();

    assert_eq!(
        SoakRunnerConfig::new(
            policy,
            2,
            4,
            thresholds,
            vec![],
            100,
            20,
            10,
            10,
            3,
            SoakClockMode::WallClock,
        )
        .unwrap_err(),
        SoakRunnerError::EmptyFramePattern
    );
    assert_eq!(
        SoakRunnerConfig::new(
            policy,
            2,
            4,
            thresholds,
            vec![64, 1024],
            100,
            20,
            10,
            10,
            3,
            SoakClockMode::WallClock,
        )
        .unwrap_err(),
        SoakRunnerError::Budget(RtBudgetError::CallbackFramesOutOfBounds {
            frames: 1024,
            min_frames: 64,
            max_frames: 512,
        })
    );
    assert_eq!(
        SoakRunnerConfig::new(
            policy,
            2,
            4,
            thresholds,
            DEFAULT_SOAK_FRAME_PATTERN.to_vec(),
            0,
            20,
            10,
            10,
            3,
            SoakClockMode::WallClock,
        )
        .unwrap_err(),
        SoakRunnerError::ZeroTotalCallbacks
    );
    assert_eq!(
        SoakRunnerConfig::new(
            policy,
            2,
            4,
            thresholds,
            DEFAULT_SOAK_FRAME_PATTERN.to_vec(),
            100,
            0,
            10,
            10,
            3,
            SoakClockMode::WallClock,
        )
        .unwrap_err(),
        SoakRunnerError::ZeroTrendWindowCallbacks
    );
    assert_eq!(
        SoakRunnerConfig::new(
            policy,
            2,
            4,
            thresholds,
            DEFAULT_SOAK_FRAME_PATTERN.to_vec(),
            100,
            20,
            10,
            10,
            0,
            SoakClockMode::WallClock,
        )
        .unwrap_err(),
        SoakRunnerError::ZeroBackpressureWindowThreshold
    );
    assert_eq!(
        SoakRunnerConfig::new(
            policy,
            2,
            4,
            thresholds,
            DEFAULT_SOAK_FRAME_PATTERN.to_vec(),
            100,
            20,
            10,
            10,
            3,
            SoakClockMode::DeterministicScale {
                budget_fraction: 0.0,
            },
        )
        .unwrap_err(),
        SoakRunnerError::InvalidClockBudgetFraction(0.0)
    );

    assert!(SoakGateThresholds::new(0, 0, 0.0, true).is_err());
    assert!(SoakGateThresholds::new(0, 0, -0.5, true).is_err());
    assert!(SoakGateThresholds::new(0, 0, f64::NAN, true).is_err());
    assert!(SoakGateThresholds::new(0, 0, f64::INFINITY, true).is_err());
}

#[test]
fn deterministic_variable_frame_soak_with_hot_swaps_and_snapshot_flush_passes_gate() {
    let sr = SampleRate::new(48_000).unwrap();
    let (mut controller, mut processor) = create_audio_bridge(sr, BridgeConfig::standard());
    controller
        .push_plan(compile_demo_plan(sr, 0x9001, 1))
        .unwrap();
    controller.send_command(EngineCommand::Play).unwrap();

    let nominal = StreamBufferConfig::new(48_000, 128).unwrap();
    let policy = VariableBufferPolicy::new(nominal, 64, 512).unwrap();
    let cfg = SoakRunnerConfig::new(
        policy,
        2,
        8,
        OverloadThresholds::standard(),
        DEFAULT_SOAK_FRAME_PATTERN.to_vec(),
        5_000,
        500,
        250,
        500,
        DEFAULT_SUSTAINED_BACKPRESSURE_WINDOWS,
        profile_clock_mode(),
    )
    .unwrap();
    let mut runner = SoakRunner::new(cfg).unwrap();

    let mut precompiled_plans: Vec<Box<CompiledRenderPlan>> = (2_u64..=25)
        .map(|rev| compile_demo_plan(sr, 0x9000 + rev, rev))
        .collect();
    precompiled_plans.reverse();

    let temp_dir = unique_temp_dir("deterministic");
    let flushed_files = Arc::new(AtomicU64::new(0));
    let flushed_counter = Arc::clone(&flushed_files);
    let temp_dir_clone = temp_dir.clone();

    let report = runner
        .run_deterministic(
            &mut processor,
            &mut controller,
            |_step_idx| precompiled_plans.pop(),
            move |step_idx, _eng_snap, perf_snap| {
                let path = temp_dir_clone.join(format!("snap_{step_idx}.json"));
                fs::write(&path, perf_snap.to_json()).unwrap();
                flushed_counter.fetch_add(1, Ordering::Relaxed);
            },
        )
        .unwrap();

    assert_eq!(report.callbacks_executed, 5_000);
    assert!(report.simulated_audio_seconds >= 20.0);
    assert_eq!(report.observed_min_frames, 64);
    assert_eq!(report.observed_max_frames, 512);
    assert_eq!(report.xrun_count, 0);
    assert_eq!(report.nan_inf_count, 0);
    assert!(!report.sustained_backpressure);
    assert!(report.p50_us <= report.p95_us);
    assert!(report.p95_us <= report.p99_us);
    assert!(report.p99_us <= report.max_us);
    assert!(report.plan_swaps_requested >= 20);
    assert_eq!(report.plan_swaps_rejected_queue_full, 0);
    assert!(report.plans_retired >= 19);
    assert!(report.final_active_revision >= 20);
    assert_eq!(report.snapshots_flushed, 10);
    assert_eq!(flushed_files.load(Ordering::Relaxed), 10);
    assert_eq!(report.trend_windows.len(), 10);
    assert!(report.max_true_peak_dbtp.is_finite());

    let last_snap_raw = fs::read_to_string(temp_dir.join("snap_5000.json")).unwrap();
    let decoded = RealtimePerfSnapshot::from_json(&last_snap_raw).unwrap();
    assert_eq!(decoded.sample_rate, 48_000);
    assert_eq!(decoded.xrun_count, 0);

    let json = report.to_json();
    assert!(json.contains("\"callbacks_executed\":5000"));
    assert!(json.contains("\"xrun_count\":0"));
    assert!(json.contains("\"nan_inf_count\":0"));
    assert!(json.contains("\"sustained_backpressure\":false"));
    assert!(json.contains("\"trend_windows\":["));

    let max_ratio = if cfg!(debug_assertions) { 1.0 } else { 0.6 };
    let gate = SoakGateThresholds::new(0, 0, max_ratio, true).unwrap();
    let verdict = report.evaluate_gate(gate);
    assert!(verdict.passed);

    let _ = fs::remove_dir_all(&temp_dir);
}

#[test]
fn concurrent_soak_with_parallel_plan_swaps_and_snapshot_persistence_has_zero_xruns_and_no_backpressure()
 {
    let sr = SampleRate::new(48_000).unwrap();
    let (mut controller, mut processor) = create_audio_bridge(sr, BridgeConfig::standard());
    controller
        .push_plan(compile_demo_plan(sr, 0xC101, 1))
        .unwrap();
    controller.send_command(EngineCommand::Play).unwrap();

    let nominal = StreamBufferConfig::new(48_000, 128).unwrap();
    let policy = VariableBufferPolicy::new(nominal, 64, 512).unwrap();
    let cfg = SoakRunnerConfig::new(
        policy,
        2,
        8,
        OverloadThresholds::standard(),
        DEFAULT_SOAK_FRAME_PATTERN.to_vec(),
        4_500,
        450,
        300,
        450,
        DEFAULT_SUSTAINED_BACKPRESSURE_WINDOWS,
        profile_clock_mode(),
    )
    .unwrap();
    let mut runner = SoakRunner::new(cfg).unwrap();

    let mut precompiled_plans: Vec<Box<CompiledRenderPlan>> = (2_u64..=20)
        .map(|rev| compile_demo_plan(sr, 0xC100 + rev, rev))
        .collect();
    precompiled_plans.reverse();

    let temp_dir = unique_temp_dir("concurrent");
    let flush_dir = temp_dir.clone();
    let written_count = Arc::new(AtomicU64::new(0));
    let written_counter = Arc::clone(&written_count);

    let report = runner
        .run_concurrent(
            &mut processor,
            &mut controller,
            move |_step_idx| precompiled_plans.pop(),
            move |step_idx, _eng_snap, perf_snap| {
                let path = flush_dir.join(format!("concurrent_snap_{step_idx}.json"));
                fs::write(&path, perf_snap.to_json()).unwrap();
                written_counter.fetch_add(1, Ordering::Relaxed);
            },
        )
        .unwrap();

    assert_eq!(report.callbacks_executed, 4_500);
    assert!(report.simulated_audio_seconds >= 20.0);
    assert_eq!(report.observed_min_frames, 64);
    assert_eq!(report.observed_max_frames, 512);
    assert_eq!(report.xrun_count, 0);
    assert_eq!(report.nan_inf_count, 0);
    assert!(!report.sustained_backpressure);
    assert!(report.p50_us <= report.p95_us);
    assert!(report.p95_us <= report.p99_us);
    assert!(report.p99_us <= report.max_us);
    assert!(report.plan_swaps_requested > 0);
    assert!(report.snapshots_flushed > 0);
    assert_eq!(
        report.snapshots_flushed,
        written_count.load(Ordering::Relaxed)
    );
    assert!(!report.trend_windows.is_empty());

    let max_ratio = if cfg!(debug_assertions) { 1.0 } else { 0.6 };
    let gate = SoakGateThresholds::new(0, 0, max_ratio, true).unwrap();
    let verdict = report.evaluate_gate(gate);
    assert!(verdict.passed);

    let _ = fs::remove_dir_all(&temp_dir);
}

#[test]
fn wall_clock_soak_records_real_latency_percentiles_and_zero_nan_inf() {
    let sr = SampleRate::new(48_000).unwrap();
    let (mut controller, mut processor) = create_audio_bridge(sr, BridgeConfig::standard());
    controller
        .push_plan(compile_demo_plan(sr, 0xD001, 1))
        .unwrap();
    controller.send_command(EngineCommand::Play).unwrap();

    let nominal = StreamBufferConfig::new(48_000, 128).unwrap();
    let policy = VariableBufferPolicy::new(nominal, 64, 512).unwrap();
    let cfg = SoakRunnerConfig::new(
        policy,
        2,
        8,
        OverloadThresholds::standard(),
        DEFAULT_SOAK_FRAME_PATTERN.to_vec(),
        250,
        50,
        0,
        0,
        DEFAULT_SUSTAINED_BACKPRESSURE_WINDOWS,
        SoakClockMode::WallClock,
    )
    .unwrap();
    let mut runner = SoakRunner::new(cfg).unwrap();

    let report = runner
        .run_deterministic(&mut processor, &mut controller, |_| None, |_, _, _| {})
        .unwrap();

    assert_eq!(report.callbacks_executed, 250);
    assert_eq!(report.observed_min_frames, 64);
    assert_eq!(report.observed_max_frames, 512);
    assert_eq!(report.nan_inf_count, 0);
    assert!(report.p50_us > 0.0);
    assert!(report.p50_us <= report.p95_us);
    assert!(report.p95_us <= report.p99_us);
    assert!(report.p99_us <= report.max_us);
    assert_eq!(report.trend_windows.len(), 5);
}

#[test]
fn rt_callback_path_is_strictly_zero_alloc_across_variable_frames_and_plan_crossfade() {
    let sr = SampleRate::new(48_000).unwrap();
    let (mut controller, mut processor) = create_audio_bridge(sr, BridgeConfig::standard());
    let plan_a = compile_demo_plan(sr, 0xA001, 1);
    let plan_b = compile_demo_plan(sr, 0xA002, 2);
    let plan_c = compile_demo_plan(sr, 0xA003, 3);
    controller.push_plan(plan_a).unwrap();
    controller.send_command(EngineCommand::Play).unwrap();

    let nominal = StreamBufferConfig::new(48_000, 128).unwrap();
    let policy = VariableBufferPolicy::new(nominal, 64, 512).unwrap();
    let cfg = SoakRunnerConfig::new(
        policy,
        2,
        4,
        OverloadThresholds::standard(),
        DEFAULT_SOAK_FRAME_PATTERN.to_vec(),
        128,
        32,
        0,
        0,
        DEFAULT_SUSTAINED_BACKPRESSURE_WINDOWS,
        profile_clock_mode(),
    )
    .unwrap();
    let mut runner = SoakRunner::new(cfg).unwrap();

    let (total_nan_inf, total_xruns, latest_snap) = assert_no_alloc(|| {
        let mut nan_inf_acc = 0_u64;
        let mut xrun_acc = 0_u64;

        for idx in 0..20 {
            let frames = DEFAULT_SOAK_FRAME_PATTERN[idx % DEFAULT_SOAK_FRAME_PATTERN.len()];
            let sim_us = if cfg!(debug_assertions) {
                Some(nominal.budget_us_for_frames(frames) * 0.25)
            } else {
                None
            };
            let sample = runner
                .run_rt_step(&mut processor, frames, 16, sim_us)
                .unwrap();
            nan_inf_acc = nan_inf_acc.saturating_add(sample.nan_inf_samples);
            if sample.step.outcome.is_xrun {
                xrun_acc = xrun_acc.saturating_add(1);
            }
        }

        controller.push_plan_without_drain(plan_b).unwrap();
        for idx in 0..40 {
            let frames = DEFAULT_SOAK_FRAME_PATTERN[idx % DEFAULT_SOAK_FRAME_PATTERN.len()];
            let sim_us = if cfg!(debug_assertions) {
                Some(nominal.budget_us_for_frames(frames) * 0.25)
            } else {
                None
            };
            let sample = runner
                .run_rt_step(&mut processor, frames, 16, sim_us)
                .unwrap();
            nan_inf_acc = nan_inf_acc.saturating_add(sample.nan_inf_samples);
            if sample.step.outcome.is_xrun {
                xrun_acc = xrun_acc.saturating_add(1);
            }
        }

        controller.push_plan_without_drain(plan_c).unwrap();
        for idx in 0..40 {
            let frames = DEFAULT_SOAK_FRAME_PATTERN[idx % DEFAULT_SOAK_FRAME_PATTERN.len()];
            let sim_us = if cfg!(debug_assertions) {
                Some(nominal.budget_us_for_frames(frames) * 0.25)
            } else {
                None
            };
            let sample = runner
                .run_rt_step(&mut processor, frames, 16, sim_us)
                .unwrap();
            nan_inf_acc = nan_inf_acc.saturating_add(sample.nan_inf_samples);
            if sample.step.outcome.is_xrun {
                xrun_acc = xrun_acc.saturating_add(1);
            }
        }

        let snap = runner.latest_telemetry_snapshot();
        (nan_inf_acc, xrun_acc, snap)
    });

    let drained = controller.drain_retired_plans();
    assert!(drained >= 2);
    assert_eq!(total_nan_inf, 0);
    assert_eq!(total_xruns, 0);
    assert_eq!(latest_snap.xrun_count, 0);
    assert!(latest_snap.callback_count >= 100);
    assert_eq!(controller.latest_snapshot().active_revision, 3);
}

#[test]
fn sustained_backpressure_detector_flags_continuous_swap_deferral_growth() {
    let make_window = |idx: u32, total: u64, delta: u64| SoakTrendWindow {
        window_index: idx,
        callbacks_completed: u64::from(idx + 1) * 100,
        total_frames_rendered: u64::from(idx + 1) * 12_800,
        p50_us: 120.0,
        p95_us: 200.0,
        p99_us: 250.0,
        max_us: 300.0,
        xrun_count: 0,
        nan_inf_count: 0,
        swap_deferred_count: total,
        swap_deferred_delta: delta,
        active_revision: 1,
        peak_cpu_load_pct: 12.0,
        overload_level: OverloadLevel::Healthy,
    };

    let transient = vec![
        make_window(0, 1, 1),
        make_window(1, 2, 1),
        make_window(2, 2, 0),
        make_window(3, 3, 1),
    ];
    assert!(!detect_sustained_backpressure(&transient, 3));

    let growing = vec![
        make_window(0, 1, 1),
        make_window(1, 3, 2),
        make_window(2, 6, 3),
    ];
    assert!(detect_sustained_backpressure(&growing, 3));
}
