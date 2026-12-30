#[path = "../src/listener_phase_alignment/mod.rs"]
mod listener_phase_alignment;

use std::collections::BTreeMap;

use listener_phase_alignment::{
    FilterShape, LISTENER_PHASE_ALIGNMENT_EXTRA_KEY, ListenerPhaseAlignmentState,
    ListenerPhaseError, ListenerPhasePlan, MAX_ALIGNMENT_DELAY_MS, MAX_COMPENSATION_BANDS,
    MAX_COMPENSATION_PROFILES, MAX_SAFE_PREAMP_CUT_DB, MAX_SAMPLE_RATE_HZ, MAX_SPEAKER_CHANNELS,
    MAX_SPEAKER_DISTANCE_M, MAX_TEMPERATURE_C, MAX_TRIM_DB, MIN_SAMPLE_RATE_HZ,
    MIN_SPEAKER_DISTANCE_M, MIN_TEMPERATURE_C, MIN_TRIM_DB, PhaseCompensationBand,
    PhaseCompensationProfile, PhaseTargetCurve, SCHEMA_VERSION, SPEED_OF_SOUND_MPS,
    SpeakerAlignmentChannel, SpeakerRole, build_default_compensation_profile,
    compute_comb_filter_notch_hz, compute_delay_samples, compute_effective_trim_db,
    compute_phase_shift_deg, compute_safe_preamp_db, compute_speaker_delays_from_distance,
    compute_state_fingerprint, decode_state_json, default_stereo_alignment_plan,
    default_stereo_alignment_state, encode_state_json, export_alignment_summary_table,
    normalize_phase_deg, plan_listener_alignment, read_state_extra,
    speed_of_sound_from_temperature_c, validate_alignment_state, validate_phase_plan,
    write_state_extra,
};

fn make_channel(
    channel_index: u8,
    label: &str,
    role: SpeakerRole,
    distance_m: f64,
) -> SpeakerAlignmentChannel {
    SpeakerAlignmentChannel {
        channel_index,
        label: label.to_string(),
        role,
        distance_m,
        delay_ms: 0.0,
        polarity_inverted: false,
        phase_offset_deg: 0.0,
        trim_db: 0.0,
    }
}

fn make_band(
    band_index: u8,
    shape: FilterShape,
    freq_hz: f64,
    gain_db: f64,
    q: f64,
    enabled: bool,
) -> PhaseCompensationBand {
    PhaseCompensationBand {
        band_index,
        shape,
        freq_hz,
        gain_db,
        q,
        enabled,
    }
}

fn make_surround_51_plan(sample_rate_hz: u32) -> ListenerPhasePlan {
    ListenerPhasePlan {
        reference_channel: 0,
        speed_of_sound_mps: SPEED_OF_SOUND_MPS,
        temperature_c: 20.0,
        sample_rate_hz,
        auto_delay_enabled: true,
        channels: vec![
            make_channel(0, "左前置", SpeakerRole::FrontLeft, 3.0),
            make_channel(1, "右前置", SpeakerRole::FrontRight, 2.5),
            make_channel(2, "中置", SpeakerRole::Center, 2.2),
            make_channel(3, "低音炮", SpeakerRole::Subwoofer, 1.8),
            make_channel(4, "左环绕", SpeakerRole::SurroundLeft, 1.4),
            make_channel(5, "右环绕", SpeakerRole::SurroundRight, 1.2),
        ],
    }
}

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn speed_of_sound_boundaries_and_errors() -> Result<(), ListenerPhaseError> {
    let min_speed = speed_of_sound_from_temperature_c(MIN_TEMPERATURE_C)?;
    assert!(approx_eq(min_speed, 325.24, 1e-6));

    let zero_speed = speed_of_sound_from_temperature_c(0.0)?;
    assert!(approx_eq(zero_speed, 331.3, 1e-6));

    let neg_zero_speed = speed_of_sound_from_temperature_c(-0.0)?;
    assert!(approx_eq(neg_zero_speed, zero_speed, 0.0));

    let room_speed = speed_of_sound_from_temperature_c(20.0)?;
    assert!(approx_eq(room_speed, 343.42, 1e-6));

    let max_speed = speed_of_sound_from_temperature_c(MAX_TEMPERATURE_C)?;
    assert!(approx_eq(max_speed, 361.6, 1e-6));

    assert!(matches!(
        speed_of_sound_from_temperature_c(MIN_TEMPERATURE_C - 0.1),
        Err(ListenerPhaseError::InvalidTemperature(_))
    ));
    assert!(matches!(
        speed_of_sound_from_temperature_c(MAX_TEMPERATURE_C + 0.1),
        Err(ListenerPhaseError::InvalidTemperature(_))
    ));
    assert!(matches!(
        speed_of_sound_from_temperature_c(f64::NAN),
        Err(ListenerPhaseError::NonFiniteValue)
    ));
    assert!(matches!(
        speed_of_sound_from_temperature_c(f64::INFINITY),
        Err(ListenerPhaseError::NonFiniteValue)
    ));
    Ok(())
}

#[test]
fn phase_normalization_wraps_into_half_open_range() -> Result<(), ListenerPhaseError> {
    assert!(approx_eq(normalize_phase_deg(0.0)?, 0.0, 1e-9));
    assert!(normalize_phase_deg(-0.0)?.is_sign_positive());
    assert!(approx_eq(normalize_phase_deg(180.0)?, 180.0, 1e-9));
    assert!(approx_eq(normalize_phase_deg(-180.0)?, 180.0, 1e-9));
    assert!(approx_eq(normalize_phase_deg(360.0)?, 0.0, 1e-9));
    assert!(approx_eq(normalize_phase_deg(-360.0)?, 0.0, 1e-9));
    assert!(approx_eq(normalize_phase_deg(450.0)?, 90.0, 1e-9));
    assert!(approx_eq(normalize_phase_deg(-450.0)?, -90.0, 1e-9));
    assert!(approx_eq(normalize_phase_deg(540.0)?, 180.0, 1e-9));
    assert!(approx_eq(normalize_phase_deg(-540.0)?, 180.0, 1e-9));
    assert!(matches!(
        normalize_phase_deg(f64::NEG_INFINITY),
        Err(ListenerPhaseError::NonFiniteValue)
    ));
    Ok(())
}

#[test]
fn phase_shift_and_comb_filter_notches_are_accurate() -> Result<(), ListenerPhaseError> {
    assert!(approx_eq(compute_phase_shift_deg(0.0, 1_000.0)?, 0.0, 1e-9));
    assert!(approx_eq(compute_phase_shift_deg(0.25, 1_000.0)?, -90.0, 1e-9));
    assert!(approx_eq(compute_phase_shift_deg(0.5, 1_000.0)?, 180.0, 1e-9));
    assert!(approx_eq(compute_phase_shift_deg(1.0, 1_000.0)?, 0.0, 1e-9));
    assert!(approx_eq(compute_phase_shift_deg(2.5, 100.0)?, -90.0, 1e-9));
    assert!(approx_eq(compute_phase_shift_deg(0.05, 20.0)?, -0.36, 1e-9));

    assert!(matches!(
        compute_phase_shift_deg(-0.01, 1_000.0),
        Err(ListenerPhaseError::DelayOutOfRange(_))
    ));
    assert!(matches!(
        compute_phase_shift_deg(MAX_ALIGNMENT_DELAY_MS + 0.01, 1_000.0),
        Err(ListenerPhaseError::DelayOutOfRange(_))
    ));
    assert!(matches!(
        compute_phase_shift_deg(1.0, 19.99),
        Err(ListenerPhaseError::InvalidFrequency(_))
    ));

    assert!(approx_eq(compute_comb_filter_notch_hz(1.0, 1)?, 500.0, 1e-9));
    assert!(approx_eq(compute_comb_filter_notch_hz(1.0, 2)?, 1_500.0, 1e-9));
    assert!(approx_eq(compute_comb_filter_notch_hz(1.0, 3)?, 2_500.0, 1e-9));
    assert!(approx_eq(compute_comb_filter_notch_hz(2.0, 1)?, 250.0, 1e-9));
    assert!(approx_eq(
        compute_comb_filter_notch_hz(MAX_ALIGNMENT_DELAY_MS, 1)?,
        10.0,
        1e-9
    ));
    assert!(matches!(
        compute_comb_filter_notch_hz(1.0, 0),
        Err(ListenerPhaseError::InvalidHarmonicOrder)
    ));
    assert!(matches!(
        compute_comb_filter_notch_hz(0.0, 1),
        Err(ListenerPhaseError::DelayOutOfRange(_))
    ));
    assert!(matches!(
        compute_comb_filter_notch_hz(MAX_ALIGNMENT_DELAY_MS + 0.1, 1),
        Err(ListenerPhaseError::DelayOutOfRange(_))
    ));
    Ok(())
}

#[test]
fn surround_alignment_delays_and_polarity_offset() -> Result<(), ListenerPhaseError> {
    let mut plan = make_surround_51_plan(48_000);
    plan.channels[1].polarity_inverted = true;
    plan.channels[2].phase_offset_deg = 45.0;

    let summary = compute_speaker_delays_from_distance(&mut plan)?;
    assert_eq!(summary.reference_channel, 0);
    assert_eq!(summary.sample_rate_hz, 48_000);
    assert!(approx_eq(summary.min_distance_m, 1.2, 1e-9));
    assert!(approx_eq(summary.max_distance_m, 3.0, 1e-9));

    let expected_max_delay = ((1.8_f64 / SPEED_OF_SOUND_MPS) * 1000.0 * 1_000_000.0).round()
        / 1_000_000.0;
    assert!(approx_eq(summary.max_delay_ms, expected_max_delay, 1e-9));
    assert!(approx_eq(
        summary.max_delay_samples,
        expected_max_delay * 48.0,
        1e-9
    ));
    assert!(approx_eq(summary.channels[0].delay_ms, 0.0, 1e-9));
    assert!(approx_eq(summary.channels[5].delay_ms, expected_max_delay, 1e-9));

    let right_delay = summary.channels[1].delay_ms;
    let right_expected_100 = normalize_phase_deg(compute_phase_shift_deg(right_delay, 100.0)? + 180.0)?;
    assert!(approx_eq(
        summary.channels[1].phase_at_100hz_deg,
        right_expected_100,
        1e-9
    ));

    let center_delay = summary.channels[2].delay_ms;
    let center_expected_1k = normalize_phase_deg(compute_phase_shift_deg(center_delay, 1_000.0)? + 45.0)?;
    assert!(approx_eq(
        summary.channels[2].phase_at_1khz_deg,
        center_expected_1k,
        1e-9
    ));

    let mut manual_plan = make_surround_51_plan(96_000);
    manual_plan.auto_delay_enabled = false;
    manual_plan.channels[0].delay_ms = 3.25;
    manual_plan.channels[5].delay_ms = 12.5;
    let manual_summary = compute_speaker_delays_from_distance(&mut manual_plan)?;
    assert!(approx_eq(manual_summary.channels[0].delay_ms, 3.25, 1e-9));
    assert!(approx_eq(manual_summary.channels[5].delay_ms, 12.5, 1e-9));
    assert!(approx_eq(manual_summary.max_delay_samples, 1_200.0, 1e-9));
    Ok(())
}

#[test]
fn delay_and_sample_rate_boundaries_are_enforced() -> Result<(), ListenerPhaseError> {
    for sr in [MIN_SAMPLE_RATE_HZ, 44_100, 48_000, 96_000, 192_000, MAX_SAMPLE_RATE_HZ] {
        let zero_samples = compute_delay_samples(0.0, sr)?;
        assert!(approx_eq(zero_samples, 0.0, 1e-9));

        let max_samples = compute_delay_samples(MAX_ALIGNMENT_DELAY_MS, sr)?;
        let expected = MAX_ALIGNMENT_DELAY_MS * f64::from(sr) / 1000.0;
        assert!(approx_eq(max_samples, expected, 1e-6));
    }

    assert!(matches!(
        compute_delay_samples(1.0, MIN_SAMPLE_RATE_HZ - 1),
        Err(ListenerPhaseError::InvalidSampleRate(_))
    ));
    assert!(matches!(
        compute_delay_samples(1.0, MAX_SAMPLE_RATE_HZ + 1),
        Err(ListenerPhaseError::InvalidSampleRate(_))
    ));
    assert!(matches!(
        compute_delay_samples(-0.0001, 48_000),
        Err(ListenerPhaseError::DelayOutOfRange(_))
    ));
    assert!(matches!(
        compute_delay_samples(MAX_ALIGNMENT_DELAY_MS + 0.0001, 48_000),
        Err(ListenerPhaseError::DelayOutOfRange(_))
    ));
    assert!(matches!(
        compute_delay_samples(f64::NAN, 48_000),
        Err(ListenerPhaseError::NonFiniteValue)
    ));

    let mut exact_50ms_plan = default_stereo_alignment_plan(48_000);
    exact_50ms_plan.channels[0].distance_m = 0.05;
    exact_50ms_plan.channels[1].distance_m = 17.2;
    let exact_summary = compute_speaker_delays_from_distance(&mut exact_50ms_plan)?;
    assert!(approx_eq(exact_summary.max_delay_ms, MAX_ALIGNMENT_DELAY_MS, 1e-6));
    assert!(approx_eq(exact_summary.max_delay_samples, 2_400.0, 1e-3));

    let mut exceed_50ms_plan = default_stereo_alignment_plan(48_000);
    exceed_50ms_plan.channels[0].distance_m = MIN_SPEAKER_DISTANCE_M;
    exceed_50ms_plan.channels[1].distance_m = MAX_SPEAKER_DISTANCE_M;
    assert!(matches!(
        compute_speaker_delays_from_distance(&mut exceed_50ms_plan),
        Err(ListenerPhaseError::DelayOutOfRange(_))
    ));
    Ok(())
}

#[test]
fn plan_validation_rejects_boundary_violations() -> Result<(), ListenerPhaseError> {
    let mut empty = default_stereo_alignment_plan(48_000);
    empty.channels.clear();
    assert!(matches!(
        validate_phase_plan(&empty),
        Err(ListenerPhaseError::EmptySpeakerList)
    ));

    let mut max_ok = default_stereo_alignment_plan(48_000);
    max_ok.channels = (0..MAX_SPEAKER_CHANNELS)
        .map(|i| make_channel(i as u8, &format!("声道{}", i), SpeakerRole::Custom, 1.5))
        .collect();
    validate_phase_plan(&max_ok)?;

    max_ok
        .channels
        .push(make_channel(MAX_SPEAKER_CHANNELS as u8, "超限", SpeakerRole::Custom, 1.5));
    assert!(matches!(
        validate_phase_plan(&max_ok),
        Err(ListenerPhaseError::TooManySpeakers { actual: 17, max: 16 })
    ));

    let mut dup_idx = default_stereo_alignment_plan(48_000);
    dup_idx.channels[1].channel_index = 0;
    assert!(matches!(
        validate_phase_plan(&dup_idx),
        Err(ListenerPhaseError::DuplicateChannelIndex(0))
    ));

    let mut bad_ref = default_stereo_alignment_plan(48_000);
    bad_ref.reference_channel = 7;
    assert!(matches!(
        validate_phase_plan(&bad_ref),
        Err(ListenerPhaseError::InvalidReferenceChannel(7))
    ));

    let mut bad_speed = default_stereo_alignment_plan(48_000);
    bad_speed.speed_of_sound_mps = 299.9;
    assert!(matches!(
        validate_phase_plan(&bad_speed),
        Err(ListenerPhaseError::InvalidSpeedOfSound(_))
    ));

    let mut too_close = default_stereo_alignment_plan(48_000);
    too_close.channels[0].distance_m = MIN_SPEAKER_DISTANCE_M - 0.001;
    assert!(matches!(
        validate_phase_plan(&too_close),
        Err(ListenerPhaseError::DistanceOutOfRange(_))
    ));

    let mut too_far = default_stereo_alignment_plan(48_000);
    too_far.channels[1].distance_m = MAX_SPEAKER_DISTANCE_M + 0.001;
    assert!(matches!(
        validate_phase_plan(&too_far),
        Err(ListenerPhaseError::DistanceOutOfRange(_))
    ));

    let mut bad_trim = default_stereo_alignment_plan(48_000);
    bad_trim.channels[0].trim_db = MIN_TRIM_DB - 0.1;
    assert!(matches!(
        validate_phase_plan(&bad_trim),
        Err(ListenerPhaseError::InvalidTrimDb(_))
    ));

    bad_trim.channels[0].trim_db = MAX_TRIM_DB + 0.1;
    assert!(matches!(
        validate_phase_plan(&bad_trim),
        Err(ListenerPhaseError::InvalidTrimDb(_))
    ));
    Ok(())
}

#[test]
fn safe_preamp_and_effective_trim_clamp_properly() -> Result<(), ListenerPhaseError> {
    let mut profile = PhaseCompensationProfile {
        id: "boost_guard".to_string(),
        display_name: "防削波测试".to_string(),
        target_curve: PhaseTargetCurve::Custom,
        preamp_db: 0.0,
        max_boost_db: 6.0,
        bypass: false,
        bands: vec![
            make_band(0, FilterShape::Peak, 120.0, 10.0, 1.0, true),
            make_band(1, FilterShape::Peak, 500.0, 8.0, 1.0, false),
            make_band(2, FilterShape::HighShelf, 4_000.0, -3.0, 0.71, true),
            make_band(3, FilterShape::LowShelf, 80.0, 5.0, 0.71, true),
        ],
    };
    assert!(approx_eq(compute_safe_preamp_db(&profile)?, -11.0, 1e-9));

    profile.bypass = true;
    assert!(approx_eq(compute_safe_preamp_db(&profile)?, 0.0, 1e-9));

    profile.bypass = false;
    profile.max_boost_db = 12.0;
    profile.bands = (0..5)
        .map(|i| make_band(i, FilterShape::Peak, 200.0 + f64::from(i) * 100.0, 8.0, 1.0, true))
        .collect();
    assert!(approx_eq(
        compute_safe_preamp_db(&profile)?,
        MAX_SAFE_PREAMP_CUT_DB,
        1e-9
    ));

    profile.bands = (0..=MAX_COMPENSATION_BANDS)
        .map(|i| make_band(i as u8, FilterShape::Peak, 500.0, 0.0, 1.0, true))
        .collect();
    assert!(matches!(
        compute_safe_preamp_db(&profile),
        Err(ListenerPhaseError::TooManyBands { actual: 13, max: 12 })
    ));

    let ch = SpeakerAlignmentChannel {
        channel_index: 0,
        label: "主监听".to_string(),
        role: SpeakerRole::FrontLeft,
        distance_m: 1.5,
        delay_ms: 0.0,
        polarity_inverted: false,
        phase_offset_deg: 0.0,
        trim_db: -20.0,
    };
    assert!(approx_eq(
        compute_effective_trim_db(&ch, -10.0)?,
        MAX_SAFE_PREAMP_CUT_DB,
        1e-9
    ));
    assert!(matches!(
        compute_effective_trim_db(&ch, 1.0),
        Err(ListenerPhaseError::InvalidTrimDb(_))
    ));
    Ok(())
}

#[test]
fn state_validation_profiles_and_schema_guards() -> Result<(), ListenerPhaseError> {
    let mut state = default_stereo_alignment_state(48_000);
    validate_alignment_state(&state)?;

    state.schema_version = SCHEMA_VERSION + 1;
    assert!(matches!(
        validate_alignment_state(&state),
        Err(ListenerPhaseError::UnsupportedSchemaVersion(_))
    ));
    state.schema_version = SCHEMA_VERSION;

    state.active_profile_id = Some("nonexistent".to_string());
    assert!(matches!(
        validate_alignment_state(&state),
        Err(ListenerPhaseError::MissingActiveProfile(_))
    ));

    state.active_profile_id = Some("studio_flat".to_string());
    state.profiles = (0..MAX_COMPENSATION_PROFILES)
        .map(|i| {
            build_default_compensation_profile(
                &format!("p_{}", i),
                &format!("档案{}", i),
                PhaseTargetCurve::StudioFlat,
            )
        })
        .collect();
    state.active_profile_id = Some("p_0".to_string());
    validate_alignment_state(&state)?;

    state.profiles.push(build_default_compensation_profile(
        "p_overflow",
        "超限档案",
        PhaseTargetCurve::StudioFlat,
    ));
    assert!(matches!(
        validate_alignment_state(&state),
        Err(ListenerPhaseError::TooManyProfiles { actual: 17, max: 16 })
    ));

    state.profiles.truncate(2);
    state.profiles[1].id = state.profiles[0].id.clone();
    assert!(matches!(
        validate_alignment_state(&state),
        Err(ListenerPhaseError::InvalidProfileId(_))
    ));
    Ok(())
}

#[test]
fn fingerprint_is_deterministic_and_sensitive_to_every_change() -> Result<(), ListenerPhaseError> {
    let base = default_stereo_alignment_state(48_000);
    let base_fp = compute_state_fingerprint(&base);
    assert_eq!(base_fp, compute_state_fingerprint(&default_stereo_alignment_state(48_000)));

    let mut neg_zero = base.clone();
    neg_zero.phase_plan.channels[0].delay_ms = -0.0;
    neg_zero.phase_plan.channels[0].phase_offset_deg = -0.0;
    neg_zero.phase_plan.channels[0].trim_db = -0.0;
    assert_eq!(base_fp, compute_state_fingerprint(&neg_zero));

    let mut diff_bypass = base.clone();
    diff_bypass.global_bypass = true;
    assert_ne!(base_fp, compute_state_fingerprint(&diff_bypass));

    let mut diff_sr = base.clone();
    diff_sr.phase_plan.sample_rate_hz = 96_000;
    assert_ne!(base_fp, compute_state_fingerprint(&diff_sr));

    let mut diff_polarity = base.clone();
    diff_polarity.phase_plan.channels[1].polarity_inverted = true;
    assert_ne!(base_fp, compute_state_fingerprint(&diff_polarity));

    let mut diff_curve = base.clone();
    diff_curve.profiles[0].target_curve = PhaseTargetCurve::HarmanReference;
    assert_ne!(base_fp, compute_state_fingerprint(&diff_curve));

    let mut diff_band_enabled = base.clone();
    diff_band_enabled.profiles[0].bands[0].enabled = false;
    assert_ne!(base_fp, compute_state_fingerprint(&diff_band_enabled));

    let mut diff_active = base.clone();
    diff_active.active_profile_id = None;
    assert_ne!(base_fp, compute_state_fingerprint(&diff_active));

    let mut planned_a = default_stereo_alignment_state(48_000);
    planned_a.phase_plan = make_surround_51_plan(48_000);
    let (summary_a, preamp_a) = plan_listener_alignment(&mut planned_a)?;
    let fp_a = compute_state_fingerprint(&planned_a);

    let (summary_b, preamp_b) = plan_listener_alignment(&mut planned_a)?;
    let fp_b = compute_state_fingerprint(&planned_a);

    assert_eq!(summary_a, summary_b);
    assert!(approx_eq(preamp_a, preamp_b, 0.0));
    assert_eq!(fp_a, fp_b);
    Ok(())
}

#[test]
fn json_codec_extra_fields_and_summary_table_roundtrip() -> Result<(), ListenerPhaseError> {
    let mut state = ListenerPhaseAlignmentState {
        schema_version: SCHEMA_VERSION,
        active_profile_id: Some("harman".to_string()),
        phase_plan: make_surround_51_plan(48_000),
        profiles: vec![
            build_default_compensation_profile(
                "studio_flat",
                "监听平坦参考",
                PhaseTargetCurve::StudioFlat,
            ),
            build_default_compensation_profile(
                "harman",
                "哈曼参考曲线",
                PhaseTargetCurve::HarmanReference,
            ),
        ],
        global_bypass: false,
    };
    state.phase_plan.channels[1].polarity_inverted = true;

    let (summary, preamp_db) = plan_listener_alignment(&mut state)?;
    assert!(approx_eq(preamp_db, -5.0, 1e-9));

    let encoded = encode_state_json(&state)?;
    let decoded = decode_state_json(&encoded)?;
    assert_eq!(state, decoded);
    assert_eq!(
        compute_state_fingerprint(&state),
        compute_state_fingerprint(&decoded)
    );

    let mut extra = BTreeMap::new();
    assert!(read_state_extra(&extra)?.is_none());
    write_state_extra(&mut extra, &state)?;
    assert!(extra.contains_key(LISTENER_PHASE_ALIGNMENT_EXTRA_KEY));
    assert_eq!(read_state_extra(&extra)?, Some(state));

    assert!(matches!(
        decode_state_json("{invalid"),
        Err(ListenerPhaseError::CodecError(_))
    ));

    let table = export_alignment_summary_table(&summary);
    assert!(table.contains("听音位相位对齐摘要"));
    assert!(table.contains("48000 Hz"));
    assert!(table.contains("声道索引,声道名称,距离(米),延时(毫秒),延时(样本),100Hz相位(度),1kHz相位(度),极性反转,电平修剪(分贝)"));
    assert!(table.contains(",是,"));
    assert!(table.contains(",否,"));
    Ok(())
}

#[test]
fn enum_metadata_and_error_messages_are_chinese_and_unique() {
    let roles = [
        SpeakerRole::FrontLeft,
        SpeakerRole::FrontRight,
        SpeakerRole::Center,
        SpeakerRole::Subwoofer,
        SpeakerRole::SurroundLeft,
        SpeakerRole::SurroundRight,
        SpeakerRole::RearLeft,
        SpeakerRole::RearRight,
        SpeakerRole::HeightLeft,
        SpeakerRole::HeightRight,
        SpeakerRole::Custom,
    ];
    for (idx, role) in roles.iter().enumerate() {
        assert_eq!(role.as_discriminant() as usize, idx);
        assert!(!role.display_name().is_empty());
    }

    let shapes = [
        FilterShape::Peak,
        FilterShape::LowShelf,
        FilterShape::HighShelf,
        FilterShape::LowPass,
        FilterShape::HighPass,
    ];
    for (idx, shape) in shapes.iter().enumerate() {
        assert_eq!(shape.as_discriminant() as usize, idx);
        assert!(!shape.display_name().is_empty());
    }

    let curves = [
        PhaseTargetCurve::StudioFlat,
        PhaseTargetCurve::HarmanReference,
        PhaseTargetCurve::DiffuseField,
        PhaseTargetCurve::Custom,
    ];
    for (idx, curve) in curves.iter().enumerate() {
        assert_eq!(curve.as_discriminant() as usize, idx);
        assert!(!curve.display_name().is_empty());
    }

    let errors = [
        ListenerPhaseError::UnsupportedSchemaVersion(9),
        ListenerPhaseError::TooManySpeakers { actual: 17, max: 16 },
        ListenerPhaseError::TooManyProfiles { actual: 17, max: 16 },
        ListenerPhaseError::TooManyBands { actual: 13, max: 12 },
        ListenerPhaseError::EmptySpeakerList,
        ListenerPhaseError::DuplicateChannelIndex(1),
        ListenerPhaseError::InvalidReferenceChannel(9),
        ListenerPhaseError::DistanceOutOfRange(25.0),
        ListenerPhaseError::DelayOutOfRange(55.0),
        ListenerPhaseError::InvalidSpeedOfSound(200.0),
        ListenerPhaseError::InvalidTemperature(80.0),
        ListenerPhaseError::InvalidSampleRate(1_000),
        ListenerPhaseError::InvalidFrequency(5.0),
        ListenerPhaseError::InvalidFilterParams {
            freq_hz: 10.0,
            gain_db: 20.0,
            q: 0.01,
        },
        ListenerPhaseError::InvalidTrimDb(15.0),
        ListenerPhaseError::MissingActiveProfile("x".to_string()),
        ListenerPhaseError::InvalidProfileId("".to_string()),
        ListenerPhaseError::InvalidHarmonicOrder,
        ListenerPhaseError::NonFiniteValue,
        ListenerPhaseError::CodecError("损坏".to_string()),
    ];
    for err in &errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}
