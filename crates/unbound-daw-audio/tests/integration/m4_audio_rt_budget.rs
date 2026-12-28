use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Barrier};
use std::thread;

use assert_no_alloc::assert_no_alloc;
use unbound_daw_audio::rt_budget::{
    ALLOWED_BUFFER_FRAMES, ALLOWED_SAMPLE_RATES, CallbackDurationHistogram, OverloadLevel,
    OverloadThresholds, RealtimeBudgetMonitor, RealtimePerfSnapshot, RealtimeStressHarness,
    RtBudgetError, SLIDING_WINDOW_CAPACITY, StreamBufferConfig, StressHarnessConfig,
    VariableBufferPolicy, create_telemetry_channel,
};
use unbound_daw_audio::{BridgeConfig, EngineCommand, create_audio_bridge};
use unbound_daw_core::timebase::SampleRate;
use unbound_daw_dsp::{
    BlockOutput, CompiledRenderPlan, DspNodeRegistry, RenderSeed, build_demo_project,
};

#[test]
fn stream_buffer_config_validates_low_latency_sizes_and_fails_fast() {
    for &sr in &ALLOWED_SAMPLE_RATES {
        for &frames in &ALLOWED_BUFFER_FRAMES {
            let cfg = StreamBufferConfig::new(sr, frames).unwrap();
            assert_eq!(cfg.sample_rate_hz(), sr);
            assert_eq!(cfg.buffer_frames(), frames);
            let expected_us = (f64::from(frames) / f64::from(sr)) * 1_000_000.0;
            assert!((cfg.budget_us() - expected_us).abs() < 1e-6);
        }
    }

    for &invalid_frames in &[0_u32, 16, 32, 96, 192, 2048, 4096] {
        let err = StreamBufferConfig::new(48_000, invalid_frames).unwrap_err();
        assert_eq!(err, RtBudgetError::UnsupportedBufferFrames(invalid_frames));
    }

    for &invalid_sr in &[0_u32, 8_000, 22_050, 44_000, 384_000] {
        let err = StreamBufferConfig::new(invalid_sr, 128).unwrap_err();
        assert_eq!(err, RtBudgetError::UnsupportedSampleRate(invalid_sr));
    }

    let nominal = StreamBufferConfig::new(48_000, 128).unwrap();
    assert!(VariableBufferPolicy::new(nominal, 0, 512).is_err());
    assert!(VariableBufferPolicy::new(nominal, 256, 512).is_err());
    assert!(VariableBufferPolicy::new(nominal, 64, 64).is_err());
    assert!(VariableBufferPolicy::new(nominal, 64, 8192).is_err());
}

#[test]
fn histogram_computes_accurate_percentiles_and_handles_overflow() {
    let mut hist = CallbackDurationHistogram::new();
    assert_eq!(hist.sample_count(), 0);
    assert_eq!(hist.p50_us(), 0.0);
    assert_eq!(hist.p95_us(), 0.0);
    assert_eq!(hist.p99_us(), 0.0);

    for i in 1_u32..=1000 {
        hist.record_us(f64::from(i) * 5.0);
    }

    assert_eq!(hist.sample_count(), 1000);
    assert!((hist.min_us() - 5.0).abs() < 1e-6);
    assert!((hist.max_us() - 5000.0).abs() < 1e-6);
    assert!(hist.p50_us() >= 2400.0 && hist.p50_us() <= 2650.0);
    assert!(hist.p95_us() >= 4500.0 && hist.p95_us() <= 5000.0);
    assert!(hist.p99_us() >= 4750.0 && hist.p99_us() <= 5000.0);
    assert!(hist.p50_us() <= hist.p95_us());
    assert!(hist.p95_us() <= hist.p99_us());
    assert!(hist.p99_us() <= hist.max_us());

    hist.record_us(120_000.0);
    assert!((hist.max_us() - 120_000.0).abs() < 1e-6);
    assert!(hist.percentile_us(100.0) >= 120_000.0 - 1e-6);

    hist.reset();
    assert_eq!(hist.sample_count(), 0);
    assert_eq!(hist.max_us(), 0.0);
}

#[test]
fn xrun_detection_and_overload_level_escalation_and_recovery() {
    let config = StreamBufferConfig::new(48_000, 128).unwrap();
    let thresholds = OverloadThresholds::new(70.0, 90.0, 1).unwrap();
    let mut monitor = RealtimeBudgetMonitor::new(config, thresholds);
    let budget_us = config.budget_us();

    let healthy = monitor.record_callback(128, budget_us * 0.35);
    assert!(!healthy.is_xrun);
    assert_eq!(healthy.total_xruns, 0);
    assert_eq!(healthy.consecutive_xruns, 0);
    assert_eq!(healthy.overload_level, OverloadLevel::Healthy);

    let elevated = monitor.record_callback(128, budget_us * 0.78);
    assert!(!elevated.is_xrun);
    assert_eq!(elevated.total_xruns, 0);
    assert_eq!(elevated.overload_level, OverloadLevel::Elevated);

    let xrun1 = monitor.record_callback(128, budget_us * 1.15);
    assert!(xrun1.is_xrun);
    assert_eq!(xrun1.total_xruns, 1);
    assert_eq!(xrun1.consecutive_xruns, 1);
    assert_eq!(xrun1.overload_level, OverloadLevel::Critical);

    let xrun2 = monitor.record_callback(128, budget_us * 1.40);
    assert!(xrun2.is_xrun);
    assert_eq!(xrun2.total_xruns, 2);
    assert_eq!(xrun2.consecutive_xruns, 2);
    assert_eq!(monitor.max_consecutive_xruns(), 2);
    assert_eq!(xrun2.overload_level, OverloadLevel::Critical);

    let mut last_level = OverloadLevel::Critical;
    for _ in 0..(SLIDING_WINDOW_CAPACITY + 4) {
        let outcome = monitor.record_callback(128, budget_us * 0.25);
        assert!(!outcome.is_xrun);
        assert_eq!(outcome.consecutive_xruns, 0);
        last_level = outcome.overload_level;
    }
    assert_eq!(last_level, OverloadLevel::Healthy);
    assert_eq!(monitor.xrun_count(), 2);
}

#[test]
fn hot_path_zero_alloc_variable_frame_stress_run_and_snapshot_roundtrip() {
    let project = build_demo_project().unwrap();
    let registry = DspNodeRegistry::new();
    let sr = SampleRate::new(48_000).unwrap();
    let seed = RenderSeed::new(0xA421_7001);
    let plan = Box::new(CompiledRenderPlan::compile(&project, sr, seed, &registry).unwrap());

    let (mut controller, mut processor) = create_audio_bridge(sr, BridgeConfig::standard());
    controller.push_plan(plan).unwrap();
    controller.send_command(EngineCommand::Play).unwrap();

    let nominal = StreamBufferConfig::new(48_000, 128).unwrap();
    let policy = VariableBufferPolicy::new(nominal, 64, 512).unwrap();
    let harness_cfg =
        StressHarnessConfig::new(policy, 2, 4, OverloadThresholds::standard()).unwrap();
    let (mut harness, mut subscriber) = RealtimeStressHarness::new(harness_cfg).unwrap();

    let mut schedule = Vec::with_capacity(256);
    let pattern = [64_u32, 128, 256, 512, 128, 64, 512, 256];
    for i in 0..256 {
        schedule.push(pattern[i % pattern.len()]);
    }

    let summary = assert_no_alloc(|| {
        let summary = harness.run_schedule(&mut processor, &schedule, 32).unwrap();
        let _latest = subscriber.latest();
        summary
    });

    assert_eq!(summary.callbacks_executed, 256);
    assert_eq!(summary.observed_min_frames, 64);
    assert_eq!(summary.observed_max_frames, 512);
    assert!(summary.published_snapshots >= 64);
    assert!(summary.p50_us <= summary.p95_us);
    assert!(summary.p95_us <= summary.p99_us);
    assert!(summary.p99_us <= summary.max_us);
    assert!(summary.max_true_peak_dbtp.is_finite());

    let snap = subscriber.latest();
    assert_eq!(snap.sample_rate, 48_000);
    assert_eq!(snap.active_voices, 32);
    assert_eq!(snap.callback_count, 256);
    assert!(snap.sequence >= 64);
    assert!(snap.true_peak_dbtp.is_finite());

    let json = snap.to_json();
    let decoded = RealtimePerfSnapshot::from_json(&json).unwrap();
    assert_eq!(decoded.sample_rate, snap.sample_rate);
    assert_eq!(decoded.buffer_frames, snap.buffer_frames);
    assert_eq!(decoded.active_voices, snap.active_voices);
    assert_eq!(decoded.xrun_count, snap.xrun_count);
    assert_eq!(decoded.consecutive_xruns, snap.consecutive_xruns);
    assert_eq!(decoded.callback_count, snap.callback_count);
    assert_eq!(decoded.overload_level, snap.overload_level);
    assert_eq!(decoded.sequence, snap.sequence);
    assert!((decoded.cpu_load_pct - snap.cpu_load_pct).abs() < 1e-4);
    assert!((decoded.callback_p99_us - snap.callback_p99_us).abs() < 1e-4);
    assert!((decoded.budget_us - snap.budget_us).abs() < 1e-4);
    assert!((decoded.true_peak_dbtp - snap.true_peak_dbtp).abs() < 1e-4);

    assert!(RealtimePerfSnapshot::from_json("{}").is_err());
    assert!(RealtimePerfSnapshot::from_json("not-json").is_err());
}

#[test]
fn simulated_xrun_inside_harness_forces_immediate_telemetry_publish_zero_alloc() {
    let project = build_demo_project().unwrap();
    let registry = DspNodeRegistry::new();
    let sr = SampleRate::new(48_000).unwrap();
    let seed = RenderSeed::new(0xBEEF_0217);
    let plan = Box::new(CompiledRenderPlan::compile(&project, sr, seed, &registry).unwrap());

    let (mut controller, mut processor) = create_audio_bridge(sr, BridgeConfig::standard());
    controller.push_plan(plan).unwrap();
    controller.send_command(EngineCommand::Play).unwrap();

    let nominal = StreamBufferConfig::new(48_000, 128).unwrap();
    let policy = VariableBufferPolicy::new(nominal, 64, 512).unwrap();
    let harness_cfg =
        StressHarnessConfig::new(policy, 2, 16, OverloadThresholds::standard()).unwrap();
    let (mut harness, mut subscriber) = RealtimeStressHarness::new(harness_cfg).unwrap();

    let report = assert_no_alloc(|| {
        harness
            .run_callback_step(&mut processor, 128, 24, Some(nominal.budget_us() * 1.5))
            .unwrap()
    });

    assert!(report.outcome.is_xrun);
    assert!(report.published_snapshot);
    assert_eq!(report.outcome.overload_level, OverloadLevel::Critical);

    let snap = subscriber.latest();
    assert_eq!(snap.xrun_count, 1);
    assert_eq!(snap.consecutive_xruns, 1);
    assert_eq!(snap.overload_level, OverloadLevel::Critical);
    assert_eq!(snap.active_voices, 24);
    assert_eq!(snap.sequence, 1);
}

#[test]
fn triple_buffer_concurrent_telemetry_reads_are_tear_free() {
    let config = StreamBufferConfig::new(48_000, 128).unwrap();
    let initial = RealtimePerfSnapshot::initial(config);
    let (mut publisher, mut subscriber) = create_telemetry_channel(initial, 1).unwrap();
    let done = Arc::new(AtomicBool::new(false));
    let done_reader = Arc::clone(&done);
    let start_barrier = Arc::new(Barrier::new(2));
    let reader_barrier = Arc::clone(&start_barrier);

    let reader_handle = thread::spawn(move || {
        reader_barrier.wait();
        let mut last_seq = 0_u64;
        let mut observations = 0_u64;
        while !done_reader.load(Ordering::Acquire) {
            let snap = subscriber.latest();
            assert!(snap.sequence >= last_seq);
            last_seq = snap.sequence;
            if snap.sequence > 0 {
                assert_eq!(snap.sample_rate, 48_000);
                assert_eq!(snap.callback_count, snap.sequence);
                let expected_budget = config.budget_us_for_frames(snap.buffer_frames);
                assert!((snap.budget_us - expected_budget).abs() < 1e-6);
                assert!(snap.callback_p50_us <= snap.callback_p95_us + 1e-6);
                assert!(snap.callback_p95_us <= snap.callback_p99_us + 1e-6);
                assert!(snap.callback_p99_us <= snap.callback_max_us + 1e-6);
                assert_eq!(snap.active_voices, (snap.sequence % 64) as u32);
                observations += 1;
            }
        }
        let final_snap = subscriber.latest();
        assert!(final_snap.sequence >= last_seq);
        if final_snap.sequence > 0 {
            assert_eq!(final_snap.sample_rate, 48_000);
            assert_eq!(final_snap.callback_count, final_snap.sequence);
            let expected_budget = config.budget_us_for_frames(final_snap.buffer_frames);
            assert!((final_snap.budget_us - expected_budget).abs() < 1e-6);
            assert!(final_snap.callback_p50_us <= final_snap.callback_p95_us + 1e-6);
            assert!(final_snap.callback_p95_us <= final_snap.callback_p99_us + 1e-6);
            assert!(final_snap.callback_p99_us <= final_snap.callback_max_us + 1e-6);
            assert_eq!(final_snap.active_voices, (final_snap.sequence % 64) as u32);
            observations += 1;
        }
        observations
    });

    let mut monitor = RealtimeBudgetMonitor::new(config, OverloadThresholds::standard());
    let frames_cycle = [64_u32, 128, 256, 512];
    start_barrier.wait();
    for step in 1_u64..=4096 {
        let frames = frames_cycle[(step as usize) % frames_cycle.len()];
        let elapsed_us = 120.0 + ((step % 50) as f64) * 10.0;
        let _ = monitor.record_callback(frames, elapsed_us);
        let snap = monitor.build_snapshot((step % 64) as u32, -6.0, step);
        publisher.publish_immediate(snap);
    }

    done.store(true, Ordering::Release);
    let observations = reader_handle.join().unwrap();
    assert!(observations > 0);
}

#[test]
fn audio_render_processor_publishes_real_lock_free_rt_budget_and_active_voices() {
    let project = build_demo_project().unwrap();
    let registry = DspNodeRegistry::new();
    let sr = SampleRate::new(48_000).unwrap();
    let seed = RenderSeed::new(0xC0DE_4040);
    let plan = Box::new(CompiledRenderPlan::compile(&project, sr, seed, &registry).unwrap());

    let (mut controller, mut processor) = create_audio_bridge(sr, BridgeConfig::standard());
    controller.push_plan(plan).unwrap();

    let mut out = BlockOutput::zeroed();
    let (idle_perf, playing_perf, playing_snap, reset_perf) = assert_no_alloc(|| {
        for _ in 0..4 {
            processor.process_block(&mut out);
        }
        let idle_perf = controller.latest_perf_snapshot();

        controller.send_command(EngineCommand::Play).unwrap();
        for _ in 0..16 {
            processor.process_block(&mut out);
        }
        let playing_perf = controller.latest_perf_snapshot();
        let playing_snap = controller.latest_snapshot();

        controller
            .send_command(EngineCommand::ResetRtBudget)
            .unwrap();
        processor.process_block(&mut out);
        let reset_perf = controller.latest_perf_snapshot();

        (idle_perf, playing_perf, playing_snap, reset_perf)
    });

    assert_eq!(idle_perf.callback_count, 4);
    assert!(idle_perf.sequence >= 4);
    assert_eq!(idle_perf.active_voices, 0);
    assert!(idle_perf.callback_max_us > 0.0);

    assert_eq!(playing_perf.callback_count, 20);
    assert!(playing_perf.sequence > idle_perf.sequence);
    assert!(playing_perf.active_voices > 0);
    assert!(playing_perf.callback_p99_us > 0.0);
    assert_eq!(playing_snap.active_voices, playing_perf.active_voices);
    assert!(playing_snap.track_perf_count > 0);
    let active_track_voices: u32 = playing_snap.track_perfs
        [..usize::from(playing_snap.track_perf_count)]
        .iter()
        .map(|t| t.active_voices)
        .sum();
    assert_eq!(active_track_voices, playing_perf.active_voices);

    assert_eq!(reset_perf.callback_count, 1);
    assert!(reset_perf.sequence > playing_perf.sequence);
}
