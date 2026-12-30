use std::collections::BTreeMap;

use super::{
    FilterShape, LISTENER_PHASE_ALIGNMENT_EXTRA_KEY, ListenerPhaseAlignmentState,
    ListenerPhaseError, ListenerPhasePlan, MAX_ALIGNMENT_DELAY_MS, MAX_COMPENSATION_BANDS,
    MAX_COMPENSATION_PROFILES, MAX_SAFE_PREAMP_CUT_DB, MAX_SPEAKER_CHANNELS, PhaseCompensationBand,
    PhaseCompensationProfile, PhaseTargetCurve, SCHEMA_VERSION, SPEED_OF_SOUND_MPS,
    SpeakerAlignmentChannel, SpeakerRole, build_default_compensation_profile,
    compute_comb_filter_notch_hz, compute_delay_samples, compute_effective_trim_db,
    compute_phase_shift_deg, compute_safe_preamp_db, compute_speaker_delays_from_distance,
    compute_state_fingerprint, decode_state_json, default_stereo_alignment_plan,
    default_stereo_alignment_state, encode_state_json, export_alignment_summary_table,
    normalize_phase_deg, plan_listener_alignment, read_state_extra,
    speed_of_sound_from_temperature_c, validate_alignment_state, write_state_extra,
};

fn build_channel(
    idx: u8,
    label: &str,
    role: SpeakerRole,
    distance_m: f64,
) -> SpeakerAlignmentChannel {
    SpeakerAlignmentChannel {
        channel_index: idx,
        label: label.to_string(),
        role,
        distance_m,
        delay_ms: 0.0,
        polarity_inverted: false,
        phase_offset_deg: 0.0,
        trim_db: 0.0,
    }
}

#[test]
fn test_speed_of_sound_temperature_formula() -> Result<(), ListenerPhaseError> {
    let c20 = speed_of_sound_from_temperature_c(20.0)?;
    assert!((c20 - 343.42).abs() < 1e-6);
    let c0 = speed_of_sound_from_temperature_c(0.0)?;
    assert!((c0 - 331.3).abs() < 1e-6);
    assert!(matches!(
        speed_of_sound_from_temperature_c(-25.0),
        Err(ListenerPhaseError::InvalidTemperature(_))
    ));
    assert!(matches!(
        speed_of_sound_from_temperature_c(f64::NAN),
        Err(ListenerPhaseError::NonFiniteValue)
    ));
    Ok(())
}

#[test]
fn test_compute_delays_from_speaker_distances() -> Result<(), ListenerPhaseError> {
    let mut plan = ListenerPhasePlan {
        reference_channel: 0,
        speed_of_sound_mps: SPEED_OF_SOUND_MPS,
        temperature_c: 20.0,
        sample_rate_hz: 48_000,
        auto_delay_enabled: true,
        channels: vec![
            build_channel(0, "左前置", SpeakerRole::FrontLeft, 2.0),
            build_channel(1, "右前置", SpeakerRole::FrontRight, 2.343),
            build_channel(2, "中置", SpeakerRole::Center, 1.657),
        ],
    };
    let summary = compute_speaker_delays_from_distance(&mut plan)?;
    assert!((plan.channels[1].delay_ms - 0.0).abs() < 1e-6);
    assert!((plan.channels[0].delay_ms - 1.0).abs() < 1e-6);
    assert!((plan.channels[2].delay_ms - 2.0).abs() < 1e-6);
    assert!((summary.max_delay_ms - 2.0).abs() < 1e-6);
    assert!((summary.max_delay_samples - 96.0).abs() < 1e-6);
    Ok(())
}

#[test]
fn test_delay_samples_precision_and_bounds() -> Result<(), ListenerPhaseError> {
    let samples_48k = compute_delay_samples(10.0, 48_000)?;
    assert!((samples_48k - 480.0).abs() < 1e-6);
    let samples_96k = compute_delay_samples(2.5, 96_000)?;
    assert!((samples_96k - 240.0).abs() < 1e-6);
    assert!(matches!(
        compute_delay_samples(MAX_ALIGNMENT_DELAY_MS + 0.1, 48_000),
        Err(ListenerPhaseError::DelayOutOfRange(_))
    ));
    assert!(matches!(
        compute_delay_samples(1.0, 4_000),
        Err(ListenerPhaseError::InvalidSampleRate(4_000))
    ));
    Ok(())
}

#[test]
fn test_phase_normalization_and_shift() -> Result<(), ListenerPhaseError> {
    assert!((normalize_phase_deg(0.0)? - 0.0).abs() < 1e-6);
    assert!((normalize_phase_deg(190.0)? - (-170.0)).abs() < 1e-6);
    assert!((normalize_phase_deg(-190.0)? - 170.0).abs() < 1e-6);
    assert!((normalize_phase_deg(360.0)? - 0.0).abs() < 1e-6);
    let shift_1khz = compute_phase_shift_deg(0.5, 1_000.0)?;
    assert!((shift_1khz.abs() - 180.0).abs() < 1e-6);
    Ok(())
}

#[test]
fn test_comb_filter_notch_frequencies() -> Result<(), ListenerPhaseError> {
    let f1 = compute_comb_filter_notch_hz(1.0, 1)?;
    let f2 = compute_comb_filter_notch_hz(1.0, 2)?;
    assert!((f1 - 500.0).abs() < 1e-6);
    assert!((f2 - 1_500.0).abs() < 1e-6);
    assert!(matches!(
        compute_comb_filter_notch_hz(1.0, 0),
        Err(ListenerPhaseError::InvalidHarmonicOrder)
    ));
    assert!(matches!(
        compute_comb_filter_notch_hz(0.0, 1),
        Err(ListenerPhaseError::DelayOutOfRange(_))
    ));
    Ok(())
}

#[test]
fn test_polarity_inversion_adds_180_degrees() -> Result<(), ListenerPhaseError> {
    let mut plan = default_stereo_alignment_plan(48_000);
    plan.channels[1].polarity_inverted = true;
    let summary = compute_speaker_delays_from_distance(&mut plan)?;
    assert!((summary.channels[0].phase_at_1khz_deg - 0.0).abs() < 1e-6);
    assert!((summary.channels[1].phase_at_1khz_deg.abs() - 180.0).abs() < 1e-6);
    Ok(())
}

#[test]
fn test_reject_too_many_speaker_channels() {
    let channels: Vec<SpeakerAlignmentChannel> = (0..=(MAX_SPEAKER_CHANNELS as u8))
        .map(|i| build_channel(i, "声道", SpeakerRole::Custom, 1.5))
        .collect();
    let mut state = default_stereo_alignment_state(48_000);
    state.phase_plan.channels = channels;
    assert!(matches!(
        validate_alignment_state(&state),
        Err(ListenerPhaseError::TooManySpeakers { .. })
    ));
}

#[test]
fn test_reject_duplicate_channel_and_missing_reference() {
    let mut dup_state = default_stereo_alignment_state(48_000);
    dup_state.phase_plan.channels[1].channel_index = 0;
    assert!(matches!(
        validate_alignment_state(&dup_state),
        Err(ListenerPhaseError::DuplicateChannelIndex(0))
    ));
    let mut ref_state = default_stereo_alignment_state(48_000);
    ref_state.phase_plan.reference_channel = 7;
    assert!(matches!(
        validate_alignment_state(&ref_state),
        Err(ListenerPhaseError::InvalidReferenceChannel(7))
    ));
}

#[test]
fn test_reject_distance_exceeding_max_delay() {
    let mut plan = ListenerPhasePlan {
        reference_channel: 0,
        speed_of_sound_mps: SPEED_OF_SOUND_MPS,
        temperature_c: 20.0,
        sample_rate_hz: 48_000,
        auto_delay_enabled: true,
        channels: vec![
            build_channel(0, "近场", SpeakerRole::FrontLeft, 1.0),
            build_channel(1, "远场", SpeakerRole::FrontRight, 19.5),
        ],
    };
    assert!(matches!(
        compute_speaker_delays_from_distance(&mut plan),
        Err(ListenerPhaseError::DelayOutOfRange(_))
    ));
}

#[test]
fn test_safe_preamp_calculation_and_clamping() -> Result<(), ListenerPhaseError> {
    let harman =
        build_default_compensation_profile("harman", "哈曼参考", PhaseTargetCurve::HarmanReference);
    let preamp = compute_safe_preamp_db(&harman)?;
    assert!((preamp - (-5.0)).abs() < 1e-6);

    let heavy_boost = PhaseCompensationProfile {
        id: "heavy".to_string(),
        display_name: "强提升".to_string(),
        target_curve: PhaseTargetCurve::Custom,
        preamp_db: 0.0,
        max_boost_db: 12.0,
        bypass: false,
        bands: (0..4)
            .map(|i| PhaseCompensationBand {
                band_index: i,
                shape: FilterShape::Peak,
                freq_hz: 500.0 + f64::from(i) * 500.0,
                gain_db: 10.0,
                q: 1.0,
                enabled: true,
            })
            .collect(),
    };
    let clamped = compute_safe_preamp_db(&heavy_boost)?;
    assert!((clamped - MAX_SAFE_PREAMP_CUT_DB).abs() < 1e-6);
    Ok(())
}

#[test]
fn test_bypassed_profile_returns_zero_preamp() -> Result<(), ListenerPhaseError> {
    let mut profile =
        build_default_compensation_profile("diffuse", "扩散场", PhaseTargetCurve::DiffuseField);
    profile.bypass = true;
    let preamp = compute_safe_preamp_db(&profile)?;
    assert!((preamp - 0.0).abs() < 1e-6);
    Ok(())
}

#[test]
fn test_effective_trim_db_and_validation() -> Result<(), ListenerPhaseError> {
    let mut ch = build_channel(0, "左主监听", SpeakerRole::FrontLeft, 1.5);
    ch.trim_db = -3.0;
    let effective = compute_effective_trim_db(&ch, -4.5)?;
    assert!((effective - (-7.5)).abs() < 1e-6);
    ch.trim_db = 20.0;
    assert!(matches!(
        compute_effective_trim_db(&ch, 0.0),
        Err(ListenerPhaseError::InvalidTrimDb(_))
    ));
    Ok(())
}

#[test]
fn test_reject_too_many_profiles_and_bands() {
    let mut state = default_stereo_alignment_state(48_000);
    state.profiles = (0..=MAX_COMPENSATION_PROFILES)
        .map(|i| {
            build_default_compensation_profile(
                &format!("p_{i}"),
                "档案",
                PhaseTargetCurve::StudioFlat,
            )
        })
        .collect();
    state.active_profile_id = Some("p_0".to_string());
    assert!(matches!(
        validate_alignment_state(&state),
        Err(ListenerPhaseError::TooManyProfiles { .. })
    ));

    let too_many_bands = PhaseCompensationProfile {
        id: "many_bands".to_string(),
        display_name: "过量频段".to_string(),
        target_curve: PhaseTargetCurve::Custom,
        preamp_db: 0.0,
        max_boost_db: 6.0,
        bypass: false,
        bands: (0..=(MAX_COMPENSATION_BANDS as u8))
            .map(|i| PhaseCompensationBand {
                band_index: i,
                shape: FilterShape::Peak,
                freq_hz: 100.0 + f64::from(i) * 100.0,
                gain_db: 0.0,
                q: 1.0,
                enabled: true,
            })
            .collect(),
    };
    assert!(matches!(
        compute_safe_preamp_db(&too_many_bands),
        Err(ListenerPhaseError::TooManyBands { .. })
    ));
}

#[test]
fn test_reject_missing_active_profile_and_schema_version() {
    let mut state = default_stereo_alignment_state(48_000);
    state.active_profile_id = Some("not_exists".to_string());
    assert!(matches!(
        validate_alignment_state(&state),
        Err(ListenerPhaseError::MissingActiveProfile(_))
    ));

    let mut bad_ver = default_stereo_alignment_state(48_000);
    bad_ver.schema_version = SCHEMA_VERSION + 1;
    assert!(matches!(
        validate_alignment_state(&bad_ver),
        Err(ListenerPhaseError::UnsupportedSchemaVersion(_))
    ));
}

#[test]
fn test_json_codec_roundtrip_and_extra_fields() -> Result<(), ListenerPhaseError> {
    let mut state = default_stereo_alignment_state(48_000);
    state.phase_plan.channels[0].distance_m = 1.8;
    state.phase_plan.channels[1].distance_m = 2.143;
    let (_summary, _preamp) = plan_listener_alignment(&mut state)?;

    let encoded = encode_state_json(&state)?;
    let decoded = decode_state_json(&encoded)?;
    assert_eq!(state, decoded);

    let mut extra = BTreeMap::new();
    assert!(read_state_extra(&extra)?.is_none());
    write_state_extra(&mut extra, &state)?;
    assert!(extra.contains_key(LISTENER_PHASE_ALIGNMENT_EXTRA_KEY));
    let restored = read_state_extra(&extra)?;
    assert_eq!(restored, Some(state));
    Ok(())
}

#[test]
fn test_deterministic_fingerprint_stability() -> Result<(), ListenerPhaseError> {
    let mut s1 = default_stereo_alignment_state(48_000);
    let mut s2 = default_stereo_alignment_state(48_000);
    s2.phase_plan.channels[0].delay_ms = -0.0;
    let fp1 = compute_state_fingerprint(&s1);
    let fp2 = compute_state_fingerprint(&s2);
    assert_eq!(fp1, fp2);

    s1.global_bypass = true;
    let fp3 = compute_state_fingerprint(&s1);
    assert_ne!(fp1, fp3);

    let json1 = encode_state_json(&s2)?;
    let decoded: ListenerPhaseAlignmentState = decode_state_json(&json1)?;
    assert_eq!(compute_state_fingerprint(&decoded), fp2);
    Ok(())
}

#[test]
fn test_export_alignment_summary_table_chinese_copy() -> Result<(), ListenerPhaseError> {
    let mut plan = default_stereo_alignment_plan(48_000);
    plan.channels[0].distance_m = 1.5;
    plan.channels[1].distance_m = 1.843;
    let summary = compute_speaker_delays_from_distance(&mut plan)?;
    let table = export_alignment_summary_table(&summary);
    assert!(table.contains("听音位相位对齐摘要"));
    assert!(table.contains("左主监听"));
    assert!(table.contains("右主监听"));
    assert!(table.contains("极性反转"));
    Ok(())
}

#[test]
fn test_manual_delay_preserved_when_auto_disabled() -> Result<(), ListenerPhaseError> {
    let mut plan = default_stereo_alignment_plan(48_000);
    plan.auto_delay_enabled = false;
    plan.channels[0].delay_ms = 3.25;
    plan.channels[1].delay_ms = 1.5;
    let summary = compute_speaker_delays_from_distance(&mut plan)?;
    assert!((plan.channels[0].delay_ms - 3.25).abs() < 1e-6);
    assert!((plan.channels[1].delay_ms - 1.5).abs() < 1e-6);
    assert!((summary.max_delay_ms - 3.25).abs() < 1e-6);
    Ok(())
}
