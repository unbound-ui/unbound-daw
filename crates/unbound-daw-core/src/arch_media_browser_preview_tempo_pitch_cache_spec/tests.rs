use super::{
    AssetCategory, CacheLookupOutcome, CacheTier, EvictionPolicy, HostTransportContext,
    KeyMatchMode, LaunchQuantize, MediaAssetMeta, MusicalKey, PitchBypassReason, PitchClass,
    PitchSyncPolicy, PrefetchPolicy, PreviewCacheConfig, PreviewCacheKey, PreviewCacheSpecError,
    PreviewCacheStore, ScaleMode, TempoBypassReason, TempoSyncMode, TempoSyncPolicy, TimeSignature,
    TimeStretchAlgorithm, build_browser_prefetch_plan, build_preview_render_plan,
};

fn make_loop_asset(
    id: &str,
    bpm: Option<f64>,
    key: Option<MusicalKey>,
    frames: u64,
) -> MediaAssetMeta {
    MediaAssetMeta {
        asset_id: String::from(id),
        content_hash: 0x1122_3344_5566_7788,
        sample_rate: 48_000,
        channels: 2,
        total_frames: frames,
        source_bpm: bpm,
        bpm_confidence: 0.92,
        bar_count: Some(2.0),
        time_signature: TimeSignature {
            numerator: 4,
            denominator: 4,
        },
        is_loop: true,
        source_key: key,
        key_confidence: 0.88,
        is_percussive: false,
        category: AssetCategory::Loop,
        bit_depth_bytes: 4,
    }
}

fn make_host(bpm: f64, beat_in_bar: f64, key: Option<MusicalKey>) -> HostTransportContext {
    HostTransportContext {
        host_bpm: bpm,
        time_signature: TimeSignature {
            numerator: 4,
            denominator: 4,
        },
        host_sample_rate: 48_000,
        is_playing: true,
        beat_in_bar,
        host_key: key,
    }
}

#[test]
fn test_smart_octave_tempo_sync_and_bar_inference() -> Result<(), String> {
    let asset = make_loop_asset(
        "loop_synth_140",
        Some(140.0),
        Some(MusicalKey::new(PitchClass::C, ScaleMode::Major)),
        164_571,
    );
    let host = make_host(
        70.0,
        1.25,
        Some(MusicalKey::new(PitchClass::C, ScaleMode::Major)),
    );
    let tempo_policy = TempoSyncPolicy::studio_default();
    let pitch_policy = PitchSyncPolicy::studio_default();

    let plan = build_preview_render_plan(&asset, &host, &tempo_policy, &pitch_policy, 5, 5)
        .map_err(|e| e.to_string())?;
    assert!((plan.tempo.octave_factor - 2.0).abs() < 1e-9);
    assert!((plan.tempo.effective_ratio - 1.0).abs() < 1e-9);
    assert_eq!(
        plan.tempo.bypass_reason,
        Some(TempoBypassReason::RatioNearUnity)
    );
    assert_eq!(plan.tempo.algorithm, TimeStretchAlgorithm::Bypass);
    assert!((plan.tempo.launch.delay_beats - 0.75).abs() < 1e-6);

    let mut no_bpm_asset = make_loop_asset("loop_inferred_120", None, None, 192_000);
    no_bpm_asset.bar_count = Some(2.0);
    let host_150 = make_host(150.0, 0.0, None);
    let plan_inferred =
        build_preview_render_plan(&no_bpm_asset, &host_150, &tempo_policy, &pitch_policy, 5, 5)
            .map_err(|e| e.to_string())?;
    let src_bpm = plan_inferred
        .tempo
        .source_bpm_used
        .ok_or_else(|| String::from("未能推导源速度"))?;
    assert!((src_bpm - 120.0).abs() < 1e-6);
    assert!((plan_inferred.tempo.effective_ratio - 1.25).abs() < 1e-6);
    assert_eq!(
        plan_inferred.tempo.algorithm,
        TimeStretchAlgorithm::ElasticPro
    );
    Ok(())
}

#[test]
fn test_relative_key_matching_and_percussive_formant_rules() -> Result<(), String> {
    let vocal = MediaAssetMeta {
        category: AssetCategory::Vocal,
        ..make_loop_asset(
            "vocal_am",
            Some(120.0),
            Some(MusicalKey::new(PitchClass::A, ScaleMode::Minor)),
            96_000,
        )
    };
    let host_c_maj = make_host(
        120.0,
        0.0,
        Some(MusicalKey::new(PitchClass::C, ScaleMode::Major)),
    );
    let tempo_policy = TempoSyncPolicy::studio_default();
    let pitch_policy = PitchSyncPolicy::studio_default();

    let rel_plan =
        build_preview_render_plan(&vocal, &host_c_maj, &tempo_policy, &pitch_policy, 5, 5)
            .map_err(|e| e.to_string())?;
    assert_eq!(rel_plan.pitch.semitones, 0);
    assert_eq!(
        rel_plan.pitch.bypass_reason,
        Some(PitchBypassReason::RelativeKeyAlreadyCompatible)
    );

    let host_d_maj = make_host(
        120.0,
        0.0,
        Some(MusicalKey::new(PitchClass::D, ScaleMode::Major)),
    );
    let shifted_plan =
        build_preview_render_plan(&vocal, &host_d_maj, &tempo_policy, &pitch_policy, 5, 5)
            .map_err(|e| e.to_string())?;
    assert_eq!(shifted_plan.pitch.semitones, 2);
    assert!(shifted_plan.pitch.preserve_formant);
    assert_eq!(
        shifted_plan.tempo.algorithm,
        TimeStretchAlgorithm::ComplexFormant
    );

    let drum = MediaAssetMeta {
        is_percussive: true,
        ..make_loop_asset(
            "drum_break",
            Some(100.0),
            Some(MusicalKey::new(PitchClass::F, ScaleMode::Major)),
            96_000,
        )
    };
    let drum_plan =
        build_preview_render_plan(&drum, &host_d_maj, &tempo_policy, &pitch_policy, 5, 5)
            .map_err(|e| e.to_string())?;
    assert_eq!(drum_plan.pitch.semitones, 0);
    assert_eq!(
        drum_plan.pitch.bypass_reason,
        Some(PitchBypassReason::PercussiveBypass)
    );
    assert_eq!(
        drum_plan.tempo.algorithm,
        TimeStretchAlgorithm::TransientSlice
    );
    Ok(())
}

#[test]
fn test_cache_key_quantization_stability_and_fingerprint_check() -> Result<(), String> {
    let asset = make_loop_asset(
        "bass_loop",
        Some(120.0),
        Some(MusicalKey::new(PitchClass::C, ScaleMode::Minor)),
        96_000,
    );
    let tempo_policy = TempoSyncPolicy::studio_default();
    let pitch_policy = PitchSyncPolicy::studio_default();

    let host_a = make_host(
        126.0,
        0.0,
        Some(MusicalKey::new(PitchClass::D, ScaleMode::Minor)),
    );
    let host_b = make_host(
        126.12,
        0.0,
        Some(MusicalKey::new(PitchClass::D, ScaleMode::Minor)),
    );

    let plan_a = build_preview_render_plan(&asset, &host_a, &tempo_policy, &pitch_policy, 5, 5)
        .map_err(|e| e.to_string())?;
    let plan_b = build_preview_render_plan(&asset, &host_b, &tempo_policy, &pitch_policy, 5, 5)
        .map_err(|e| e.to_string())?;

    assert_eq!(plan_a.cache_key.fingerprint, plan_b.cache_key.fingerprint);
    assert_eq!(
        plan_a.cache_key.quantized_tempo_ratio_milli,
        plan_b.cache_key.quantized_tempo_ratio_milli
    );

    let mut tampered = plan_a.cache_key.clone();
    tampered.fingerprint ^= 0x55aa;
    let err = tampered.verify_fingerprint();
    assert!(matches!(
        err,
        Err(PreviewCacheSpecError::FingerprintMismatch { .. })
    ));
    Ok(())
}

#[test]
fn test_cache_spillover_promotion_pin_protection_and_ttl() -> Result<(), String> {
    let cfg = PreviewCacheConfig {
        max_memory_bytes: 2_000,
        max_disk_bytes: 3_000,
        max_entries: 8,
        max_single_entry_bytes: 1_500,
        ttl_ticks: 100,
        eviction_policy: EvictionPolicy::Lru,
        hot_pin_min_hits: 3,
        allow_disk_spillover: true,
        tempo_quant_step_milli: 5,
        pitch_quant_step_cents: 5,
    };
    let mut store = PreviewCacheStore::new(cfg).map_err(|e| e.to_string())?;

    let k1 = PreviewCacheKey {
        asset_id: String::from("a1"),
        content_hash: 1,
        target_sample_rate: 48_000,
        channels: 2,
        quantized_tempo_ratio_milli: 1000,
        quantized_pitch_cents: 0,
        algorithm: TimeStretchAlgorithm::ElasticPro,
        preserve_formant: false,
        fingerprint: PreviewCacheKey::compute_fingerprint(
            "a1",
            1,
            48_000,
            2,
            1000,
            0,
            TimeStretchAlgorithm::ElasticPro,
            false,
        ),
    };
    let k2 = PreviewCacheKey {
        asset_id: String::from("a2"),
        content_hash: 2,
        target_sample_rate: 48_000,
        channels: 2,
        quantized_tempo_ratio_milli: 1050,
        quantized_pitch_cents: 200,
        algorithm: TimeStretchAlgorithm::ElasticPro,
        preserve_formant: false,
        fingerprint: PreviewCacheKey::compute_fingerprint(
            "a2",
            2,
            48_000,
            2,
            1050,
            200,
            TimeStretchAlgorithm::ElasticPro,
            false,
        ),
    };
    let k3 = PreviewCacheKey {
        asset_id: String::from("a3"),
        content_hash: 3,
        target_sample_rate: 48_000,
        channels: 2,
        quantized_tempo_ratio_milli: 1100,
        quantized_pitch_cents: -200,
        algorithm: TimeStretchAlgorithm::ComplexFormant,
        preserve_formant: true,
        fingerprint: PreviewCacheKey::compute_fingerprint(
            "a3",
            3,
            48_000,
            2,
            1100,
            -200,
            TimeStretchAlgorithm::ComplexFormant,
            true,
        ),
    };

    store
        .insert(k1.clone(), 900, 12, 10, true)
        .map_err(|e| e.to_string())?;
    store
        .insert(k2.clone(), 900, 15, 20, false)
        .map_err(|e| e.to_string())?;
    let res3 = store
        .insert(k3.clone(), 900, 20, 30, false)
        .map_err(|e| e.to_string())?;

    assert_eq!(res3.demoted_fingerprints, vec![k2.fingerprint]);
    let e1 = store
        .get_entry(k1.fingerprint)
        .ok_or_else(|| String::from("锁定条目不应被降级"))?;
    assert_eq!(e1.tier, CacheTier::PinnedActive);

    let (outcome, promoted) = store
        .lookup(k2.fingerprint, 40)
        .map_err(|e| e.to_string())?;
    assert_eq!(outcome, CacheLookupOutcome::HitDiskPromoted);
    let p_entry = promoted.ok_or_else(|| String::from("晋升条目缺失"))?;
    assert_eq!(p_entry.tier, CacheTier::MemoryHot);

    let expired = store.purge_expired(200);
    assert!(expired.contains(&k2.fingerprint));
    assert!(expired.contains(&k3.fingerprint));
    assert!(!expired.contains(&k1.fingerprint));

    store
        .unpin_entry(k1.fingerprint)
        .map_err(|e| e.to_string())?;
    let invalidated = store.invalidate_asset("a1");
    assert_eq!(invalidated, vec![k1.fingerprint]);

    let audit = store.audit();
    assert!(audit.is_healthy);
    assert_eq!(audit.stats.total_entries, 0);
    Ok(())
}

#[test]
fn test_weighted_cost_eviction_and_prefetch_planning() -> Result<(), String> {
    let cfg = PreviewCacheConfig {
        max_memory_bytes: 500_000,
        max_disk_bytes: 1_000_000,
        max_entries: 16,
        max_single_entry_bytes: 300_000,
        ttl_ticks: 1_000,
        eviction_policy: EvictionPolicy::WeightedCostAware,
        hot_pin_min_hits: 3,
        allow_disk_spillover: true,
        tempo_quant_step_milli: 5,
        pitch_quant_step_cents: 5,
    };
    let mut store = PreviewCacheStore::new(cfg).map_err(|e| e.to_string())?;

    let items = vec![
        make_loop_asset("item_0", Some(120.0), None, 20_000),
        make_loop_asset("item_1", Some(120.0), None, 20_000),
        make_loop_asset("item_2", Some(120.0), None, 20_000),
        make_loop_asset("item_3", Some(120.0), None, 20_000),
        make_loop_asset("item_4", Some(120.0), None, 90_000),
    ];
    let host = make_host(128.0, 0.5, None);
    let tempo_policy = TempoSyncPolicy::studio_default();
    let pitch_policy = PitchSyncPolicy::studio_default();

    let pre_cached =
        build_preview_render_plan(&items[2], &host, &tempo_policy, &pitch_policy, 5, 5)
            .map_err(|e| e.to_string())?;
    store
        .insert(
            pre_cached.cache_key.clone(),
            pre_cached.estimated_buffer_bytes,
            pre_cached.estimated_render_cost_ms,
            10,
            false,
        )
        .map_err(|e| e.to_string())?;

    let prefetch_policy = PrefetchPolicy {
        lookahead_count: 3,
        lookbehind_count: 1,
        max_prefetch_bytes_budget: 400_000,
        skip_cached_entries: true,
        prioritize_forward: true,
    };

    let plan = build_browser_prefetch_plan(
        &items,
        1,
        &host,
        &tempo_policy,
        &pitch_policy,
        &prefetch_policy,
        &store,
    )
    .map_err(|e| e.to_string())?;

    assert_eq!(plan.anchor_index, 1);
    assert_eq!(plan.skipped_cached_count, 1);
    assert_eq!(plan.skipped_over_budget_count, 1);
    let planned_indices: Vec<usize> = plan.candidates.iter().map(|c| c.list_index).collect();
    assert_eq!(planned_indices, vec![0, 3]);
    assert!(plan.total_planned_bytes <= prefetch_policy.max_prefetch_bytes_budget);

    let audit = store.audit();
    assert!(audit.is_healthy);
    assert_ne!(audit.state_checksum, 0);
    Ok(())
}

#[test]
fn test_validation_errors_are_simplified_chinese() {
    let mut bad_asset = make_loop_asset("", Some(120.0), None, 48_000);
    let e1 = bad_asset.validate();
    assert!(matches!(e1, Err(PreviewCacheSpecError::EmptyAssetId)));
    if let Err(err) = e1 {
        assert!(err.to_string().contains("媒体素材标识不能为空"));
    }

    bad_asset.asset_id = String::from("ok_id");
    bad_asset.sample_rate = 100;
    let e2 = bad_asset.validate();
    assert!(matches!(
        e2,
        Err(PreviewCacheSpecError::InvalidSampleRate { .. })
    ));
    if let Err(err) = e2 {
        assert!(err.to_string().contains("采样率超出允许范围"));
    }

    let mut strict_tempo = TempoSyncPolicy::studio_default();
    strict_tempo.mode = TempoSyncMode::HostTempo;
    strict_tempo.clamp_out_of_bounds = false;
    strict_tempo.min_stretch_ratio = 0.8;
    strict_tempo.max_stretch_ratio = 1.2;

    let asset = make_loop_asset("fast_loop", Some(160.0), None, 48_000);
    let host = make_host(80.0, 0.0, None);
    let e3 = build_preview_render_plan(
        &asset,
        &host,
        &strict_tempo,
        &PitchSyncPolicy::studio_default(),
        5,
        5,
    );
    assert!(matches!(
        e3,
        Err(PreviewCacheSpecError::StretchRatioOutOfBounds { .. })
    ));
    if let Err(err) = e3 {
        assert!(err.to_string().contains("时间拉伸倍率"));
    }

    let mut strict_pitch = PitchSyncPolicy::studio_default();
    strict_pitch.mode = KeyMatchMode::ExactRoot;
    strict_pitch.clamp_out_of_bounds = false;
    strict_pitch.min_semitone_shift = -2;
    strict_pitch.max_semitone_shift = 2;

    let pitched = make_loop_asset(
        "pad_c",
        Some(120.0),
        Some(MusicalKey::new(PitchClass::C, ScaleMode::Major)),
        48_000,
    );
    let host_f = make_host(
        120.0,
        0.0,
        Some(MusicalKey::new(PitchClass::F, ScaleMode::Major)),
    );
    let mut raw_tempo = TempoSyncPolicy::studio_default();
    raw_tempo.mode = TempoSyncMode::Raw;
    raw_tempo.launch_quantize = LaunchQuantize::Immediate;
    let e4 = build_preview_render_plan(&pitched, &host_f, &raw_tempo, &strict_pitch, 5, 5);
    assert!(matches!(
        e4,
        Err(PreviewCacheSpecError::PitchShiftOutOfBounds { .. })
    ));
    if let Err(err) = e4 {
        assert!(err.to_string().contains("变调偏移超出允许范围"));
    }
}
