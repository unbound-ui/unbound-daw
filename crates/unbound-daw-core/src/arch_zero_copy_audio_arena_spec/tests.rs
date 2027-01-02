use super::*;

fn map_err(err: ArenaSpecError) -> String {
    err.to_string()
}

fn default_layout() -> AudioArenaLayout {
    AudioArenaLayout {
        block_count: 8,
        frames_per_block: 128,
        channels_per_block: 2,
        sample_format: SampleFormat::F32,
        cache_line_bytes: 64,
    }
}

#[test]
fn test_layout_stride_alignment_and_padding_plan() -> Result<(), String> {
    let layout = AudioArenaLayout {
        block_count: 4,
        frames_per_block: 100,
        channels_per_block: 2,
        sample_format: SampleFormat::F32,
        cache_line_bytes: 64,
    };
    let plan = layout.channel_stride_plan().map_err(map_err)?;
    assert_eq!(plan.raw_channel_bytes, 400);
    assert_eq!(plan.aligned_channel_stride_bytes, 448);
    assert_eq!(plan.padding_bytes_per_channel, 48);
    assert_eq!(plan.padding_ratio_bps, 1071);
    assert_eq!(plan.channel_offsets, vec![0, 448]);
    assert_eq!(plan.aligned_block_bytes, 896);
    assert_eq!(plan.total_arena_bytes, 3584);
    assert!(layout.is_cache_line_aligned(layout.slot_byte_offset(3).map_err(map_err)?));
    assert!(layout.is_cache_line_aligned(layout.channel_byte_offset(2, 1).map_err(map_err)?));
    Ok(())
}

#[test]
fn test_layout_rejects_invalid_alignment_and_zero_dims() {
    let bad_align = AudioArenaLayout {
        cache_line_bytes: 48,
        ..default_layout()
    };
    assert!(matches!(
        bad_align.validate(),
        Err(ArenaSpecError::AlignmentNotPowerOfTwo {
            alignment_bytes: 48
        })
    ));

    let zero_blocks = AudioArenaLayout {
        block_count: 0,
        ..default_layout()
    };
    assert!(matches!(
        zero_blocks.validate(),
        Err(ArenaSpecError::InvalidLayout { .. })
    ));

    let zero_channels = AudioArenaLayout {
        channels_per_block: 0,
        ..default_layout()
    };
    assert!(matches!(
        zero_channels.validate(),
        Err(ArenaSpecError::InvalidLayout { .. })
    ));
}

#[test]
fn test_exclusive_borrow_return_and_aba_stale_handle_detection() -> Result<(), String> {
    let mut pool = AudioArenaPool::new(default_layout()).map_err(map_err)?;
    let handle_first = pool.borrow_exclusive("track_vocal").map_err(map_err)?;
    assert_eq!(handle_first.slot_index, 0);
    assert_eq!(handle_first.generation, 1);

    pool.return_exclusive(handle_first).map_err(map_err)?;

    let handle_reused = pool.borrow_exclusive("track_bass").map_err(map_err)?;
    assert_eq!(handle_reused.slot_index, 0);
    assert_eq!(handle_reused.generation, 2);

    let stale_validate = pool.validate_handle(handle_first);
    assert!(matches!(
        stale_validate,
        Err(ArenaSpecError::StaleGenerationHandle {
            slot_index: 0,
            expected_generation: 1,
            actual_generation: 2,
        })
    ));

    let stale_return = pool.return_exclusive(handle_first);
    assert!(matches!(
        stale_return,
        Err(ArenaSpecError::StaleGenerationHandle {
            slot_index: 0,
            expected_generation: 1,
            actual_generation: 2,
        })
    ));

    let metrics = pool.metrics();
    assert_eq!(metrics.aba_detections, 2);
    assert_eq!(metrics.rt_heap_allocations, 0);
    assert_eq!(pool.slot_record(0).map_err(map_err)?.stale_hit_count, 2);
    Ok(())
}

#[test]
fn test_shared_reader_refcount_and_generation_bump_on_last_release() -> Result<(), String> {
    let mut pool = AudioArenaPool::new(default_layout()).map_err(map_err)?;
    let handle = pool.borrow_shared("bus_reverb").map_err(map_err)?;
    pool.add_shared_reader(handle, "bus_delay")
        .map_err(map_err)?;
    pool.add_shared_reader(handle, "bus_reverb")
        .map_err(map_err)?;

    assert!(!pool.return_shared(handle, "bus_reverb").map_err(map_err)?);
    assert!(!pool.return_shared(handle, "bus_delay").map_err(map_err)?);
    assert!(pool.return_shared(handle, "bus_reverb").map_err(map_err)?);

    let record = pool
        .slot_record(handle.slot_index as usize)
        .map_err(map_err)?;
    assert_eq!(record.generation, 2);
    assert_eq!(record.state, SlotLifecycleState::Free);
    Ok(())
}

#[test]
fn test_fragmentation_high_water_mark_and_quarantine_reclaim() -> Result<(), String> {
    let mut pool = AudioArenaPool::new(default_layout()).map_err(map_err)?;
    let h0 = pool.borrow_exclusive("t0").map_err(map_err)?;
    let h1 = pool.borrow_exclusive("t1").map_err(map_err)?;
    let h2 = pool.borrow_exclusive("t2").map_err(map_err)?;
    let h3 = pool.borrow_exclusive("t3").map_err(map_err)?;
    let h4 = pool.borrow_exclusive("t4").map_err(map_err)?;

    pool.return_exclusive(h0).map_err(map_err)?;
    pool.return_exclusive(h2).map_err(map_err)?;
    pool.quarantine_slot(h4, "检测到硬件 DMA 校验异常")
        .map_err(map_err)?;

    let metrics = pool.metrics();
    assert_eq!(metrics.total_slots, 8);
    assert_eq!(metrics.borrowed_slots, 2);
    assert_eq!(metrics.quarantined_slots, 1);
    assert_eq!(metrics.free_slots, 5);
    assert_eq!(metrics.high_water_mark, 5);
    assert_eq!(metrics.high_water_ratio_bps, 6250);
    assert_eq!(metrics.free_run_count, 3);
    assert_eq!(metrics.largest_contiguous_free_run, 3);
    assert_eq!(metrics.external_fragmentation_bps, 4000);

    let reclaimed_generation = pool.reclaim_quarantined(4).map_err(map_err)?;
    assert_eq!(reclaimed_generation, 3);
    pool.return_exclusive(h1).map_err(map_err)?;
    pool.return_exclusive(h3).map_err(map_err)?;

    let final_metrics = pool.metrics();
    assert_eq!(final_metrics.free_slots, 8);
    assert_eq!(final_metrics.free_run_count, 1);
    assert_eq!(final_metrics.largest_contiguous_free_run, 8);
    assert_eq!(final_metrics.external_fragmentation_bps, 0);
    Ok(())
}

#[test]
fn test_mix_bus_zero_copy_routing_success_and_fan_in_audit() -> Result<(), String> {
    let mut pool = AudioArenaPool::new(default_layout()).map_err(map_err)?;
    let shared_drums = pool.borrow_shared("bus_master").map_err(map_err)?;
    pool.add_shared_reader(shared_drums, "bus_parallel_comp")
        .map_err(map_err)?;
    let exclusive_master = pool.borrow_exclusive("bus_master_acc").map_err(map_err)?;

    let drum_left_a = MixBusRoutingValidator::create_slice_view(&mut pool, shared_drums, 0, 0, 128)
        .map_err(map_err)?;
    let drum_left_b = MixBusRoutingValidator::create_slice_view(&mut pool, shared_drums, 0, 0, 128)
        .map_err(map_err)?;
    let master_left =
        MixBusRoutingValidator::create_slice_view(&mut pool, exclusive_master, 0, 0, 128)
            .map_err(map_err)?;

    let routes = vec![
        MixBusRoute {
            route_id: String::from("route_drums_to_master"),
            source_track_id: String::from("track_drums"),
            target_bus_id: String::from("bus_master"),
            slice: drum_left_a,
            access_mode: MixBusAccessMode::ReadOnly,
            gain_db_milli: -3000,
        },
        MixBusRoute {
            route_id: String::from("route_drums_to_comp"),
            source_track_id: String::from("track_drums"),
            target_bus_id: String::from("bus_parallel_comp"),
            slice: drum_left_b,
            access_mode: MixBusAccessMode::ReadOnly,
            gain_db_milli: -6000,
        },
        MixBusRoute {
            route_id: String::from("route_master_accumulate"),
            source_track_id: String::from("bus_master_stem"),
            target_bus_id: String::from("bus_master"),
            slice: master_left,
            access_mode: MixBusAccessMode::InPlaceAccumulate,
            gain_db_milli: 0,
        },
    ];

    let report =
        MixBusRoutingValidator::validate_routing_table(&mut pool, &routes).map_err(map_err)?;
    assert_eq!(report.verified_route_count, 3);
    assert_eq!(report.zero_copy_bytes_routed, 1536);
    assert!(report.all_slices_cache_aligned);
    assert_eq!(report.distinct_slot_count, 2);
    assert_eq!(report.bus_fan_in_counts.get("bus_master"), Some(&2));
    assert_eq!(report.bus_fan_in_counts.get("bus_parallel_comp"), Some(&1));
    assert_eq!(report.slot_read_sharing_counts.get(&0), Some(&2));
    Ok(())
}

#[test]
fn test_mix_bus_routing_detects_aliasing_write_and_stale_handle() -> Result<(), String> {
    let mut pool = AudioArenaPool::new(default_layout()).map_err(map_err)?;
    let write_handle = pool.borrow_exclusive("mix_bus_a").map_err(map_err)?;
    let slice_a = MixBusRoutingValidator::create_slice_view(&mut pool, write_handle, 0, 0, 96)
        .map_err(map_err)?;
    let slice_b = MixBusRoutingValidator::create_slice_view(&mut pool, write_handle, 0, 64, 64)
        .map_err(map_err)?;

    let conflicting_routes = vec![
        MixBusRoute {
            route_id: String::from("route_w1"),
            source_track_id: String::from("track_a"),
            target_bus_id: String::from("bus_sub1"),
            slice: slice_a,
            access_mode: MixBusAccessMode::InPlaceAccumulate,
            gain_db_milli: 0,
        },
        MixBusRoute {
            route_id: String::from("route_w2"),
            source_track_id: String::from("track_b"),
            target_bus_id: String::from("bus_sub2"),
            slice: slice_b,
            access_mode: MixBusAccessMode::ReadOnly,
            gain_db_milli: -1500,
        },
    ];

    assert!(matches!(
        MixBusRoutingValidator::validate_routing_table(&mut pool, &conflicting_routes),
        Err(ArenaSpecError::AliasingWriteHazard {
            slot_index: 0,
            channel_index: 0,
            ..
        })
    ));

    pool.return_exclusive(write_handle).map_err(map_err)?;
    let _reused = pool.borrow_exclusive("mix_bus_new").map_err(map_err)?;
    let stale_routes = vec![MixBusRoute {
        route_id: String::from("route_stale"),
        source_track_id: String::from("track_old"),
        target_bus_id: String::from("bus_main"),
        slice: slice_a,
        access_mode: MixBusAccessMode::ReadOnly,
        gain_db_milli: 0,
    }];
    assert!(matches!(
        MixBusRoutingValidator::validate_routing_table(&mut pool, &stale_routes),
        Err(ArenaSpecError::StaleGenerationHandle {
            slot_index: 0,
            expected_generation: 1,
            actual_generation: 2,
        })
    ));
    Ok(())
}

#[test]
fn test_cross_arena_layout_fingerprint_and_exhaustion() -> Result<(), String> {
    let small_layout = AudioArenaLayout {
        block_count: 1,
        ..default_layout()
    };
    let mut pool_a = AudioArenaPool::new(small_layout).map_err(map_err)?;
    let mut pool_b = AudioArenaPool::new(default_layout()).map_err(map_err)?;

    let handle_a = pool_a.borrow_exclusive("only_slot").map_err(map_err)?;
    assert!(matches!(
        pool_a.borrow_exclusive("second_slot"),
        Err(ArenaSpecError::ArenaExhausted { capacity: 1 })
    ));
    assert!(matches!(
        pool_b.validate_handle(handle_a),
        Err(ArenaSpecError::LayoutFingerprintMismatch { .. })
    ));
    Ok(())
}

#[test]
fn test_chinese_error_display_messages() {
    let err = ArenaSpecError::StaleGenerationHandle {
        slot_index: 3,
        expected_generation: 4,
        actual_generation: 5,
    };
    let text = err.to_string();
    assert!(text.contains("悬挂句柄"));
    assert!(text.contains("3"));
}
