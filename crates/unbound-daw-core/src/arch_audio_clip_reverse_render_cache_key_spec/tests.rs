use super::*;

fn sample_spec(asset_id: &str, start: u64, end: u64) -> ReverseRenderSpec {
    let mapping = match ChannelMappingSpec::identity(2) {
        Ok(v) => v,
        Err(e) => {
            let msg = e.to_string();
            assert!(msg.is_empty(), "{}", msg);
            loop {}
        }
    };
    let range = match SourceRange::new(start, end) {
        Ok(v) => v,
        Err(e) => {
            let msg = e.to_string();
            assert!(msg.is_empty(), "{}", msg);
            loop {}
        }
    };
    ReverseRenderSpec {
        source_asset_id: asset_id.to_string(),
        source_content_hash: 0x1122_3344_5566_7788,
        source_sample_rate: 48_000,
        source_total_frames: 100_000,
        range,
        channel_mapping: mapping,
        stretch: StretchParams::bypass(),
        fade_in_frames: 0,
        fade_out_frames: 0,
        fade_mode: FadeEdgeMode::Linear,
        reverse_enabled: true,
        schema_version: 1,
    }
}

#[test]
fn canonical_cache_key_ignores_route_order_whitespace_and_bypass_noise() {
    let mut a = sample_spec("  asset-alpha  ", 1_000, 9_000);
    a.channel_mapping = ChannelMappingSpec {
        source_channels: 2,
        target_channels: 2,
        routes: vec![
            ChannelRoute {
                source_channel: 1,
                target_channel: 1,
                gain_milli_db: 0,
                invert_phase: false,
            },
            ChannelRoute {
                source_channel: 0,
                target_channel: 0,
                gain_milli_db: 0,
                invert_phase: false,
            },
        ],
    };
    a.stretch = StretchParams {
        algorithm: StretchAlgorithm::Bypass,
        time_ratio_ppm: 1_500_000,
        pitch_cents: 200,
        window_frames: 2048,
        hop_frames: 512,
        preserve_formants: true,
        transient_sensitivity_bps: 5000,
    };
    a.fade_mode = FadeEdgeMode::EqualPower;

    let b = sample_spec("asset-alpha", 1_000, 9_000);
    let (key_a, bytes_a) = match compute_cache_key(&a) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    let (key_b, bytes_b) = match compute_cache_key(&b) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    assert_eq!(key_a, key_b);
    assert_eq!(bytes_a, bytes_b);

    let hex = key_a.to_hex_string();
    let parsed = match CacheKeyFingerprint::from_hex_string(&hex, key_a.canonical_byte_len) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    assert_eq!(parsed, key_a);
    assert!(CacheKeyFingerprint::from_hex_string("bad-hex", 0).is_err());

    let mut c = b.clone();
    c.reverse_enabled = false;
    let (key_c, _) = match compute_cache_key(&c) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    assert_ne!(key_a, key_c);
}

#[test]
fn validation_rejects_invalid_ranges_channels_stretch_and_fades() {
    let mut bad_id = sample_spec("   ", 0, 100);
    let err = bad_id.canonicalize().err();
    assert!(matches!(err, Some(ReverseCacheError::EmptySourceAssetId)));
    if let Some(e) = err {
        assert!(e.to_string().contains("不能为空"));
    }

    bad_id.source_asset_id = "ok".to_string();
    bad_id.range = SourceRange {
        start_frame: 500,
        end_frame: 500,
    };
    assert!(matches!(
        bad_id.canonicalize().err(),
        Some(ReverseCacheError::InvalidSourceRange { .. })
    ));

    let mut dup_target = sample_spec("ok", 0, 1000);
    dup_target.channel_mapping.routes = vec![
        ChannelRoute {
            source_channel: 0,
            target_channel: 0,
            gain_milli_db: 0,
            invert_phase: false,
        },
        ChannelRoute {
            source_channel: 1,
            target_channel: 0,
            gain_milli_db: 0,
            invert_phase: false,
        },
    ];
    assert!(matches!(
        dup_target.canonicalize().err(),
        Some(ReverseCacheError::DuplicateTargetChannel { target_channel: 0 })
    ));

    assert!(
        StretchParams::from_ratio_f64(
            StretchAlgorithm::PhaseVocoder,
            f64::NAN,
            0,
            1024,
            256,
            false,
            0
        )
        .is_err()
    );

    let mut bad_fade = sample_spec("ok", 0, 500);
    bad_fade.fade_in_frames = 300;
    bad_fade.fade_out_frames = 250;
    assert!(matches!(
        bad_fade.canonicalize().err(),
        Some(ReverseCacheError::InvalidFadeLength { .. })
    ));
}

#[test]
fn stretch_params_canonicalize_non_windowed_and_compute_output_frames() {
    let varispeed = match StretchParams::from_ratio_f64(
        StretchAlgorithm::ResampleVarispeed,
        1.5,
        -100,
        4096,
        1024,
        true,
        9000,
    ) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    assert_eq!(varispeed.window_frames, 0);
    assert_eq!(varispeed.hop_frames, 0);
    assert!(!varispeed.preserve_formants);
    assert_eq!(varispeed.transient_sensitivity_bps, 0);
    assert_eq!(varispeed.output_frames_for(1_000), Ok(1_500));

    let pv_ok = StretchParams {
        algorithm: StretchAlgorithm::PhaseVocoder,
        time_ratio_ppm: 2_000_000,
        pitch_cents: 0,
        window_frames: 2048,
        hop_frames: 512,
        preserve_formants: true,
        transient_sensitivity_bps: 2500,
    };
    assert_eq!(pv_ok.output_frames_for(1_000), Ok(2_000));
}

#[test]
fn reverse_frame_mapper_symmetric_involution_and_chunk_mapping() {
    let range = match SourceRange::new(100, 110) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    let rev = match ReverseFrameMapper::new(range, true) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    assert_eq!(rev.output_to_source_frame(0), Ok(109));
    assert_eq!(rev.output_to_source_frame(9), Ok(100));
    assert_eq!(rev.source_to_output_offset(109), Ok(0));
    assert_eq!(rev.source_to_output_offset(100), Ok(9));
    assert_eq!(rev.symmetry_pair(2), Ok((2, 7)));

    for offset in 0..range.len() {
        assert_eq!(rev.verify_involution(offset), Ok(true));
    }
    assert!(rev.output_to_source_frame(10).is_err());
    assert!(rev.source_to_output_offset(99).is_err());
    assert!(rev.source_to_output_offset(110).is_err());

    let (chunk_range, needs_reverse) = match rev.map_output_chunk_to_source(2, 4) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    assert!(needs_reverse);
    assert_eq!(chunk_range.start_frame, 104);
    assert_eq!(chunk_range.end_frame, 108);

    let fwd = match ReverseFrameMapper::new(range, false) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    assert_eq!(fwd.output_to_source_frame(0), Ok(100));
    assert_eq!(
        fwd.map_output_chunk_to_source(2, 4),
        Ok((
            SourceRange {
                start_frame: 102,
                end_frame: 106
            },
            false
        ))
    );
}

#[test]
fn chunk_read_validation_and_reverse_interleaved_copy() {
    let source = vec![1.0f32, -1.0, 2.0, -2.0, 3.0, -3.0, 4.0, -4.0, 5.0, -5.0];
    let range = match SourceRange::new(1, 5) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    let mapper = match ReverseFrameMapper::new(range, true) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    let reversed = match read_and_reverse_chunk(&source, 2, &mapper, 0, 4) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    assert_eq!(reversed, vec![5.0, -5.0, 4.0, -4.0, 3.0, -3.0, 2.0, -2.0]);

    let sum_pos = match validate_chunk_samples(&[0.0f32, 1.0f32], 1, 2, None) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    let sum_neg = match validate_chunk_samples(&[-0.0f32, 1.0f32], 1, 2, Some(sum_pos)) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    assert_eq!(sum_pos, sum_neg);
    assert!(matches!(
        validate_chunk_samples(&[f32::NAN, 0.0], 1, 2, None),
        Err(ReverseCacheError::NonFiniteSample { sample_index: 0 })
    ));

    let mut plan = match build_chunk_read_plan(5, 2, 2) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    assert_eq!(plan.chunks.len(), 3);
    plan.chunks[0].target_checksum = 111;
    plan.chunks[1].target_checksum = 222;
    plan.chunks[2].target_checksum = 333;

    let report = match validate_chunk_coverage(&plan, &plan.chunks) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    assert_eq!(report.verified_chunks, 3);
    assert_eq!(report.total_frames, 5);
    assert_eq!(report.tail_frames, 1);
    assert_eq!(report.total_bytes, 40);

    let missing = &plan.chunks[..2];
    assert!(matches!(
        validate_chunk_coverage(&plan, missing),
        Err(ReverseCacheError::MissingChunk { chunk_index: 2 })
    ));
}

#[test]
fn cache_eviction_lru_pinning_and_partial_invalidation() {
    let mut cache = match ReverseRenderCache::new(CacheBudget {
        max_entries: 3,
        max_bytes: 1_000,
        policy: EvictionPolicy::LeastRecentlyUsed,
    }) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };

    let s1 = sample_spec("clip-a", 0, 1_000);
    let s2 = sample_spec("clip-a", 1_000, 2_000);
    let s3 = sample_spec("clip-b", 0, 1_000);
    let mut s4 = sample_spec("clip-c", 0, 1_000);
    s4.reverse_enabled = false;

    let (k1, _) = match cache.insert(&s1, 300, 1, 10, true) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    let (k2, _) = match cache.insert(&s2, 300, 1, 20, false) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    let (k3, _) = match cache.insert(&s3, 300, 1, 30, false) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };

    assert!(cache.get(&k2).is_some());
    assert!(cache.audit_invariants().is_ok());

    let (k4, evict) = match cache.insert(&s4, 300, 1, 40, false) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    assert_eq!(evict.evicted_keys, vec![k3]);
    assert!(cache.get(&k1).is_some());
    assert!(cache.get(&k2).is_some());
    assert!(cache.get(&k4).is_some());
    assert!(cache.audit_invariants().is_ok());

    let dirty = match SourceRange::new(500, 1_500) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    let inv = cache.invalidate(
        &InvalidationScope::BySourceRangeOverlap {
            source_asset_id: "clip-a".to_string(),
            dirty_range: dirty,
        },
        false,
    );
    assert_eq!(inv.removed_keys, vec![k2]);
    assert_eq!(inv.skipped_pinned_keys, vec![k1]);
    assert_eq!(inv.freed_bytes, 300);
    assert!(cache.audit_invariants().is_ok());

    let inv_force = cache.invalidate(
        &InvalidationScope::BySourceAsset {
            source_asset_id: "clip-a".to_string(),
        },
        true,
    );
    assert_eq!(inv_force.removed_keys, vec![k1]);
    assert!(cache.stats().entry_count == 1);
    assert!(cache.audit_invariants().is_ok());

    assert!(cache.set_pinned(&k4, true).is_ok());
    let inv_rev = cache.invalidate(
        &InvalidationScope::ByReverseMode {
            reverse_enabled: false,
        },
        true,
    );
    assert_eq!(inv_rev.removed_keys, vec![k4]);
    assert_eq!(cache.stats().entry_count, 0);
    assert!(cache.audit_invariants().is_ok());
}
