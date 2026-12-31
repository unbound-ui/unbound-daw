use super::{
    CostModel, PartitionPlanConfig, PartitionPlanError, PartitionStrategy, PartitionTierKind,
    PlanDiagnosticLevel, build_partition_plan, build_partition_plan_with_cost,
    classify_plan_health, compare_uniform_vs_nonuniform, format_plan_summary_zh,
    summarize_thread_schedule, validate_config, validate_plan_invariants,
};

#[test]
fn gardner_plan_covers_long_ir_and_reduces_flops() -> Result<(), PartitionPlanError> {
    let config = PartitionPlanConfig::standard_studio(48_000 * 4);
    let plan = build_partition_plan(&config)?;
    validate_plan_invariants(&plan)?;

    assert_eq!(plan.strategy, PartitionStrategy::GardnerPowerOfTwo);
    assert!(plan.latency_report.zero_latency_achieved);
    assert_eq!(plan.latency_report.recommended_pdc_frames, 0);
    assert!(plan.latency_report.ir_coverage_frames >= config.ir_length_frames);
    assert!(plan.segments.len() > 2);

    let comparison = compare_uniform_vs_nonuniform(&config)?;
    assert!(comparison.nonuniform_total_partitions < comparison.uniform_total_partitions);
    assert!(comparison.nonuniform_flops_per_frame < comparison.uniform_flops_per_frame);
    assert!(comparison.flops_savings_ratio > 0.30);
    Ok(())
}

#[test]
fn hybrid_plan_starts_with_time_domain_head() -> Result<(), PartitionPlanError> {
    let mut config = PartitionPlanConfig::standard_studio(48_000 * 2);
    config.strategy = PartitionStrategy::LowLatencyHybrid;
    config.host_buffer_frames = 64;
    let plan = build_partition_plan(&config)?;

    assert_eq!(plan.segments[0].kind, PartitionTierKind::TimeDomainHead);
    assert_eq!(plan.segments[0].fft_size_frames, 0);
    assert_eq!(plan.segments[0].assigned_thread, 0);
    assert_eq!(plan.segments[0].algorithmic_latency_frames, 0);
    assert!(plan.segments.len() >= 2);
    assert!(plan.segments[1].fft_size_frames == plan.segments[1].block_size_frames * 2);
    Ok(())
}

#[test]
fn uniform_plan_uses_single_tier() -> Result<(), PartitionPlanError> {
    let mut config = PartitionPlanConfig::standard_studio(4_096);
    config.strategy = PartitionStrategy::Uniform;
    config.host_buffer_frames = 256;
    let plan = build_partition_plan(&config)?;

    assert_eq!(plan.segments.len(), 1);
    assert_eq!(plan.total_partitions, 16);
    assert_eq!(plan.segments[0].block_size_frames, 256);
    assert_eq!(plan.segments[0].fft_size_frames, 512);
    assert!(plan.latency_report.within_head_budget);
    assert!(plan.latency_report.within_memory_budget);
    Ok(())
}

#[test]
fn invalid_configs_return_chinese_errors() {
    let mut bad_sr = PartitionPlanConfig::standard_studio(1_024);
    bad_sr.sample_rate_hz = 1_000;
    let err_sr = validate_config(&bad_sr).err();
    assert!(matches!(
        err_sr,
        Some(PartitionPlanError::InvalidSampleRate { .. })
    ));
    if let Some(e) = err_sr {
        assert!(e.to_string().contains("采样率"));
    }

    let mut bad_buf = PartitionPlanConfig::standard_studio(1_024);
    bad_buf.host_buffer_frames = 192;
    let err_buf = validate_config(&bad_buf).err();
    assert!(matches!(
        err_buf,
        Some(PartitionPlanError::HostBufferNotPowerOfTwo { .. })
    ));

    let mut bad_max = PartitionPlanConfig::standard_studio(1_024);
    bad_max.host_buffer_frames = 512;
    bad_max.max_partition_size_frames = 256;
    let err_max = validate_config(&bad_max).err();
    assert!(matches!(
        err_max,
        Some(PartitionPlanError::MaxPartitionSmallerThanHost { .. })
    ));

    let mut bad_cpu = PartitionPlanConfig::standard_studio(1_024);
    bad_cpu.cpu_budget_us_per_host_block = f64::NAN;
    let err_cpu = validate_config(&bad_cpu).err();
    assert!(matches!(
        err_cpu,
        Some(PartitionPlanError::InvalidCpuBudget)
    ));
}

#[test]
fn budget_overflow_reports_over_budget_health() -> Result<(), PartitionPlanError> {
    let mut config = PartitionPlanConfig::standard_studio(48_000 * 5);
    config.max_total_memory_bytes = 1_024;
    let plan = build_partition_plan(&config)?;

    assert!(!plan.latency_report.within_memory_budget);
    assert_eq!(classify_plan_health(&plan), PlanDiagnosticLevel::OverBudget);
    assert!(plan.warnings.iter().any(|w| w.contains("内存预算")));
    let summary = format_plan_summary_zh(&plan);
    assert!(summary.contains("超出预算"));
    assert!(summary.contains("非均匀倍增分块"));
    Ok(())
}

#[test]
fn thread_schedule_distributes_tail_off_audio_thread() -> Result<(), PartitionPlanError> {
    let mut config = PartitionPlanConfig::standard_studio(48_000 * 8);
    config.threads_available = 4;
    config.host_buffer_frames = 128;
    let cost = CostModel {
        estimated_gflops_per_core: 20.0,
        bytes_per_complex_sample: 8,
    };
    let plan = build_partition_plan_with_cost(&config, &cost)?;
    let schedule = summarize_thread_schedule(&plan);

    assert!(schedule.audio_thread_flops_per_frame > 0.0);
    assert!(schedule.background_thread_flops_per_frame > 0.0);
    assert!(schedule.partitions_per_thread.contains_key(&0));
    assert!(schedule.partitions_per_thread.len() >= 2);
    Ok(())
}

#[test]
fn invariant_checker_rejects_corrupted_plan() -> Result<(), PartitionPlanError> {
    let config = PartitionPlanConfig::standard_studio(4_096);
    let mut plan = build_partition_plan(&config)?;
    plan.segments[0].start_frame = 16;
    let err = validate_plan_invariants(&plan).err();
    assert!(matches!(
        err,
        Some(PartitionPlanError::InvariantViolation { .. })
    ));
    if let Some(e) = err {
        assert!(e.to_string().contains("不连续"));
    }
    Ok(())
}
