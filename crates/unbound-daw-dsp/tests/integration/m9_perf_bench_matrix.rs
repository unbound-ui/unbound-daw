use assert_no_alloc::assert_no_alloc;
use unbound_daw_dsp::MasteringPresetKind;
use unbound_daw_dsp::perf_bench::{
    BudgetTier, COMMERCIAL_RT_BUDGET_TABLE, COMMERCIAL_SAMPLE_RATES_HZ, CommercialScenarioId,
    DEFAULT_BENCH_SEED, DEFAULT_PARITY_MAX_ABS_DIFF, DEFAULT_PARITY_MAX_RMS_DIFF, LadderTrackTier,
    MatrixRunMode, PerfBenchBudget, PerfBenchConfig, PerfBenchMatrixReport, StressProfile,
    all_commercial_scenarios, build_stress_fixture, commercial_scenario_spec,
    compute_stereo_parity, enforce_perf_gate, lookup_commercial_rt_budget,
    render_offline_reference, run_commercial_scenario_with_block_hook,
    run_ladder_matrix_with_block_hook, verify_kernel_vs_offline_parity,
};

#[test]
fn m9_ladder_16_32_64_deterministic_parity_zero_alloc_and_reports() {
    let matrix = run_ladder_matrix_with_block_hook(
        48_000,
        256,
        8,
        BudgetTier::DebugSmoke,
        DEFAULT_BENCH_SEED,
        |session, out_l, out_r| assert_no_alloc(|| session.render_next_block(out_l, out_r)),
    )
    .expect("run 16/32/64 commercial ladder matrix");

    assert!(matrix.all_passed);
    assert_eq!(matrix.entries.len(), LadderTrackTier::ALL.len());

    let expected_tracks = [16usize, 32usize, 64usize];
    for (entry, &tracks) in matrix.entries.iter().zip(expected_tracks.iter()) {
        assert_eq!(entry.report.track_count, tracks);
        assert_eq!(entry.report.sample_rate_hz, 48_000);
        assert_eq!(entry.report.block_frames, 256);
        assert_eq!(entry.report.block_count, 8);
        assert!(entry.report.timings.min_us <= entry.report.timings.p50_us);
        assert!(entry.report.timings.p50_us <= entry.report.timings.p95_us);
        assert!(entry.report.timings.p95_us <= entry.report.timings.p99_us);
        assert!(entry.report.timings.p99_us <= entry.report.timings.max_us);
        assert!(entry.report.timings.rtf > 0.0 && entry.report.timings.rtf.is_finite());
        assert!(entry.report.acoustic.peak_dbfs.is_finite());
        assert!(entry.report.acoustic.true_peak_dbtp.is_finite());
        assert_eq!(entry.report.acoustic.nan_inf_count, 0);
        assert_eq!(entry.report.acoustic.clip_sample_count, 0);
        assert!(entry.report.parity.passed);
        assert!(entry.report.parity.max_abs_diff <= DEFAULT_PARITY_MAX_ABS_DIFF);
        assert!(entry.report.parity.rms_diff <= DEFAULT_PARITY_MAX_RMS_DIFF);
        enforce_perf_gate(&entry.report).expect("ladder tier gate must pass");

        let single_md = entry.report.to_markdown();
        assert!(single_md.contains("| Status | PASS |"));
        assert!(single_md.contains("| RTF |"));
    }

    let json = matrix.to_deterministic_json();
    assert!(json.starts_with("{\"schema_version\":1,"));
    assert!(json.contains("\"all_passed\":true"));
    assert!(json.contains("\"scenario_id\":\"ladder_16_tracks\""));
    assert!(json.contains("\"scenario_id\":\"ladder_32_tracks\""));
    assert!(json.contains("\"scenario_id\":\"ladder_64_tracks\""));
    assert_eq!(json, matrix.to_deterministic_json());

    let md = matrix.to_markdown();
    assert!(md.contains("status=PASS"));
    assert!(md.contains("ladder_16_tracks"));
    assert!(md.contains("ladder_32_tracks"));
    assert!(md.contains("ladder_64_tracks"));
}

#[test]
fn m9_kernel_vs_offline_renderer_parity_and_seed_determinism() {
    let cfg = PerfBenchConfig::new(
        StressProfile::Smoke16Mixed,
        48_000,
        128,
        16,
        DEFAULT_BENCH_SEED,
        MasteringPresetKind::StreamingBalanced,
    )
    .expect("valid determinism config");
    let fixture_a = build_stress_fixture(cfg).expect("build fixture a");
    let fixture_b = build_stress_fixture(cfg).expect("build fixture b");

    let kernel_parity =
        verify_kernel_vs_offline_parity(&fixture_a).expect("verify kernel vs offline");
    assert!(kernel_parity.passed);
    assert!(kernel_parity.max_abs_diff <= DEFAULT_PARITY_MAX_ABS_DIFF);
    assert!(kernel_parity.rms_diff <= DEFAULT_PARITY_MAX_RMS_DIFF);

    let (left_a, right_a) = render_offline_reference(&fixture_a).expect("offline render a");
    let (left_b, right_b) = render_offline_reference(&fixture_b).expect("offline render b");
    let repeat_parity = compute_stereo_parity(&left_a, &right_a, &left_b, &right_b, 0.0, 0.0);
    assert!(repeat_parity.passed);
    assert_eq!(repeat_parity.max_abs_diff, 0.0);
}

#[test]
fn m9_commercial_scenarios_s1_to_s6_specs_and_rt_budget_table() {
    assert_eq!(COMMERCIAL_SAMPLE_RATES_HZ, [44_100, 48_000, 96_000]);
    assert_eq!(COMMERCIAL_RT_BUDGET_TABLE.len(), 6);

    for row in COMMERCIAL_RT_BUDGET_TABLE {
        let found = lookup_commercial_rt_budget(row.sample_rate_hz, row.block_frames)
            .expect("budget row lookup");
        assert_eq!(found, row);
        assert!(row.tracks32_max_rtf < row.tracks64_max_rtf);
        assert!(row.tracks64_p99_us < row.tracks64_max_us);
        assert!(row.tracks64_max_us < row.deadline_us);
        assert_eq!(row.max_xrun_count, 0);

        let dist64 = PerfBenchBudget::commercial_dist_for(
            StressProfile::Tracks64Mixed,
            row.sample_rate_hz,
            row.block_frames,
        )
        .expect("dist commercial 64-track budget");
        assert_eq!(dist64.max_rtf, row.tracks64_max_rtf);
        assert_eq!(dist64.max_block_p99_us, row.tracks64_p99_us);
        assert_eq!(dist64.max_block_max_us, row.tracks64_max_us);
        dist64.validate().expect("valid commercial budget");
    }

    let scenarios = all_commercial_scenarios();
    assert_eq!(scenarios.len(), 6);
    let s6 = commercial_scenario_spec(CommercialScenarioId::S6Ui60Fps);
    assert_eq!(s6.ui_frame_p95_budget_ms, Some(8.0));
    assert_eq!(s6.ui_max_primitives, Some(2_800));

    let entry = run_commercial_scenario_with_block_hook(
        CommercialScenarioId::S3HiRes96,
        MatrixRunMode::CiSmoke,
        BudgetTier::DebugSmoke,
        DEFAULT_BENCH_SEED,
        |session, out_l, out_r| assert_no_alloc(|| session.render_next_block(out_l, out_r)),
    )
    .expect("run S3-HiRes96 smoke");
    assert_eq!(entry.report.track_count, 32);
    assert_eq!(entry.report.sample_rate_hz, 96_000);
    assert!(entry.report.parity.passed);
    assert!(entry.report.parity.max_abs_diff <= DEFAULT_PARITY_MAX_ABS_DIFF);
    assert_eq!(entry.report.acoustic.nan_inf_count, 0);
    enforce_perf_gate(&entry.report).expect("S3-HiRes96 smoke gate must pass");

    let matrix = PerfBenchMatrixReport::from_entries(DEFAULT_BENCH_SEED.get(), vec![entry]);
    assert!(matrix.all_passed);
    assert!(matrix.to_markdown().contains("S3-HiRes96"));
    assert!(
        matrix
            .to_deterministic_json()
            .contains("\"sample_rate_hz\":96000")
    );
}

#[test]
#[ignore]
fn m9_full_64_track_commercial_long_soak() {
    let mut entries = Vec::with_capacity(2);
    for id in [
        CommercialScenarioId::S1Mix64,
        CommercialScenarioId::S5Telemetry,
    ] {
        let entry = run_commercial_scenario_with_block_hook(
            id,
            MatrixRunMode::FullSoak,
            BudgetTier::DebugSmoke,
            DEFAULT_BENCH_SEED,
            |session, out_l, out_r| assert_no_alloc(|| session.render_next_block(out_l, out_r)),
        )
        .expect("run 64-track long soak");
        assert_eq!(entry.report.track_count, 64);
        assert!(entry.report.parity.passed);
        assert!(entry.report.parity.max_abs_diff <= DEFAULT_PARITY_MAX_ABS_DIFF);
        assert_eq!(entry.report.acoustic.nan_inf_count, 0);
        enforce_perf_gate(&entry.report).expect("long soak gate must pass");
        entries.push(entry);
    }

    let matrix = PerfBenchMatrixReport::from_entries(DEFAULT_BENCH_SEED.get(), entries);
    assert!(matrix.all_passed);
    assert!(!matrix.to_deterministic_json().is_empty());
    assert!(!matrix.to_markdown().is_empty());
}
