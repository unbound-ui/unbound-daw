use super::*;

fn sample_spec(queue_id: &str, requested_slots: usize, rounding: RoundingPolicy) -> RingLayoutSpec {
    RingLayoutSpec {
        queue_id: queue_id.to_string(),
        role: RingQueueRole::AudioBlockStream,
        requested_slots,
        element_size_bytes: 24,
        element_align_bytes: 8,
        cache_line: CacheLineClass::Standard64,
        rounding,
        overflow: OverflowStrategy::SignalXrun,
        low_watermark_pct: 20,
        high_watermark_pct: 80,
        max_memory_budget_bytes: 4096,
        head_cursor_offset_bytes: 0,
        tail_cursor_offset_bytes: 64,
        buffer_base_offset_bytes: 128,
        head_tail_padded: true,
    }
}

#[test]
fn power_of_two_resolution_covers_all_policies() {
    assert_eq!(
        resolve_power_of_two_capacity(64, RoundingPolicy::ExactPowerOfTwo),
        Ok(64)
    );
    assert!(resolve_power_of_two_capacity(48, RoundingPolicy::ExactPowerOfTwo).is_err());
    assert_eq!(
        resolve_power_of_two_capacity(48, RoundingPolicy::CeilPowerOfTwo),
        Ok(64)
    );
    assert_eq!(
        resolve_power_of_two_capacity(48, RoundingPolicy::FloorPowerOfTwo),
        Ok(32)
    );
    assert!(resolve_power_of_two_capacity(1, RoundingPolicy::CeilPowerOfTwo).is_err());
}

#[test]
fn element_stride_and_alignment_helpers_work() {
    assert_eq!(align_up_to(13, 8), Some(16));
    assert_eq!(align_up_to(64, 64), Some(64));
    assert_eq!(align_up_to(12, 0), None);
    assert_eq!(align_up_to(12, 6), None);
    assert_eq!(compute_element_stride(20, 8), Ok(24));
    assert!(compute_element_stride(0, 8).is_err());
    assert!(compute_element_stride(16, 3).is_err());
}

#[test]
fn geometry_passes_with_cache_line_isolation_and_budget() {
    let spec = sample_spec("audio-main", 40, RoundingPolicy::CeilPowerOfTwo);
    let geom = build_aligned_geometry(&spec);
    assert!(geom.is_ok());
    if let Ok(g) = geom {
        assert_eq!(g.aligned_slots, 64);
        assert_eq!(g.index_mask, 63);
        assert_eq!(g.usable_slots, 63);
        assert_eq!(g.cache_line_bytes, 64);
        assert_eq!(g.element_stride_bytes, 24);
        assert_eq!(g.data_region_bytes, 1536);
        assert_eq!(g.header_padded_bytes, 128);
        assert_eq!(g.total_footprint_bytes, 1664);
        assert!(g.false_sharing_free);
        assert!(g.within_memory_budget);
    }
}

#[test]
fn false_sharing_and_apple_silicon_128_line_detected() {
    let mut shared = sample_spec("bad-shared", 32, RoundingPolicy::ExactPowerOfTwo);
    shared.cache_line = CacheLineClass::AppleSilicon128;
    shared.tail_cursor_offset_bytes = 64;
    let err = build_aligned_geometry(&shared);
    assert!(matches!(
        err,
        Err(SpscRingError::FalseSharingDetected { .. })
    ));

    let mut unpadded = sample_spec("bad-unpadded", 32, RoundingPolicy::ExactPowerOfTwo);
    unpadded.head_tail_padded = false;
    assert!(matches!(
        build_aligned_geometry(&unpadded),
        Err(SpscRingError::FalseSharingDetected { .. })
    ));

    let mut good_128 = sample_spec("good-128", 32, RoundingPolicy::ExactPowerOfTwo);
    good_128.cache_line = CacheLineClass::AppleSilicon128;
    good_128.head_cursor_offset_bytes = 0;
    good_128.tail_cursor_offset_bytes = 128;
    good_128.buffer_base_offset_bytes = 256;
    assert!(build_aligned_geometry(&good_128).is_ok());
}

#[test]
fn memory_budget_and_watermark_validation_reject_invalid_specs() {
    let mut over = sample_spec("over-budget", 64, RoundingPolicy::ExactPowerOfTwo);
    over.max_memory_budget_bytes = 1024;
    assert!(matches!(
        build_aligned_geometry(&over),
        Err(SpscRingError::BudgetExceeded { .. })
    ));

    let mut bad_wm = sample_spec("bad-wm", 64, RoundingPolicy::ExactPowerOfTwo);
    bad_wm.low_watermark_pct = 80;
    bad_wm.high_watermark_pct = 40;
    assert!(matches!(
        build_aligned_geometry(&bad_wm),
        Err(SpscRingError::InvalidWatermark { .. })
    ));

    assert!(validate_watermarks(10, 101, 63).is_err());
    assert!(validate_watermarks(30, 30, 63).is_err());
}

#[test]
fn occupancy_assessment_and_series_audit() {
    let spec = sample_spec("audit-q", 16, RoundingPolicy::ExactPowerOfTwo);
    let geom = match build_aligned_geometry(&spec) {
        Ok(g) => g,
        Err(e) => {
            assert!(false, "意外失败: {}", e);
            return;
        }
    };
    let normal = OccupancySample {
        occupied_slots: 8,
        sample_rate_hz: 48_000,
        block_frames: 128,
        dropped_count: 0,
        overwritten_count: 0,
        timestamp_us: 1000,
    };
    let res = assess_occupancy(&geom, &normal, spec.role);
    assert!(res.is_ok());
    if let Ok(a) = res {
        assert_eq!(a.severity, WatermarkSeverity::Normal);
        assert_eq!(a.free_slots, 7);
        assert_eq!(a.buffered_duration_us, 21_333);
    }

    let overflow = OccupancySample {
        occupied_slots: 16,
        sample_rate_hz: 48_000,
        block_frames: 128,
        dropped_count: 2,
        overwritten_count: 1,
        timestamp_us: 2000,
    };
    let report = audit_occupancy_series(&spec, &geom, &[normal, overflow]);
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert!(!r.healthy);
        assert_eq!(r.total_dropped, 2);
        assert_eq!(r.total_overwritten, 1);
        assert_eq!(r.warnings.len(), 1);
    }
}

#[test]
fn registry_operations_and_chinese_error_messages() {
    let mut reg = SpscRingRegistry::new();
    let s1 = sample_spec("q-audio", 16, RoundingPolicy::ExactPowerOfTwo);
    let mut s2 = sample_spec("q-midi", 8, RoundingPolicy::ExactPowerOfTwo);
    s2.role = RingQueueRole::MidiEventPipe;

    assert!(reg.register(s1.clone()).is_ok());
    assert!(reg.register(s2).is_ok());
    assert_eq!(reg.role_count(), 2);
    assert_eq!(
        reg.ids_by_role(RingQueueRole::MidiEventPipe),
        vec!["q-midi".to_string()]
    );
    assert!(reg.total_footprint_bytes() > 0);
    assert_eq!(reg.audit_all().len(), 2);

    let dup_err = reg.register(s1);
    assert!(matches!(dup_err, Err(SpscRingError::DuplicateQueue { .. })));
    if let Err(e) = dup_err {
        assert!(e.to_string().contains("已存在"));
    }

    assert!(reg.remove("q-midi").is_ok());
    assert_eq!(reg.role_count(), 1);
    let missing = reg.remove("missing-id");
    assert!(matches!(missing, Err(SpscRingError::QueueNotFound { .. })));
    if let Err(e) = missing {
        assert!(e.to_string().contains("未找到"));
    }
}
