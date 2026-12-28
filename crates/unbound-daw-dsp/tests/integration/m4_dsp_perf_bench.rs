use assert_no_alloc::assert_no_alloc;
use unbound_daw_dsp::perf_bench::{
    DEFAULT_BENCH_SEED, DEFAULT_PARITY_MAX_ABS_DIFF, DEFAULT_PARITY_MAX_RMS_DIFF, PerfBenchBudget,
    PerfBenchConfig, PerfBenchError, SUPPORTED_BLOCK_SIZES, SUPPORTED_SAMPLE_RATES_HZ,
    StressProfile, build_stress_fixture, enforce_perf_gate, run_benchmark,
    run_benchmark_with_block_hook,
};
use unbound_daw_dsp::{MasteringPresetKind, RenderSeed};

#[test]
fn perf_bench_config_and_budget_reject_invalid_inputs() {
    let bad_sr = PerfBenchConfig::new(
        StressProfile::Smoke16Mixed,
        32_000,
        128,
        8,
        DEFAULT_BENCH_SEED,
        MasteringPresetKind::StreamingBalanced,
    );
    assert!(matches!(
        bad_sr,
        Err(PerfBenchError::UnsupportedSampleRate {
            sample_rate_hz: 32_000
        })
    ));

    let bad_block = PerfBenchConfig::new(
        StressProfile::Smoke16Mixed,
        48_000,
        96,
        8,
        DEFAULT_BENCH_SEED,
        MasteringPresetKind::StreamingBalanced,
    );
    assert!(matches!(
        bad_block,
        Err(PerfBenchError::UnsupportedBlockSize { block_frames: 96 })
    ));

    let bad_count = PerfBenchConfig::new(
        StressProfile::Smoke16Mixed,
        48_000,
        128,
        0,
        DEFAULT_BENCH_SEED,
        MasteringPresetKind::StreamingBalanced,
    );
    assert!(matches!(
        bad_count,
        Err(PerfBenchError::InvalidBlockCount { block_count: 0 })
    ));

    let mut bad_budget = PerfBenchBudget::default_for_profile(StressProfile::Smoke16Mixed);
    bad_budget.max_rtf = 0.0;
    assert!(matches!(
        bad_budget.validate(),
        Err(PerfBenchError::InvalidBudget {
            field: "max_rtf",
            ..
        })
    ));
}

#[test]
fn perf_bench_tracks64_mixed_zero_alloc_parity_and_acoustic_gate() {
    let config = PerfBenchConfig::new(
        StressProfile::Tracks64Mixed,
        48_000,
        128,
        24,
        DEFAULT_BENCH_SEED,
        MasteringPresetKind::StreamingBalanced,
    )
    .expect("valid 64-track config");
    let fixture = build_stress_fixture(config).expect("build 64-track fixture");
    assert_eq!(fixture.project.tracks.len(), 64);
    assert_eq!(fixture.subsystem_counts.group_buses, 4);
    assert_eq!(fixture.subsystem_counts.return_buses, 2);
    assert_eq!(fixture.subsystem_counts.sampler_matrices, 2);
    assert_eq!(fixture.subsystem_counts.elastic_stretch_engines, 2);

    let budget = PerfBenchBudget::default_for_profile(StressProfile::Tracks64Mixed);
    let report = run_benchmark_with_block_hook(&fixture, &budget, |session, out_l, out_r| {
        assert_no_alloc(|| session.render_next_block(out_l, out_r))
    })
    .expect("run 64-track benchmark");

    assert_eq!(report.track_count, 64);
    assert_eq!(report.timings.block_count, 24);
    assert!(report.timings.min_us <= report.timings.p50_us);
    assert!(report.timings.p50_us <= report.timings.p95_us);
    assert!(report.timings.p95_us <= report.timings.p99_us);
    assert!(report.timings.p99_us <= report.timings.max_us);
    assert!(report.timings.rtf > 0.0 && report.timings.rtf.is_finite());

    assert_eq!(report.hotspots.len(), 4);
    for pair in report.hotspots.windows(2) {
        assert!(pair[0].share_percent >= pair[1].share_percent);
    }

    assert!(report.parity.passed);
    assert!(report.parity.max_abs_diff <= DEFAULT_PARITY_MAX_ABS_DIFF);
    assert!(report.parity.rms_diff <= DEFAULT_PARITY_MAX_RMS_DIFF);

    assert!(report.acoustic.passed);
    assert_eq!(report.acoustic.nan_inf_count, 0);
    assert_eq!(report.acoustic.clip_sample_count, 0);
    assert!(report.acoustic.rms_dbfs > -48.0);
    assert!(report.acoustic.dc_offset_l.abs() <= 0.02);
    assert!(report.acoustic.dc_offset_r.abs() <= 0.02);

    enforce_perf_gate(&report).expect("64-track gate must pass");

    let json = report.to_deterministic_json();
    assert!(json.starts_with("{\"schema_version\":1,\"profile\":\"tracks_64_mixed\""));
    assert!(json.contains("\"track_count\":64"));
    assert!(json.contains("\"gate\":{\"passed\":true,\"violations\":[]}"));
    assert_eq!(json, report.to_deterministic_json());
}

#[test]
fn perf_bench_tracks128_heavy_zero_alloc_parity_and_acoustic_gate() {
    let config = PerfBenchConfig::new(
        StressProfile::Tracks128Heavy,
        44_100,
        256,
        12,
        RenderSeed::new(0x5045_5246_0000_1280),
        MasteringPresetKind::WarmTape,
    )
    .expect("valid 128-track config");
    let fixture = build_stress_fixture(config).expect("build 128-track fixture");
    assert_eq!(fixture.project.tracks.len(), 128);
    assert_eq!(fixture.subsystem_counts.sampler_matrices, 4);
    assert_eq!(fixture.subsystem_counts.elastic_stretch_engines, 4);

    let budget = PerfBenchBudget::default_for_profile(StressProfile::Tracks128Heavy);
    let report = run_benchmark_with_block_hook(&fixture, &budget, |session, out_l, out_r| {
        assert_no_alloc(|| session.render_next_block(out_l, out_r))
    })
    .expect("run 128-track benchmark");

    assert_eq!(report.track_count, 128);
    assert_eq!(report.sample_rate_hz, 44_100);
    assert_eq!(report.block_frames, 256);
    assert!(report.parity.passed);
    assert!(report.parity.max_abs_diff <= DEFAULT_PARITY_MAX_ABS_DIFF);
    assert!(report.parity.rms_diff <= DEFAULT_PARITY_MAX_RMS_DIFF);
    assert!(report.acoustic.passed);
    assert_eq!(report.acoustic.nan_inf_count, 0);
    assert_eq!(report.acoustic.clip_sample_count, 0);
    enforce_perf_gate(&report).expect("128-track gate must pass");
}

#[test]
fn perf_bench_all_sample_rates_and_block_sizes_parity_and_zero_alloc() {
    for sample_rate_hz in SUPPORTED_SAMPLE_RATES_HZ {
        for block_frames in SUPPORTED_BLOCK_SIZES {
            let block_count = (2_048 / block_frames).max(4);
            let config = PerfBenchConfig::new(
                StressProfile::Smoke16Mixed,
                sample_rate_hz,
                block_frames,
                block_count,
                DEFAULT_BENCH_SEED,
                MasteringPresetKind::StreamingBalanced,
            )
            .expect("valid matrix config");
            let fixture = build_stress_fixture(config).expect("build matrix fixture");
            let budget = PerfBenchBudget::default_for_profile(StressProfile::Smoke16Mixed);

            let report =
                run_benchmark_with_block_hook(&fixture, &budget, |session, out_l, out_r| {
                    assert_no_alloc(|| session.render_next_block(out_l, out_r))
                })
                .expect("run matrix benchmark");

            assert!(
                report.parity.passed,
                "parity failed for sr={sample_rate_hz}, block={block_frames}: max_abs={}, rms={}",
                report.parity.max_abs_diff, report.parity.rms_diff
            );
            assert!(
                report.acoustic.passed,
                "acoustic gate failed for sr={sample_rate_hz}, block={block_frames}: {:?}",
                report.gate.acoustic_verdict.findings
            );
            enforce_perf_gate(&report).expect("smoke matrix gate must pass");
        }
    }
}

#[test]
fn perf_bench_regression_gate_fail_fast_on_budget_breach() {
    let config = PerfBenchConfig::new(
        StressProfile::Smoke16Mixed,
        48_000,
        128,
        16,
        DEFAULT_BENCH_SEED,
        MasteringPresetKind::StreamingBalanced,
    )
    .expect("valid smoke config");
    let fixture = build_stress_fixture(config).expect("build smoke fixture");

    let mut strict_budget = PerfBenchBudget::default_for_profile(StressProfile::Smoke16Mixed);
    strict_budget.max_rtf = 1e-9;
    strict_budget.max_block_p99_us = 1e-6;
    strict_budget.max_block_max_us = 1e-6;

    let report = run_benchmark(&fixture, &strict_budget).expect("benchmark completes");
    assert!(!report.gate.passed);
    assert!(report.gate.violations.len() >= 3);
    assert!(
        report
            .gate
            .violations
            .iter()
            .any(|v| v.code == "rtf_budget_exceeded")
    );
    assert!(
        report
            .gate
            .violations
            .iter()
            .any(|v| v.code == "block_p99_exceeded")
    );
    assert!(
        report
            .gate
            .violations
            .iter()
            .any(|v| v.code == "block_max_exceeded")
    );

    let err = enforce_perf_gate(&report).expect_err("strict budget must fail fast");
    assert!(matches!(err, PerfBenchError::GateFailed { count, .. } if count >= 3));
}
