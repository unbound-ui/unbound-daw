use super::{
    AdaptiveDispatchRequest, AlignmentBytes, BlockAlignmentRequest, CpuFeatureSet,
    DegradationReason, MisalignmentPolicy, SampleFormat, SimdCapabilityProfile, SimdDispatchError,
    SimdIsa, SoaBufferSpec, WorkloadProfile, estimate_throughput, plan_adaptive_dispatch,
    plan_block_alignment, plan_soa_buffer_layout,
};

fn default_workload() -> WorkloadProfile {
    WorkloadProfile {
        flops_per_sample: 16.0,
        memory_streams: 2,
        cpu_clock_ghz: 3.5,
        memory_bandwidth_gbps: 64.0,
        sample_rate_hz: 48_000,
        channel_count: 8,
    }
}

#[test]
fn capability_profiles_and_lane_counts_match_architecture_widths() {
    let scalar = SimdCapabilityProfile::for_isa(SimdIsa::Scalar);
    let sse = SimdCapabilityProfile::for_isa(SimdIsa::Sse42);
    let neon = SimdCapabilityProfile::for_isa(SimdIsa::Neon);
    let avx2 = SimdCapabilityProfile::for_isa(SimdIsa::Avx2);
    let avx512 = SimdCapabilityProfile::for_isa(SimdIsa::Avx512);

    assert_eq!(scalar.lanes_for(SampleFormat::F32), 1);
    assert_eq!(scalar.lanes_for(SampleFormat::F64), 1);
    assert_eq!(sse.lanes_for(SampleFormat::F32), 4);
    assert_eq!(sse.lanes_for(SampleFormat::F64), 2);
    assert_eq!(neon.lanes_for(SampleFormat::F32), 4);
    assert_eq!(neon.lanes_for(SampleFormat::I16), 8);
    assert_eq!(avx2.lanes_for(SampleFormat::F32), 8);
    assert_eq!(avx2.lanes_for(SampleFormat::F64), 4);
    assert_eq!(avx512.lanes_for(SampleFormat::F32), 16);
    assert_eq!(avx512.lanes_for(SampleFormat::F64), 8);
    assert_eq!(avx2.required_alignment_bytes(), 32);
    assert_eq!(avx512.required_alignment_bytes(), 64);
    assert_eq!(SimdIsa::all().len(), 5);
    assert_eq!(SimdIsa::Avx2.display_name(), "AVX2");
}

#[test]
fn alignment_bytes_validation_accepts_only_16_32_64() -> Result<(), String> {
    assert_eq!(
        AlignmentBytes::from_bytes(16).map_err(|e| e.to_string())?,
        AlignmentBytes::Bytes16
    );
    assert_eq!(
        AlignmentBytes::from_bytes(32).map_err(|e| e.to_string())?,
        AlignmentBytes::Bytes32
    );
    assert_eq!(
        AlignmentBytes::from_bytes(64).map_err(|e| e.to_string())?,
        AlignmentBytes::Bytes64
    );

    let err = AlignmentBytes::from_bytes(24);
    assert!(matches!(
        err,
        Err(SimdDispatchError::UnsupportedAlignmentBytes(24))
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("不支持的对齐步长"));
    }
    Ok(())
}

#[test]
fn cpu_feature_selection_respects_priority_and_cap() {
    let x86_full = CpuFeatureSet {
        sse42: true,
        avx2: true,
        avx512f: true,
        neon: false,
        fma: true,
        fast_unaligned_load: true,
    };
    assert_eq!(x86_full.select_best_profile(None).isa, SimdIsa::Avx512);
    assert_eq!(
        x86_full.select_best_profile(Some(SimdIsa::Avx2)).isa,
        SimdIsa::Avx2
    );

    let arm_neon = CpuFeatureSet {
        sse42: false,
        avx2: false,
        avx512f: false,
        neon: true,
        fma: false,
        fast_unaligned_load: true,
    };
    let neon_profile = arm_neon.select_best_profile(None);
    assert_eq!(neon_profile.isa, SimdIsa::Neon);
    assert!(neon_profile.has_fma);
}

#[test]
fn peel_prologue_body_epilogue_partition_is_exact_for_avx2() -> Result<(), String> {
    let req = BlockAlignmentRequest {
        base_address: 0x1000 + 12,
        frame_count: 100,
        sample_format: SampleFormat::F32,
        target_alignment: AlignmentBytes::Bytes32,
        isa: SimdIsa::Avx2,
        unroll_factor: 4,
        misalignment_policy: MisalignmentPolicy::PeelPrologueToAlign,
        fast_unaligned_load: true,
    };
    let plan = plan_block_alignment(&req).map_err(|e| e.to_string())?;
    assert_eq!(plan.effective_isa, SimdIsa::Avx2);
    assert_eq!(plan.lanes, 8);
    assert_eq!(plan.prologue_frames, 5);
    assert_eq!(plan.aligned_body_address, 0x1020);
    assert_eq!(plan.aligned_body_address % 32, 0);
    assert_eq!(plan.body_vector_iterations, 11);
    assert_eq!(plan.body_unrolled_iterations, 2);
    assert_eq!(plan.body_tail_vector_iterations, 3);
    assert_eq!(plan.body_frames, 88);
    assert_eq!(plan.epilogue_frames, 7);
    assert_eq!(
        plan.prologue_frames + plan.body_frames + plan.epilogue_frames,
        100
    );
    assert!((plan.vector_coverage_ratio - 0.88).abs() < 1e-9);
    assert_eq!(plan.degradation_reason, None);
    Ok(())
}

#[test]
fn aligned_block_has_zero_prologue_and_full_coverage() -> Result<(), String> {
    let req = BlockAlignmentRequest {
        base_address: 0x4000,
        frame_count: 256,
        sample_format: SampleFormat::F32,
        target_alignment: AlignmentBytes::Bytes64,
        isa: SimdIsa::Avx512,
        unroll_factor: 4,
        misalignment_policy: MisalignmentPolicy::StrictReject,
        fast_unaligned_load: true,
    };
    let plan = plan_block_alignment(&req).map_err(|e| e.to_string())?;
    assert_eq!(plan.prologue_frames, 0);
    assert_eq!(plan.body_frames, 256);
    assert_eq!(plan.epilogue_frames, 0);
    assert_eq!(plan.body_vector_iterations, 16);
    assert_eq!(plan.body_unrolled_iterations, 4);
    assert_eq!(plan.body_tail_vector_iterations, 0);
    assert!((plan.vector_coverage_ratio - 1.0).abs() < 1e-9);
    Ok(())
}

#[test]
fn misalignment_policies_behave_as_specified() -> Result<(), String> {
    let base_req = BlockAlignmentRequest {
        base_address: 0x2010,
        frame_count: 128,
        sample_format: SampleFormat::F32,
        target_alignment: AlignmentBytes::Bytes64,
        isa: SimdIsa::Avx512,
        unroll_factor: 2,
        misalignment_policy: MisalignmentPolicy::StrictReject,
        fast_unaligned_load: true,
    };

    let strict = plan_block_alignment(&base_req);
    assert!(matches!(
        strict,
        Err(SimdDispatchError::StrictAlignmentViolation {
            base_address: 0x2010,
            required_alignment: 64
        })
    ));

    let mut downgrade_req = base_req;
    downgrade_req.misalignment_policy = MisalignmentPolicy::DowngradeWidthThenScalar;
    let downgraded = plan_block_alignment(&downgrade_req).map_err(|e| e.to_string())?;
    assert_eq!(downgraded.effective_isa, SimdIsa::Sse42);
    assert_eq!(downgraded.alignment_bytes, 16);
    assert_eq!(
        downgraded.degradation_reason,
        Some(DegradationReason::WidthDowngraded {
            from: SimdIsa::Avx512,
            to: SimdIsa::Sse42
        })
    );

    let mut unaligned_req = base_req;
    unaligned_req.misalignment_policy = MisalignmentPolicy::UnalignedVectorPath;
    let unaligned = plan_block_alignment(&unaligned_req).map_err(|e| e.to_string())?;
    assert_eq!(unaligned.effective_isa, SimdIsa::Avx512);
    assert_eq!(unaligned.prologue_frames, 0);
    assert_eq!(unaligned.body_frames, 128);
    assert_eq!(
        unaligned.degradation_reason,
        Some(DegradationReason::UnalignedVectorLoadUsed)
    );

    let mut fallback_req = base_req;
    fallback_req.misalignment_policy = MisalignmentPolicy::FallbackScalar;
    let fallback = plan_block_alignment(&fallback_req).map_err(|e| e.to_string())?;
    assert_eq!(fallback.effective_isa, SimdIsa::Scalar);
    assert_eq!(fallback.epilogue_frames, 128);
    assert_eq!(
        fallback.degradation_reason,
        Some(DegradationReason::FallbackToScalarUnaligned)
    );
    Ok(())
}

#[test]
fn sample_boundary_misalignment_degrades_or_rejects() -> Result<(), String> {
    let mut req = BlockAlignmentRequest {
        base_address: 0x3002,
        frame_count: 64,
        sample_format: SampleFormat::F32,
        target_alignment: AlignmentBytes::Bytes32,
        isa: SimdIsa::Avx2,
        unroll_factor: 2,
        misalignment_policy: MisalignmentPolicy::StrictReject,
        fast_unaligned_load: true,
    };
    let rejected = plan_block_alignment(&req);
    assert!(matches!(
        rejected,
        Err(SimdDispatchError::SampleBoundaryMisaligned {
            base_address: 0x3002,
            sample_bytes: 4
        })
    ));

    req.misalignment_policy = MisalignmentPolicy::PeelPrologueToAlign;
    let degraded = plan_block_alignment(&req).map_err(|e| e.to_string())?;
    assert_eq!(degraded.effective_isa, SimdIsa::Scalar);
    assert_eq!(
        degraded.degradation_reason,
        Some(DegradationReason::FallbackToScalarUnaligned)
    );
    Ok(())
}

#[test]
fn short_block_records_short_block_degradation() -> Result<(), String> {
    let req = BlockAlignmentRequest {
        base_address: 0x1000,
        frame_count: 5,
        sample_format: SampleFormat::F32,
        target_alignment: AlignmentBytes::Bytes32,
        isa: SimdIsa::Avx2,
        unroll_factor: 2,
        misalignment_policy: MisalignmentPolicy::PeelPrologueToAlign,
        fast_unaligned_load: true,
    };
    let plan = plan_block_alignment(&req).map_err(|e| e.to_string())?;
    assert_eq!(plan.body_frames, 0);
    assert_eq!(plan.epilogue_frames, 5);
    assert_eq!(
        plan.degradation_reason,
        Some(DegradationReason::FallbackToScalarShortBlock)
    );
    Ok(())
}

#[test]
fn soa_buffer_layout_pads_each_channel_to_alignment_and_cache_line() -> Result<(), String> {
    let spec = SoaBufferSpec {
        channel_count: 4,
        frame_count: 67,
        sample_format: SampleFormat::F32,
        alignment: AlignmentBytes::Bytes32,
        pad_to_cache_line: true,
    };
    let layout = plan_soa_buffer_layout(&spec).map_err(|e| e.to_string())?;
    assert_eq!(layout.effective_stride_alignment_bytes, 64);
    assert_eq!(layout.channel_stride_bytes, 320);
    assert_eq!(layout.channel_stride_samples, 80);
    assert_eq!(layout.padding_samples_per_channel, 13);
    assert_eq!(layout.padding_bytes_per_channel, 52);
    assert_eq!(layout.total_active_bytes, 67 * 4 * 4);
    assert_eq!(layout.total_allocated_bytes, 320 * 4);
    assert_eq!(layout.channels.len(), 4);
    for slice in &layout.channels {
        assert_eq!(slice.byte_offset % 64, 0);
        assert_eq!(slice.stride_bytes, 320);
        assert_eq!(slice.padding_bytes, 52);
    }
    Ok(())
}

#[test]
fn throughput_estimation_reflects_simd_speedup_and_roofline() -> Result<(), String> {
    let workload = default_workload();
    let scalar_req = BlockAlignmentRequest {
        base_address: 0x8000,
        frame_count: 512,
        sample_format: SampleFormat::F32,
        target_alignment: AlignmentBytes::Bytes16,
        isa: SimdIsa::Scalar,
        unroll_factor: 1,
        misalignment_policy: MisalignmentPolicy::PeelPrologueToAlign,
        fast_unaligned_load: true,
    };
    let avx2_req = BlockAlignmentRequest {
        base_address: 0x8000,
        frame_count: 512,
        sample_format: SampleFormat::F32,
        target_alignment: AlignmentBytes::Bytes32,
        isa: SimdIsa::Avx2,
        unroll_factor: 4,
        misalignment_policy: MisalignmentPolicy::PeelPrologueToAlign,
        fast_unaligned_load: true,
    };

    let scalar_plan = plan_block_alignment(&scalar_req).map_err(|e| e.to_string())?;
    let avx2_plan = plan_block_alignment(&avx2_req).map_err(|e| e.to_string())?;
    let scalar_est = estimate_throughput(&scalar_plan, SampleFormat::F32, &workload, None)
        .map_err(|e| e.to_string())?;
    let avx2_est = estimate_throughput(
        &avx2_plan,
        SampleFormat::F32,
        &workload,
        Some(scalar_est.estimated_block_us),
    )
    .map_err(|e| e.to_string())?;

    assert!(avx2_est.effective_gflops > scalar_est.effective_gflops);
    assert!(avx2_est.speedup_vs_scalar > 10.0);
    assert!(avx2_est.cpu_load_ratio < scalar_est.cpu_load_ratio);
    assert!(avx2_est.realtime_budget_us > 10_000.0);
    Ok(())
}

#[test]
fn adaptive_dispatch_skips_avx512_on_short_blocks_and_picks_avx2() -> Result<(), String> {
    let req = AdaptiveDispatchRequest {
        features: CpuFeatureSet {
            sse42: true,
            avx2: true,
            avx512f: true,
            neon: false,
            fma: true,
            fast_unaligned_load: true,
        },
        base_address: 0x4000,
        frame_count: 32,
        sample_format: SampleFormat::F32,
        unroll_factor: 2,
        misalignment_policy: MisalignmentPolicy::PeelPrologueToAlign,
        pad_to_cache_line: true,
        avoid_avx512_on_short_block: true,
        workload: default_workload(),
    };
    let decision = plan_adaptive_dispatch(&req).map_err(|e| e.to_string())?;
    assert!(decision.avx512_skipped_for_short_block);
    assert_eq!(decision.selected_isa, SimdIsa::Avx2);
    assert!(!decision.candidate_estimates.contains_key(&SimdIsa::Avx512));
    assert!(decision.candidate_estimates.contains_key(&SimdIsa::Avx2));
    assert_eq!(decision.soa_layout.effective_stride_alignment_bytes, 64);
    Ok(())
}

#[test]
fn adaptive_dispatch_selects_avx512_for_large_aligned_blocks() -> Result<(), String> {
    let req = AdaptiveDispatchRequest {
        features: CpuFeatureSet {
            sse42: true,
            avx2: true,
            avx512f: true,
            neon: false,
            fma: true,
            fast_unaligned_load: true,
        },
        base_address: 0x8000,
        frame_count: 512,
        sample_format: SampleFormat::F32,
        unroll_factor: 4,
        misalignment_policy: MisalignmentPolicy::PeelPrologueToAlign,
        pad_to_cache_line: false,
        avoid_avx512_on_short_block: true,
        workload: WorkloadProfile {
            flops_per_sample: 64.0,
            memory_streams: 2,
            cpu_clock_ghz: 3.2,
            memory_bandwidth_gbps: 120.0,
            sample_rate_hz: 96_000,
            channel_count: 16,
        },
    };
    let decision = plan_adaptive_dispatch(&req).map_err(|e| e.to_string())?;
    assert!(!decision.avx512_skipped_for_short_block);
    assert_eq!(decision.selected_isa, SimdIsa::Avx512);
    assert!(decision.selected_throughput.speedup_vs_scalar > 15.0);
    assert_eq!(decision.soa_layout.requested_alignment_bytes, 64);
    Ok(())
}

#[test]
fn error_paths_produce_simplified_chinese_messages() {
    let zero_frames = BlockAlignmentRequest {
        base_address: 0x1000,
        frame_count: 0,
        sample_format: SampleFormat::F32,
        target_alignment: AlignmentBytes::Bytes32,
        isa: SimdIsa::Avx2,
        unroll_factor: 1,
        misalignment_policy: MisalignmentPolicy::PeelPrologueToAlign,
        fast_unaligned_load: true,
    };
    if let Err(err) = plan_block_alignment(&zero_frames) {
        assert_eq!(err, SimdDispatchError::EmptyAudioBlock);
        assert!(err.to_string().contains("帧数不能为零"));
    } else {
        assert!(false);
    }

    let bad_unroll = BlockAlignmentRequest {
        frame_count: 64,
        unroll_factor: 3,
        ..zero_frames
    };
    if let Err(err) = plan_block_alignment(&bad_unroll) {
        assert_eq!(err, SimdDispatchError::InvalidUnrollFactor(3));
        assert!(err.to_string().contains("循环展开因子"));
    } else {
        assert!(false);
    }

    let zero_ch = SoaBufferSpec {
        channel_count: 0,
        frame_count: 64,
        sample_format: SampleFormat::F32,
        alignment: AlignmentBytes::Bytes32,
        pad_to_cache_line: false,
    };
    if let Err(err) = plan_soa_buffer_layout(&zero_ch) {
        assert_eq!(err, SimdDispatchError::ZeroChannelCount);
        assert!(err.to_string().contains("通道数不能为零"));
    } else {
        assert!(false);
    }

    let bad_workload = WorkloadProfile {
        flops_per_sample: -1.0,
        ..default_workload()
    };
    if let Err(err) = bad_workload.validate() {
        assert!(err.to_string().contains("浮点运算量"));
    } else {
        assert!(false);
    }
}
