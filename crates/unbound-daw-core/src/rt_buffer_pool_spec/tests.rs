use super::{
    BufferLayoutSpec, BusTopologyEdge, ChannelLayout, ChannelMapSpec, ChannelRole,
    ChannelRouteEdge, ChannelTopologySpec, DEFAULT_CACHE_LINE_BYTES, DEFAULT_SIMD_LANE_WIDTH,
    MAX_BLOCK_FRAMES, MAX_POOL_SLOTS, MAX_SUPPORTED_CHANNELS, MIN_BLOCK_FRAMES, RtAudioBufferPool,
    RtBufferPoolError, SampleFormat, align_up, estimate_pool_budget, flush_denormal_f32,
    lookup_rt_budget_tier, validate_bus_topology, validate_frame_range,
};

#[test]
fn channel_layout_and_topology_validation() -> Result<(), RtBufferPoolError> {
    let stereo = ChannelTopologySpec::from_layout(ChannelLayout::Stereo, true)?;
    assert_eq!(stereo.channel_count(), 2);
    assert_eq!(stereo.role_of(0)?, ChannelRole::Left);
    assert_eq!(stereo.find_role(ChannelRole::Right), Some(1));
    assert!(stereo.is_planar());

    let atmos = ChannelTopologySpec::from_layout(ChannelLayout::Atmos714, true)?;
    assert_eq!(atmos.channel_count(), 12);
    assert!(atmos.role_of(3)?.is_lfe());

    let dup_err = ChannelTopologySpec::custom(
        ChannelLayout::Stereo,
        vec![ChannelRole::Left, ChannelRole::Left],
        true,
    );
    assert_eq!(
        dup_err,
        Err(RtBufferPoolError::DuplicateChannelRole(ChannelRole::Left))
    );

    let mismatch_err =
        ChannelTopologySpec::custom(ChannelLayout::Stereo, vec![ChannelRole::Mono], true);
    assert_eq!(
        mismatch_err,
        Err(RtBufferPoolError::ChannelRoleMismatch {
            layout: ChannelLayout::Stereo,
            expected: 2,
            actual: 1,
        })
    );

    assert_eq!(
        ChannelLayout::Discrete(0).validate(),
        Err(RtBufferPoolError::InvalidChannelCount(0))
    );
    assert_eq!(
        ChannelLayout::Discrete(MAX_SUPPORTED_CHANNELS + 1).validate(),
        Err(RtBufferPoolError::InvalidChannelCount(
            MAX_SUPPORTED_CHANNELS + 1
        ))
    );
    Ok(())
}

#[test]
fn channel_map_spec_fold_down_and_bounds() -> Result<(), RtBufferPoolError> {
    let map = ChannelMapSpec::from_edges(
        ChannelLayout::Stereo,
        ChannelLayout::Mono,
        &[
            ChannelRouteEdge {
                input_channel: 0,
                output_channel: 0,
                gain: 0.5,
            },
            ChannelRouteEdge {
                input_channel: 1,
                output_channel: 0,
                gain: 0.5,
            },
        ],
    )?;
    assert!((map.gain(0, 0)? - 0.5).abs() < 1.0e-6);
    assert!((map.gain(1, 0)? - 0.5).abs() < 1.0e-6);

    assert_eq!(
        map.gain(2, 0),
        Err(RtBufferPoolError::InvalidRoutingEndpoint {
            endpoint: "输入声道",
            index: 2,
            limit: 2,
        })
    );

    let nan_err = ChannelMapSpec::from_edges(
        ChannelLayout::Mono,
        ChannelLayout::Mono,
        &[ChannelRouteEdge {
            input_channel: 0,
            output_channel: 0,
            gain: f32::NAN,
        }],
    );
    assert_eq!(nan_err, Err(RtBufferPoolError::InvalidRoutingGain));
    Ok(())
}

#[test]
fn bus_topology_dag_and_cycle_detection() -> Result<(), RtBufferPoolError> {
    let summary = validate_bus_topology(
        4,
        &[
            BusTopologyEdge {
                source_bus: 0,
                target_bus: 2,
            },
            BusTopologyEdge {
                source_bus: 1,
                target_bus: 2,
            },
            BusTopologyEdge {
                source_bus: 2,
                target_bus: 3,
            },
        ],
    )?;
    assert_eq!(summary.bus_count, 4);
    assert_eq!(summary.max_depth, 2);
    assert_eq!(summary.topo_order.len(), 4);
    assert_eq!(summary.topo_order[3], 3);

    let self_loop = validate_bus_topology(
        2,
        &[BusTopologyEdge {
            source_bus: 1,
            target_bus: 1,
        }],
    );
    assert_eq!(
        self_loop,
        Err(RtBufferPoolError::SelfLoopRouting { bus_index: 1 })
    );

    let cycle = validate_bus_topology(
        3,
        &[
            BusTopologyEdge {
                source_bus: 0,
                target_bus: 1,
            },
            BusTopologyEdge {
                source_bus: 1,
                target_bus: 2,
            },
            BusTopologyEdge {
                source_bus: 2,
                target_bus: 0,
            },
        ],
    );
    assert!(matches!(
        cycle,
        Err(RtBufferPoolError::BusCycleDetected { .. })
    ));
    Ok(())
}

#[test]
fn layout_spec_alignment_and_budget() -> Result<(), RtBufferPoolError> {
    assert_eq!(align_up(65, 16)?, 80);
    assert_eq!(align_up(64, 16)?, 64);
    assert_eq!(align_up(64, 3), Err(RtBufferPoolError::InvalidAlignment(3)));

    let spec = BufferLayoutSpec::commercial_default(48_000, 128, ChannelLayout::Stereo)?;
    assert_eq!(spec.sample_rate(), 48_000);
    assert_eq!(spec.block_frames(), 128);
    assert_eq!(spec.channel_count(), 2);
    assert_eq!(spec.simd_lane_width(), DEFAULT_SIMD_LANE_WIDTH);
    assert_eq!(spec.alignment_bytes(), DEFAULT_CACHE_LINE_BYTES);
    assert_eq!(spec.padded_frames()?, 128);
    assert_eq!(spec.slot_bytes()?, 1024);
    assert!((spec.block_duration_us() - 2666.666_666).abs() < 0.01);

    let estimate = estimate_pool_budget(&spec, 16, 128 * 1024)?;
    assert!(estimate.within_budget);
    assert_eq!(estimate.total_data_bytes, 16 * 1024);

    assert_eq!(
        BufferLayoutSpec::commercial_default(22_050, 128, ChannelLayout::Mono),
        Err(RtBufferPoolError::InvalidSampleRate(22_050))
    );
    assert_eq!(
        BufferLayoutSpec::commercial_default(48_000, 100, ChannelLayout::Mono),
        Err(RtBufferPoolError::InvalidBlockSize(100))
    );
    assert_eq!(
        BufferLayoutSpec::commercial_default(48_000, MIN_BLOCK_FRAMES / 2, ChannelLayout::Mono),
        Err(RtBufferPoolError::InvalidBlockSize(MIN_BLOCK_FRAMES / 2))
    );
    assert_eq!(
        BufferLayoutSpec::commercial_default(48_000, MAX_BLOCK_FRAMES * 2, ChannelLayout::Mono),
        Err(RtBufferPoolError::InvalidBlockSize(MAX_BLOCK_FRAMES * 2))
    );
    assert_eq!(
        estimate_pool_budget(&spec, MAX_POOL_SLOTS + 1, 1024 * 1024),
        Err(RtBufferPoolError::InvalidPoolCapacity {
            requested: MAX_POOL_SLOTS + 1,
            max: MAX_POOL_SLOTS,
        })
    );

    let tier = lookup_rt_budget_tier(48_000, 64);
    assert!(matches!(tier, Some(t) if t.deadline_us == 1_333 && t.max_64_track_us == 1_000));
    Ok(())
}

#[test]
fn pool_acquire_release_epoch_and_mix() -> Result<(), RtBufferPoolError> {
    let spec = BufferLayoutSpec::commercial_default(48_000, 64, ChannelLayout::Stereo)?;
    let mut pool = RtAudioBufferPool::new(spec, 3, 64 * 1024)?;
    assert_eq!(pool.capacity(), 3);
    assert_eq!(pool.free_count(), 3);
    pool.validate_invariants()?;

    let s0 = pool.acquire_cleared()?;
    let s1 = pool.acquire_cleared()?;
    let s2 = pool.acquire_cleared()?;
    assert_eq!(pool.free_count(), 0);
    assert_eq!(pool.acquire(), Err(RtBufferPoolError::PoolExhausted));

    pool.channel_slice_mut(s0, 0)?.fill(1.0);
    pool.channel_slice_mut(s0, 1)?.fill(-0.5);
    pool.copy_slot_into(s0, s1)?;
    pool.mix_add_slot(s2, s1, 0.25)?;
    assert!((pool.channel_slice(s2, 0)?[0] - 0.25).abs() < 1.0e-6);
    assert!((pool.channel_slice(s2, 1)?[0] - (-0.125)).abs() < 1.0e-6);

    pool.release(s1)?;
    assert_eq!(
        pool.release(s1),
        Err(RtBufferPoolError::DoubleRelease(s1.index()))
    );

    let s1_reused = pool.acquire()?;
    assert_eq!(s1_reused.index(), s1.index());
    assert_ne!(s1_reused.epoch(), s1.epoch());
    assert_eq!(
        pool.release(s1),
        Err(RtBufferPoolError::SlotEpochMismatch {
            index: s1.index(),
            expected: s1_reused.epoch(),
            actual: s1.epoch(),
        })
    );

    let f64_spec = BufferLayoutSpec::new(
        48_000,
        64,
        2,
        SampleFormat::F64,
        DEFAULT_SIMD_LANE_WIDTH,
        DEFAULT_CACHE_LINE_BYTES,
        true,
    )?;
    assert_eq!(
        RtAudioBufferPool::new(f64_spec, 2, 1024 * 1024).err(),
        Some(RtBufferPoolError::UnsupportedPoolFormat(SampleFormat::F64))
    );

    assert_eq!(flush_denormal_f32(1.0e-30), 0.0);
    assert_eq!(flush_denormal_f32(f32::INFINITY), 0.0);
    assert_eq!(validate_frame_range(16, 48, 64), Ok(()));
    assert!(validate_frame_range(32, 48, 64).is_err());

    let telemetry = pool.telemetry();
    assert_eq!(telemetry.exhaustion_count, 1);
    assert_eq!(telemetry.invalid_release_count, 2);
    assert_eq!(telemetry.peak_leased, 3);
    pool.validate_invariants()?;

    pool.reset_all();
    assert_eq!(pool.free_count(), 3);
    assert_eq!(pool.leased_count(), 0);
    pool.validate_invariants()?;
    Ok(())
}

#[test]
fn error_messages_are_chinese_and_non_empty() {
    let err = RtBufferPoolError::PoolExhausted;
    let msg = err.to_string();
    assert!(!msg.is_empty());
    assert!(msg.contains("缓冲池"));
}
