use crate::podcast_denoise_profile_model::{
    DENOISE_PROFILE_EXTRA_FIELD_KEY, DENOISE_PROFILE_SCHEMA_VERSION, DeliveryTargetSpec,
    DenoiseProfileError, MAX_NOISE_BANDS, MAX_REDUCTION_DB, MAX_SPEAKER_PROFILES, MIN_REDUCTION_DB,
    NoiseBandPoint, PodcastDeliveryPreset, PodcastDenoiseProfileSet, SpeakerNoiseProfile,
};

fn sample_band(center_hz: f32, max_reduction_db: f32) -> NoiseBandPoint {
    NoiseBandPoint {
        center_hz,
        noise_floor_db: -58.0,
        max_reduction_db,
        smoothing_ms: 45.0,
    }
}

fn sample_profile(speaker_id: &str, display_name: &str) -> SpeakerNoiseProfile {
    SpeakerNoiseProfile {
        speaker_id: speaker_id.to_owned(),
        display_name: display_name.to_owned(),
        sample_rate_hz: 48_000,
        capture_duration_ms: 2_500,
        global_strength: 1.0,
        residual_floor_db: -72.0,
        bands: vec![
            sample_band(80.0, 6.0),
            sample_band(400.0, 12.0),
            sample_band(2_000.0, 18.0),
            sample_band(8_000.0, 24.0),
        ],
    }
}

#[test]
fn delivery_preset_specs_cover_all_five_variants() {
    let apple = DeliveryTargetSpec::from_preset(PodcastDeliveryPreset::ApplePodcasts);
    assert_eq!(apple.preset, PodcastDeliveryPreset::ApplePodcasts);
    assert!((apple.target_integrated_lufs - (-16.0)).abs() < 1.0e-5);
    assert!(apple.mono_compatible);

    let spotify = DeliveryTargetSpec::from_preset(PodcastDeliveryPreset::Spotify);
    assert_eq!(spotify.preset, PodcastDeliveryPreset::Spotify);
    assert!((spotify.target_integrated_lufs - (-14.0)).abs() < 1.0e-5);

    let youtube = DeliveryTargetSpec::from_preset(PodcastDeliveryPreset::YouTubeVoice);
    assert_eq!(youtube.preset, PodcastDeliveryPreset::YouTubeVoice);
    assert!((youtube.target_integrated_lufs - (-14.0)).abs() < 1.0e-5);

    let broadcast = DeliveryTargetSpec::from_preset(PodcastDeliveryPreset::BroadcastStereo);
    assert_eq!(broadcast.preset, PodcastDeliveryPreset::BroadcastStereo);
    assert!((broadcast.target_integrated_lufs - (-23.0)).abs() < 1.0e-5);

    let custom = DeliveryTargetSpec::from_preset(PodcastDeliveryPreset::Custom);
    assert_eq!(custom.preset, PodcastDeliveryPreset::Custom);
    assert!(!custom.mono_compatible);
}

#[test]
fn new_profile_set_rejects_empty_title() {
    assert_eq!(
        PodcastDenoiseProfileSet::new("   ", PodcastDeliveryPreset::ApplePodcasts),
        Err(DenoiseProfileError::EmptyName)
    );
    assert_eq!(
        DENOISE_PROFILE_EXTRA_FIELD_KEY,
        "podcast_denoise_profile_model_v1"
    );
    assert_eq!(DENOISE_PROFILE_SCHEMA_VERSION, 1);
}

#[test]
fn canonical_json_roundtrip_and_digest_are_deterministic() -> Result<(), DenoiseProfileError> {
    let mut set =
        PodcastDenoiseProfileSet::new("技术播客第十二期", PodcastDeliveryPreset::Spotify)?;
    set.upsert_profile(sample_profile("host", "主持人"))?;
    set.upsert_profile(sample_profile("guest", "嘉宾"))?;
    set.chapter_titles.push((120_000, "话题一".to_owned()));
    set.chapter_titles.push((0, "开场".to_owned()));

    let json = set.to_canonical_json()?;
    let decoded = PodcastDenoiseProfileSet::from_canonical_json(&json)?;
    assert_eq!(decoded.schema_version, DENOISE_PROFILE_SCHEMA_VERSION);
    assert_eq!(decoded.profiles.len(), 2);

    let digest_a = set.fnv1a_64_digest()?;
    let digest_b = decoded.fnv1a_64_digest()?;
    assert_eq!(digest_a, digest_b);
    assert_ne!(digest_a, 0);
    Ok(())
}

#[test]
fn chapter_title_order_yields_identical_digest() -> Result<(), DenoiseProfileError> {
    let mut first =
        PodcastDenoiseProfileSet::new("对谈节目", PodcastDeliveryPreset::ApplePodcasts)?;
    first.upsert_profile(sample_profile("spk_a", "主讲"))?;
    first.chapter_titles.push((30_000, "第二节".to_owned()));
    first.chapter_titles.push((10_000, "第一节".to_owned()));

    let mut second =
        PodcastDenoiseProfileSet::new("对谈节目", PodcastDeliveryPreset::ApplePodcasts)?;
    second.upsert_profile(sample_profile("spk_a", "主讲"))?;
    second.chapter_titles.push((10_000, "第一节".to_owned()));
    second.chapter_titles.push((30_000, "第二节".to_owned()));

    assert_eq!(first.to_canonical_json()?, second.to_canonical_json()?);
    assert_eq!(first.fnv1a_64_digest()?, second.fnv1a_64_digest()?);
    Ok(())
}

#[test]
fn upsert_update_and_remove_profile_work() -> Result<(), DenoiseProfileError> {
    let mut set = PodcastDenoiseProfileSet::new("访谈录", PodcastDeliveryPreset::YouTubeVoice)?;
    set.upsert_profile(sample_profile("host", "甲"))?;
    assert_eq!(set.profiles.len(), 1);

    let mut updated = sample_profile("host", "乙");
    updated.sample_rate_hz = 96_000;
    set.upsert_profile(updated)?;
    assert_eq!(set.profiles.len(), 1);
    assert!(set.remove_profile("host"));
    assert!(!set.remove_profile("host"));
    assert!(set.profiles.is_empty());
    Ok(())
}

#[test]
fn rejects_too_many_speaker_profiles() -> Result<(), DenoiseProfileError> {
    let mut set =
        PodcastDenoiseProfileSet::new("圆桌会议", PodcastDeliveryPreset::BroadcastStereo)?;
    for idx in 0..MAX_SPEAKER_PROFILES {
        let id = format!("speaker_{idx:02}");
        let name = format!("说话人{idx}");
        set.upsert_profile(sample_profile(&id, &name))?;
    }
    let extra = sample_profile("speaker_overflow", "溢出说话人");
    assert_eq!(
        set.upsert_profile(extra),
        Err(DenoiseProfileError::TooManyProfiles {
            count: MAX_SPEAKER_PROFILES + 1,
            max: MAX_SPEAKER_PROFILES,
        })
    );
    Ok(())
}

#[test]
fn rejects_empty_and_oversized_band_counts() {
    let mut empty = sample_profile("host", "主持人");
    empty.bands.clear();
    assert_eq!(
        empty.validate(),
        Err(DenoiseProfileError::InvalidBandCount {
            count: 0,
            max: MAX_NOISE_BANDS,
        })
    );

    let mut oversized = sample_profile("host", "主持人");
    oversized.bands = (1..=(MAX_NOISE_BANDS + 1))
        .map(|idx| sample_band((idx * 100) as f32, 6.0))
        .collect();
    assert_eq!(
        oversized.validate(),
        Err(DenoiseProfileError::InvalidBandCount {
            count: MAX_NOISE_BANDS + 1,
            max: MAX_NOISE_BANDS,
        })
    );
}

#[test]
fn rejects_non_positive_and_non_increasing_frequencies() {
    let mut zero_freq = sample_profile("host", "主持人");
    zero_freq.bands[0].center_hz = 0.0;
    assert_eq!(
        zero_freq.validate(),
        Err(DenoiseProfileError::InvalidBandFrequency { freq_hz: 0.0 })
    );

    let mut dup_freq = sample_profile("host", "主持人");
    dup_freq.bands[1].center_hz = dup_freq.bands[0].center_hz;
    assert_eq!(
        dup_freq.validate(),
        Err(DenoiseProfileError::InvalidBandFrequency {
            freq_hz: dup_freq.bands[0].center_hz,
        })
    );

    let mut descending = sample_profile("host", "主持人");
    descending.bands[2].center_hz = 300.0;
    assert_eq!(
        descending.validate(),
        Err(DenoiseProfileError::InvalidBandFrequency { freq_hz: 300.0 })
    );
}

#[test]
fn rejects_out_of_range_and_non_finite_reduction_db() {
    let mut negative = sample_profile("host", "主持人");
    negative.bands[0].max_reduction_db = -0.5;
    assert_eq!(
        negative.validate(),
        Err(DenoiseProfileError::InvalidReductionDb { reduction_db: -0.5 })
    );

    let mut over_max = sample_profile("host", "主持人");
    over_max.bands[1].max_reduction_db = MAX_REDUCTION_DB + 1.0;
    assert_eq!(
        over_max.validate(),
        Err(DenoiseProfileError::InvalidReductionDb {
            reduction_db: MAX_REDUCTION_DB + 1.0,
        })
    );

    let mut nan_val = sample_profile("host", "主持人");
    nan_val.bands[0].max_reduction_db = f32::NAN;
    assert!(matches!(
        nan_val.validate(),
        Err(DenoiseProfileError::InvalidReductionDb { .. })
    ));
}

#[test]
fn rejects_unsupported_sample_rate() {
    let mut profile = sample_profile("host", "主持人");
    profile.sample_rate_hz = 22_050;
    assert_eq!(
        profile.validate(),
        Err(DenoiseProfileError::UnsupportedSampleRate {
            sample_rate_hz: 22_050,
        })
    );
}

#[test]
fn rejects_unsupported_schema_version() -> Result<(), DenoiseProfileError> {
    let mut set = PodcastDenoiseProfileSet::new("测试", PodcastDeliveryPreset::Custom)?;
    set.schema_version = 99;
    assert_eq!(
        set.validate(),
        Err(DenoiseProfileError::UnsupportedSchemaVersion {
            expected: DENOISE_PROFILE_SCHEMA_VERSION,
            actual: 99,
        })
    );
    Ok(())
}

#[test]
fn rejects_malformed_json_with_codec_failure() {
    let result = PodcastDenoiseProfileSet::from_canonical_json("{not-valid-json");
    assert!(matches!(
        result,
        Err(DenoiseProfileError::CodecFailure { .. })
    ));
}

#[test]
fn rejects_empty_speaker_or_display_name() {
    let empty_id = sample_profile("  ", "主持人");
    assert_eq!(empty_id.validate(), Err(DenoiseProfileError::EmptyName));

    let empty_name = sample_profile("host", "");
    assert_eq!(empty_name.validate(), Err(DenoiseProfileError::EmptyName));
}

#[test]
fn interpolate_reduction_db_is_monotonic_and_bounded() {
    let profile = sample_profile("host", "主持人");
    let freqs = [
        40.0_f32, 80.0, 200.0, 400.0, 1_000.0, 2_000.0, 5_000.0, 8_000.0, 16_000.0,
    ];
    let mut prev = MIN_REDUCTION_DB;
    for freq in freqs {
        let value = profile.interpolate_reduction_db(freq);
        assert!((MIN_REDUCTION_DB..=MAX_REDUCTION_DB).contains(&value));
        assert!(value >= prev);
        prev = value;
    }
    assert!((profile.interpolate_reduction_db(80.0) - 6.0).abs() < 1.0e-4);
    assert!((profile.interpolate_reduction_db(8_000.0) - 24.0).abs() < 1.0e-4);
}

#[test]
fn interpolate_reduction_db_scales_by_strength_and_handles_invalid_inputs() {
    let mut profile = sample_profile("host", "主持人");
    profile.global_strength = 0.5;
    assert!((profile.interpolate_reduction_db(80.0) - 3.0).abs() < 1.0e-4);
    assert!((profile.interpolate_reduction_db(8_000.0) - 12.0).abs() < 1.0e-4);
    assert!((profile.interpolate_reduction_db(0.0) - 0.0).abs() < 1.0e-6);
    assert!((profile.interpolate_reduction_db(f32::NAN) - 0.0).abs() < 1.0e-6);

    profile.global_strength = 2.0;
    assert!((profile.interpolate_reduction_db(8_000.0) - 24.0).abs() < 1.0e-4);
    profile.bands.clear();
    assert!((profile.interpolate_reduction_db(1_000.0) - 0.0).abs() < 1.0e-6);
}
