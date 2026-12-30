#[path = "../src/podcast_denoise_profile_model/mod.rs"]
mod podcast_denoise_profile_model;

use podcast_denoise_profile_model::{
    DENOISE_PROFILE_EXTRA_FIELD_KEY, DENOISE_PROFILE_SCHEMA_VERSION, DeliveryTargetSpec,
    DenoiseProfileError, MAX_CHAPTER_MARKERS, MAX_NOISE_BANDS, MAX_REDUCTION_DB,
    MAX_SPEAKER_PROFILES, MIN_REDUCTION_DB, NoiseBandPoint, PodcastDeliveryPreset,
    PodcastDenoiseProfileSet, SpeakerNoiseProfile,
};

const REF_FNV1A_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const REF_FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;

fn ref_fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = REF_FNV1A_OFFSET;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(REF_FNV1A_PRIME);
    }
    hash
}

fn make_band(center_hz: f32, max_reduction_db: f32) -> NoiseBandPoint {
    NoiseBandPoint {
        center_hz,
        noise_floor_db: -60.0,
        max_reduction_db,
        smoothing_ms: 40.0,
    }
}

fn make_profile(speaker_id: &str, display_name: &str) -> SpeakerNoiseProfile {
    SpeakerNoiseProfile {
        speaker_id: speaker_id.to_owned(),
        display_name: display_name.to_owned(),
        sample_rate_hz: 48_000,
        capture_duration_ms: 3_000,
        global_strength: 1.0,
        residual_floor_db: -74.0,
        bands: vec![
            make_band(100.0, 4.0),
            make_band(500.0, 10.0),
            make_band(2_500.0, 18.0),
            make_band(10_000.0, 26.0),
        ],
    }
}

fn has_han_char(text: &str) -> bool {
    text.chars()
        .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
}

#[test]
fn constants_and_extra_field_key_contract() {
    assert_eq!(DENOISE_PROFILE_SCHEMA_VERSION, 1);
    assert_eq!(
        DENOISE_PROFILE_EXTRA_FIELD_KEY,
        "podcast_denoise_profile_model_v1"
    );
    assert_eq!(MAX_NOISE_BANDS, 32);
    assert_eq!(MAX_SPEAKER_PROFILES, 16);
    assert_eq!(MAX_CHAPTER_MARKERS, 256);
    assert!((MIN_REDUCTION_DB - 0.0).abs() < 1.0e-6);
    assert!((MAX_REDUCTION_DB - 36.0).abs() < 1.0e-6);
}

#[test]
fn all_delivery_presets_match_spec_and_ordering() {
    let presets = [
        (PodcastDeliveryPreset::ApplePodcasts, -16.0, -1.0, 7.0, true),
        (PodcastDeliveryPreset::Spotify, -14.0, -1.0, 8.0, true),
        (PodcastDeliveryPreset::YouTubeVoice, -14.0, -1.0, 9.0, true),
        (
            PodcastDeliveryPreset::BroadcastStereo,
            -23.0,
            -1.0,
            5.0,
            true,
        ),
        (PodcastDeliveryPreset::Custom, -16.0, -1.0, 7.0, false),
    ];

    for (preset, lufs, peak, lra, mono) in presets {
        let spec = DeliveryTargetSpec::from_preset(preset);
        assert_eq!(spec.preset, preset);
        assert!((spec.target_integrated_lufs - lufs).abs() < 1.0e-5);
        assert!((spec.max_true_peak_dbtp - peak).abs() < 1.0e-5);
        assert!((spec.max_lra_lu - lra).abs() < 1.0e-5);
        assert_eq!(spec.mono_compatible, mono);
    }

    assert!(PodcastDeliveryPreset::ApplePodcasts < PodcastDeliveryPreset::Spotify);
    assert!(PodcastDeliveryPreset::Spotify < PodcastDeliveryPreset::YouTubeVoice);
    assert!(PodcastDeliveryPreset::YouTubeVoice < PodcastDeliveryPreset::BroadcastStereo);
    assert!(PodcastDeliveryPreset::BroadcastStereo < PodcastDeliveryPreset::Custom);
}

#[test]
fn supported_sample_rates_and_unsupported_rates() {
    let supported = [44_100, 48_000, 88_200, 96_000, 176_400, 192_000];
    for rate in supported {
        let mut profile = make_profile("host", "主持人");
        profile.sample_rate_hz = rate;
        assert_eq!(profile.validate(), Ok(()));
    }

    let unsupported = [0, 8_000, 16_000, 22_050, 32_000, 47_999, 384_000];
    for rate in unsupported {
        let mut profile = make_profile("host", "主持人");
        profile.sample_rate_hz = rate;
        assert_eq!(
            profile.validate(),
            Err(DenoiseProfileError::UnsupportedSampleRate {
                sample_rate_hz: rate,
            })
        );
    }
}

#[test]
fn band_count_boundary_one_and_max_and_overflow() {
    let mut single = make_profile("host", "主持人");
    single.bands = vec![make_band(1_000.0, 12.0)];
    assert_eq!(single.validate(), Ok(()));

    let mut exact_max = make_profile("host", "主持人");
    exact_max.bands = (1..=MAX_NOISE_BANDS)
        .map(|idx| make_band((idx * 250) as f32, 8.0))
        .collect();
    assert_eq!(exact_max.validate(), Ok(()));

    let mut empty = make_profile("host", "主持人");
    empty.bands.clear();
    assert_eq!(
        empty.validate(),
        Err(DenoiseProfileError::InvalidBandCount {
            count: 0,
            max: MAX_NOISE_BANDS,
        })
    );

    let mut overflow = make_profile("host", "主持人");
    overflow.bands = (1..=(MAX_NOISE_BANDS + 1))
        .map(|idx| make_band((idx * 250) as f32, 8.0))
        .collect();
    assert_eq!(
        overflow.validate(),
        Err(DenoiseProfileError::InvalidBandCount {
            count: MAX_NOISE_BANDS + 1,
            max: MAX_NOISE_BANDS,
        })
    );
}

#[test]
fn band_frequency_validation_edges() {
    let bad_first = [-100.0_f32, 0.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY];
    for freq in bad_first {
        let mut profile = make_profile("host", "主持人");
        profile.bands[0].center_hz = freq;
        assert!(matches!(
            profile.validate(),
            Err(DenoiseProfileError::InvalidBandFrequency { .. })
        ));
    }

    let mut duplicate = make_profile("host", "主持人");
    duplicate.bands[2].center_hz = duplicate.bands[1].center_hz;
    assert_eq!(
        duplicate.validate(),
        Err(DenoiseProfileError::InvalidBandFrequency {
            freq_hz: duplicate.bands[1].center_hz,
        })
    );

    let mut descending = make_profile("host", "主持人");
    descending.bands[3].center_hz = 2_000.0;
    assert_eq!(
        descending.validate(),
        Err(DenoiseProfileError::InvalidBandFrequency { freq_hz: 2_000.0 })
    );
}

#[test]
fn reduction_db_boundary_and_invalid_values() {
    let mut bounds = make_profile("host", "主持人");
    bounds.bands[0].max_reduction_db = MIN_REDUCTION_DB;
    bounds.bands[3].max_reduction_db = MAX_REDUCTION_DB;
    assert_eq!(bounds.validate(), Ok(()));

    let bad_values = [
        -0.001_f32,
        MAX_REDUCTION_DB + 0.001,
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
    ];
    for value in bad_values {
        let mut profile = make_profile("host", "主持人");
        profile.bands[1].max_reduction_db = value;
        assert!(matches!(
            profile.validate(),
            Err(DenoiseProfileError::InvalidReductionDb { .. })
        ));
    }
}

#[test]
fn profile_set_capacity_update_at_limit_and_removal() -> Result<(), DenoiseProfileError> {
    let mut set = PodcastDenoiseProfileSet::new("多轨圆桌", PodcastDeliveryPreset::Spotify)?;
    for idx in 0..MAX_SPEAKER_PROFILES {
        let id = format!("spk_{idx:02}");
        let name = format!("嘉宾{idx}");
        set.upsert_profile(make_profile(&id, &name))?;
    }
    assert_eq!(set.profiles.len(), MAX_SPEAKER_PROFILES);

    let mut updated = make_profile("spk_00", "主讲更新");
    updated.sample_rate_hz = 192_000;
    set.upsert_profile(updated)?;
    assert_eq!(set.profiles.len(), MAX_SPEAKER_PROFILES);

    let overflow = make_profile("spk_extra", "额外嘉宾");
    assert_eq!(
        set.upsert_profile(overflow),
        Err(DenoiseProfileError::TooManyProfiles {
            count: MAX_SPEAKER_PROFILES + 1,
            max: MAX_SPEAKER_PROFILES,
        })
    );

    assert!(set.remove_profile("spk_00"));
    assert!(!set.remove_profile("spk_00"));
    set.upsert_profile(make_profile("spk_extra", "额外嘉宾"))?;
    assert_eq!(set.profiles.len(), MAX_SPEAKER_PROFILES);
    Ok(())
}

#[test]
fn profile_set_validate_catches_direct_mutation_errors() -> Result<(), DenoiseProfileError> {
    let mut bad_schema =
        PodcastDenoiseProfileSet::new("版本测试", PodcastDeliveryPreset::ApplePodcasts)?;
    bad_schema.schema_version = 2;
    assert_eq!(
        bad_schema.to_canonical_json(),
        Err(DenoiseProfileError::UnsupportedSchemaVersion {
            expected: DENOISE_PROFILE_SCHEMA_VERSION,
            actual: 2,
        })
    );
    assert_eq!(
        bad_schema.fnv1a_64_digest(),
        Err(DenoiseProfileError::UnsupportedSchemaVersion {
            expected: DENOISE_PROFILE_SCHEMA_VERSION,
            actual: 2,
        })
    );

    let mut bad_title = PodcastDenoiseProfileSet::new("正常标题", PodcastDeliveryPreset::Custom)?;
    bad_title.project_title = "   \t  ".to_owned();
    assert_eq!(bad_title.validate(), Err(DenoiseProfileError::EmptyName));

    let mut bad_key =
        PodcastDenoiseProfileSet::new("键名测试", PodcastDeliveryPreset::YouTubeVoice)?;
    bad_key
        .profiles
        .insert("  ".to_owned(), make_profile("host", "主持人"));
    assert_eq!(bad_key.validate(), Err(DenoiseProfileError::EmptyName));

    let mut too_many =
        PodcastDenoiseProfileSet::new("超限测试", PodcastDeliveryPreset::BroadcastStereo)?;
    for idx in 0..=MAX_SPEAKER_PROFILES {
        let id = format!("id_{idx:02}");
        too_many
            .profiles
            .insert(id.clone(), make_profile(&id, "说话人"));
    }
    assert_eq!(
        too_many.validate(),
        Err(DenoiseProfileError::TooManyProfiles {
            count: MAX_SPEAKER_PROFILES + 1,
            max: MAX_SPEAKER_PROFILES,
        })
    );
    Ok(())
}

#[test]
fn canonical_json_key_ordering_and_chapter_sorting_without_mutating_source()
-> Result<(), DenoiseProfileError> {
    let mut first = PodcastDenoiseProfileSet::new("播客规范测试", PodcastDeliveryPreset::Spotify)?;
    first.upsert_profile(make_profile("guest_b", "嘉宾乙"))?;
    first.upsert_profile(make_profile("host_a", "主持人甲"))?;
    first.chapter_titles.push((90_000, "尾声".to_owned()));
    first.chapter_titles.push((30_000, "乙段".to_owned()));
    first.chapter_titles.push((30_000, "甲段".to_owned()));
    first.chapter_titles.push((0, "开场".to_owned()));

    let original_order = first.chapter_titles.clone();
    let json_first = first.to_canonical_json()?;
    assert_eq!(first.chapter_titles, original_order);

    let mut second =
        PodcastDenoiseProfileSet::new("播客规范测试", PodcastDeliveryPreset::Spotify)?;
    second.upsert_profile(make_profile("host_a", "主持人甲"))?;
    second.upsert_profile(make_profile("guest_b", "嘉宾乙"))?;
    second.chapter_titles.push((0, "开场".to_owned()));
    second.chapter_titles.push((30_000, "甲段".to_owned()));
    second.chapter_titles.push((30_000, "乙段".to_owned()));
    second.chapter_titles.push((90_000, "尾声".to_owned()));

    let json_second = second.to_canonical_json()?;
    assert_eq!(json_first, json_second);

    let pos_schema = json_first.find("\"schema_version\"");
    let pos_title = json_first.find("\"project_title\"");
    let pos_target = json_first.find("\"delivery_target\"");
    let pos_profiles = json_first.find("\"profiles\"");
    let pos_chapters = json_first.find("\"chapter_titles\"");
    assert!(pos_schema.is_some());
    assert!(pos_schema < pos_title);
    assert!(pos_title < pos_target);
    assert!(pos_target < pos_profiles);
    assert!(pos_profiles < pos_chapters);

    let pos_guest = json_first.find("\"guest_b\"");
    let pos_host = json_first.find("\"host_a\"");
    assert!(pos_guest.is_some());
    assert!(pos_guest < pos_host);

    let pos_open = json_first.find("开场");
    let pos_first_30 = json_first.find("甲段");
    let pos_second_30 = json_first.find("乙段");
    let pos_end = json_first.find("尾声");
    assert!(pos_open.is_some());
    assert!(pos_open < pos_first_30);
    assert!(pos_first_30 < pos_second_30);
    assert!(pos_second_30 < pos_end);
    Ok(())
}

#[test]
fn fnv1a_64_digest_matches_reference_and_avalanche() -> Result<(), DenoiseProfileError> {
    let mut set = PodcastDenoiseProfileSet::new("指纹校验", PodcastDeliveryPreset::ApplePodcasts)?;
    set.upsert_profile(make_profile("host", "主持人"))?;
    set.chapter_titles.push((5_000, "序章".to_owned()));

    let canonical = set.to_canonical_json()?;
    let digest = set.fnv1a_64_digest()?;
    assert_eq!(digest, ref_fnv1a_64(canonical.as_bytes()));

    let decoded = PodcastDenoiseProfileSet::from_canonical_json(&canonical)?;
    assert_eq!(decoded.fnv1a_64_digest()?, digest);

    let mut changed_title = set.clone();
    changed_title.project_title = "指纹校验二".to_owned();
    assert_ne!(changed_title.fnv1a_64_digest()?, digest);

    let mut changed_preset = set.clone();
    changed_preset.delivery_target =
        DeliveryTargetSpec::from_preset(PodcastDeliveryPreset::Spotify);
    assert_ne!(changed_preset.fnv1a_64_digest()?, digest);

    let mut changed_chapter = set.clone();
    changed_chapter.chapter_titles.push((10_000, "正片".to_owned()));
    assert_ne!(changed_chapter.fnv1a_64_digest()?, digest);
    Ok(())
}

#[test]
fn from_canonical_json_rejects_malformed_and_invalid_semantic_payloads()
-> Result<(), DenoiseProfileError> {
    let malformed = ["", "{", "[]", "{\"schema_version\":1}"];
    for input in malformed {
        assert!(matches!(
            PodcastDenoiseProfileSet::from_canonical_json(input),
            Err(DenoiseProfileError::CodecFailure { .. })
        ));
    }

    let mut set = PodcastDenoiseProfileSet::new("语义验证", PodcastDeliveryPreset::Custom)?;
    set.upsert_profile(make_profile("host", "主持人"))?;
    let valid_json = set.to_canonical_json()?;

    let bad_version = valid_json.replace("\"schema_version\":1", "\"schema_version\":7");
    assert_eq!(
        PodcastDenoiseProfileSet::from_canonical_json(&bad_version),
        Err(DenoiseProfileError::UnsupportedSchemaVersion {
            expected: DENOISE_PROFILE_SCHEMA_VERSION,
            actual: 7,
        })
    );

    let bad_title = valid_json.replace("\"语义验证\"", "\"  \"");
    assert_eq!(
        PodcastDenoiseProfileSet::from_canonical_json(&bad_title),
        Err(DenoiseProfileError::EmptyName)
    );

    let bad_rate = valid_json.replace("48000", "22050");
    assert_eq!(
        PodcastDenoiseProfileSet::from_canonical_json(&bad_rate),
        Err(DenoiseProfileError::UnsupportedSampleRate {
            sample_rate_hz: 22_050,
        })
    );

    let bad_reduction =
        valid_json.replace("\"max_reduction_db\":10.0", "\"max_reduction_db\":40.0");
    assert_eq!(
        PodcastDenoiseProfileSet::from_canonical_json(&bad_reduction),
        Err(DenoiseProfileError::InvalidReductionDb { reduction_db: 40.0 })
    );
    Ok(())
}

#[test]
fn interpolate_reduction_db_log_midpoint_clamping_and_strength_edges() {
    let mut single = make_profile("solo", "独白");
    single.bands = vec![make_band(1_000.0, 14.0)];
    assert!((single.interpolate_reduction_db(50.0) - 14.0).abs() < 1.0e-4);
    assert!((single.interpolate_reduction_db(16_000.0) - 14.0).abs() < 1.0e-4);

    let mut two_band = make_profile("pair", "双频段");
    two_band.bands = vec![make_band(100.0, 6.0), make_band(10_000.0, 26.0)];
    assert!((two_band.interpolate_reduction_db(20.0) - 6.0).abs() < 1.0e-4);
    assert!((two_band.interpolate_reduction_db(1_000.0) - 16.0).abs() < 1.0e-4);
    assert!((two_band.interpolate_reduction_db(20_000.0) - 26.0).abs() < 1.0e-4);

    two_band.global_strength = 0.0;
    assert!((two_band.interpolate_reduction_db(1_000.0) - 0.0).abs() < 1.0e-6);

    two_band.global_strength = 0.25;
    assert!((two_band.interpolate_reduction_db(1_000.0) - 4.0).abs() < 1.0e-4);

    two_band.global_strength = -0.5;
    assert!((two_band.interpolate_reduction_db(1_000.0) - 0.0).abs() < 1.0e-6);

    two_band.global_strength = 1.5;
    assert!((two_band.interpolate_reduction_db(1_000.0) - 16.0).abs() < 1.0e-4);

    two_band.global_strength = f32::NAN;
    assert!((two_band.interpolate_reduction_db(1_000.0) - 0.0).abs() < 1.0e-6);

    two_band.global_strength = f32::INFINITY;
    assert!((two_band.interpolate_reduction_db(1_000.0) - 0.0).abs() < 1.0e-6);

    two_band.global_strength = 1.0;
    for bad_freq in [-10.0_f32, 0.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert!((two_band.interpolate_reduction_db(bad_freq) - 0.0).abs() < 1.0e-6);
    }
}

#[test]
fn error_display_messages_are_exact_simplified_chinese() {
    let cases = [
        (DenoiseProfileError::EmptyName, "降噪档案名称不能为空"),
        (
            DenoiseProfileError::TooManyProfiles { count: 17, max: 16 },
            "说话人档案数量超出上限：17 > 16",
        ),
        (
            DenoiseProfileError::InvalidBandCount { count: 0, max: 32 },
            "频段数量超出范围：0（允许 1..=32）",
        ),
        (
            DenoiseProfileError::InvalidBandFrequency { freq_hz: 0.0 },
            "频段中心频率必须严格递增且大于 0：0",
        ),
        (
            DenoiseProfileError::InvalidReductionDb { reduction_db: 40.0 },
            "抑制量超出允许范围（0.0..=36.0 dB）：40",
        ),
        (
            DenoiseProfileError::UnsupportedSampleRate {
                sample_rate_hz: 22_050,
            },
            "采样率不受支持：22050",
        ),
        (
            DenoiseProfileError::UnsupportedSchemaVersion {
                expected: 1,
                actual: 9,
            },
            "档案版本不兼容：期望 1，实际 9",
        ),
        (
            DenoiseProfileError::CodecFailure {
                detail: "语法错误".to_owned(),
            },
            "JSON 序列化或反序列化失败：语法错误",
        ),
    ];

    for (error, target_text) in cases {
        let rendered = error.to_string();
        assert_eq!(rendered, target_text);
        assert!(has_han_char(&rendered));
    }
}
