use super::*;

fn sample_policy() -> PreviewPolicy {
    PreviewPolicy::default()
}

fn sample_project(bpm: f64, playing: bool, beat: f64) -> ProjectMusicalContext {
    ProjectMusicalContext {
        bpm,
        time_sig_numerator: 4,
        time_sig_denominator: 4,
        key: AudioKey::new(0, false).ok(),
        target_root_note: Some(60),
        transport_playing: playing,
        current_beat: beat,
    }
}

fn sample_asset(id: &str, bpm: Option<f64>, key: Option<AudioKey>) -> MediaPreviewAsset {
    let mut tags = BTreeSet::new();
    tags.insert("drum".to_string());
    tags.insert("loop".to_string());
    MediaPreviewAsset {
        asset_id: id.to_string(),
        title: format!("测试素材 {}", id),
        duration_secs: 4.0,
        sample_rate_hz: 48_000,
        channels: 2,
        detected_bpm: bpm,
        detected_key: key,
        is_loop: true,
        beats_per_bar: 4,
        source_root_note: Some(57),
        preview_gain_db: 0.0,
        tags,
    }
}

fn base_request(asset_id: &str) -> PreviewRequest {
    PreviewRequest {
        asset_id: asset_id.to_string(),
        sync_mode: TempoSyncMode::ProjectTempo,
        pitch_mode: PitchPreviewMode::Original,
        manual_semitones: 0,
        manual_fine_cents: 0,
        quantize: Some(LaunchQuantize::NextBeat),
        stretch_algorithm: None,
        loop_enabled: true,
        override_gain_db: None,
        start_offset_beats: 0.0,
    }
}

fn approx_eq(a: f64, b: f64, eps: f64) -> bool {
    (a - b).abs() <= eps
}

#[test]
fn audio_key_validation_and_relative_delta() -> Result<(), String> {
    assert!(AudioKey::new(12, false).is_err());
    let c_maj = AudioKey::new(0, false).map_err(|e| e.to_string())?;
    let a_min = AudioKey::new(9, true).map_err(|e| e.to_string())?;
    let d_maj = AudioKey::new(2, false).map_err(|e| e.to_string())?;
    let g_maj = AudioKey::new(7, false).map_err(|e| e.to_string())?;

    assert_eq!(c_maj.key_name(), "C Major");
    assert_eq!(a_min.key_name(), "A Minor");
    assert_eq!(c_maj.shortest_semitone_delta(a_min), 0);
    assert_eq!(c_maj.shortest_semitone_delta(d_maj), 2);
    assert_eq!(c_maj.shortest_semitone_delta(g_maj), -5);
    Ok(())
}

#[test]
fn tempo_sync_auto_match_half_and_double_time() {
    let policy = sample_policy();
    let (ratio_double, oct_double, clamped_d) =
        compute_stretch_ratio(160.0, 90.0, TempoSyncMode::AutoMatch, &policy);
    assert!(!clamped_d);
    assert_eq!(oct_double, 1);
    assert!(approx_eq(ratio_double, 1.125, 1e-9));

    let (ratio_half, oct_half, clamped_h) =
        compute_stretch_ratio(70.0, 140.0, TempoSyncMode::AutoMatch, &policy);
    assert!(!clamped_h);
    assert_eq!(oct_half, -1);
    assert!(approx_eq(ratio_half, 1.0, 1e-9));

    let (ratio_normal, oct_normal, clamped_n) =
        compute_stretch_ratio(120.0, 126.0, TempoSyncMode::AutoMatch, &policy);
    assert!(!clamped_n);
    assert_eq!(oct_normal, 0);
    assert!(approx_eq(ratio_normal, 1.05, 1e-9));
}

#[test]
fn tempo_sync_stretch_ratio_clamp_emits_warning() -> Result<(), String> {
    let mut engine = BrowserPreviewEngine::new(sample_policy()).map_err(|e| e.to_string())?;
    engine
        .register_asset(sample_asset("fast", Some(60.0), None))
        .map_err(|e| e.to_string())?;
    let project = sample_project(300.0, true, 1.0);
    let plan = engine
        .compute_plan(&project, &base_request("fast"))
        .map_err(|e| e.to_string())?;
    assert!(approx_eq(plan.stretch_ratio, 4.0, 1e-9));
    assert!(plan.warnings.contains(&PreviewWarning::StretchRatioClamped));
    assert!(approx_eq(plan.effective_duration_secs, 1.0, 1e-9));
    Ok(())
}

#[test]
fn missing_asset_tempo_falls_back_to_free_mode() -> Result<(), String> {
    let mut engine = BrowserPreviewEngine::new(sample_policy()).map_err(|e| e.to_string())?;
    engine
        .register_asset(sample_asset("no_bpm", None, None))
        .map_err(|e| e.to_string())?;
    let project = sample_project(128.0, false, 0.0);
    let plan = engine
        .compute_plan(&project, &base_request("no_bpm"))
        .map_err(|e| e.to_string())?;
    assert!(approx_eq(plan.stretch_ratio, 1.0, 1e-9));
    assert!(
        plan.warnings
            .contains(&PreviewWarning::MissingAssetTempoFallbackFree)
    );
    assert!(
        plan.warnings
            .contains(&PreviewWarning::QuantizeIgnoredWhileStopped)
    );
    Ok(())
}

#[test]
fn key_match_and_root_note_pitch_shift() -> Result<(), String> {
    let mut engine = BrowserPreviewEngine::new(sample_policy()).map_err(|e| e.to_string())?;
    let d_maj = AudioKey::new(2, false).map_err(|e| e.to_string())?;
    engine
        .register_asset(sample_asset("pad", Some(120.0), Some(d_maj)))
        .map_err(|e| e.to_string())?;
    let project = sample_project(120.0, true, 0.0);

    let mut req = base_request("pad");
    req.pitch_mode = PitchPreviewMode::KeyMatch;
    let plan = engine
        .compute_plan(&project, &req)
        .map_err(|e| e.to_string())?;
    assert_eq!(plan.pitch_shift_semitones, -2);

    req.pitch_mode = PitchPreviewMode::FollowRootNote;
    let root_plan = engine
        .compute_plan(&project, &req)
        .map_err(|e| e.to_string())?;
    assert_eq!(root_plan.pitch_shift_semitones, 3);
    assert!(approx_eq(
        root_plan.pitch_ratio,
        2.0_f64.powf(3.0 / 12.0),
        1e-9
    ));
    Ok(())
}

#[test]
fn varispeed_couples_pitch_and_tempo() -> Result<(), String> {
    let mut engine = BrowserPreviewEngine::new(sample_policy()).map_err(|e| e.to_string())?;
    engine
        .register_asset(sample_asset("vinyl", Some(60.0), None))
        .map_err(|e| e.to_string())?;
    let project = sample_project(120.0, true, 0.0);
    let mut req = base_request("vinyl");
    req.stretch_algorithm = Some(StretchAlgorithm::Varispeed);
    let plan = engine
        .compute_plan(&project, &req)
        .map_err(|e| e.to_string())?;
    assert!(approx_eq(plan.stretch_ratio, 2.0, 1e-9));
    assert_eq!(plan.pitch_shift_semitones, 12);
    assert!(
        plan.warnings
            .contains(&PreviewWarning::VarispeedCouplesPitchAndTempo)
    );
    Ok(())
}

#[test]
fn launch_quantize_boundaries_and_arm_promotion() -> Result<(), String> {
    let (start_beat, wait_beat, ignored) =
        compute_scheduled_start_beat(2.25, 4, LaunchQuantize::NextBar, true);
    assert!(!ignored);
    assert!(approx_eq(start_beat, 4.0, 1e-9));
    assert!(approx_eq(wait_beat, 1.75, 1e-9));

    let mut engine = BrowserPreviewEngine::new(sample_policy()).map_err(|e| e.to_string())?;
    engine
        .register_asset(sample_asset("loop1", Some(120.0), None))
        .map_err(|e| e.to_string())?;
    let project = sample_project(120.0, true, 2.25);
    let mut req = base_request("loop1");
    req.quantize = Some(LaunchQuantize::NextBar);
    let _plan = engine
        .arm_or_play(&project, &req)
        .map_err(|e| e.to_string())?;
    assert_eq!(
        engine.snapshot().transport_state,
        PreviewTransportState::Armed
    );

    let early = engine
        .promote_armed_to_playing(3.5)
        .map_err(|e| e.to_string())?;
    assert!(!early);
    assert_eq!(
        engine.snapshot().transport_state,
        PreviewTransportState::Armed
    );

    let ready = engine
        .promote_armed_to_playing(4.0)
        .map_err(|e| e.to_string())?;
    assert!(ready);
    assert_eq!(
        engine.snapshot().transport_state,
        PreviewTransportState::Playing
    );

    engine.pause().map_err(|e| e.to_string())?;
    assert_eq!(
        engine.snapshot().transport_state,
        PreviewTransportState::Paused
    );
    engine.resume().map_err(|e| e.to_string())?;
    assert_eq!(
        engine.snapshot().transport_state,
        PreviewTransportState::Playing
    );
    engine.stop().map_err(|e| e.to_string())?;
    assert_eq!(
        engine.snapshot().transport_state,
        PreviewTransportState::Stopped
    );
    Ok(())
}

#[test]
fn registry_capacity_duplicate_and_filters() -> Result<(), String> {
    let mut policy = sample_policy();
    policy.max_queued_assets = 2;
    let mut engine = BrowserPreviewEngine::new(policy).map_err(|e| e.to_string())?;
    engine
        .register_asset(sample_asset("a1", Some(100.0), None))
        .map_err(|e| e.to_string())?;
    assert!(
        engine
            .register_asset(sample_asset("a1", Some(100.0), None))
            .is_err()
    );
    engine
        .register_asset(sample_asset("a2", Some(128.0), None))
        .map_err(|e| e.to_string())?;
    assert!(
        engine
            .register_asset(sample_asset("a3", Some(140.0), None))
            .is_err()
    );

    assert_eq!(engine.asset_count(), 2);
    assert_eq!(engine.filter_assets_by_tag("drum").len(), 2);
    assert_eq!(engine.filter_assets_by_bpm_range(120.0, 140.0).len(), 1);
    let _removed = engine.remove_asset("a2").map_err(|e| e.to_string())?;
    assert_eq!(engine.asset_count(), 1);
    Ok(())
}

#[test]
fn invalid_inputs_produce_chinese_errors() -> Result<(), String> {
    let mut bad_policy = sample_policy();
    bad_policy.max_queued_assets = 0;
    let err = BrowserPreviewEngine::new(bad_policy)
        .err()
        .ok_or_else(|| "预期返回策略错误".to_string())?;
    assert!(err.to_string().contains("试听策略配置无效"));

    let engine = BrowserPreviewEngine::new(sample_policy()).map_err(|e| e.to_string())?;
    let missing_err = engine
        .compute_plan(&sample_project(120.0, false, 0.0), &base_request("missing"))
        .err()
        .ok_or_else(|| "预期返回素材不存在错误".to_string())?;
    assert!(missing_err.to_string().contains("未找到指定的媒体试听素材"));
    Ok(())
}
