use std::collections::{BTreeMap, BTreeSet};

use crate::model::Project;
use crate::patch::NonEmptyString;
use crate::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

use super::{
    BuiltinTuningPresetId, PitchInterval, ReferencePitchPreset, TUNING_SYSTEM_EXTENSION_KEY,
    TUNING_SYSTEM_SCHEMA_VERSION, TuningCategory, TuningError, TuningKeyboardMap,
    TuningScaleDefinition, TuningSystemState, TuningTable128, builtin_tuning_preset,
    builtin_tuning_presets, load_from_project, save_to_project,
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn make_test_project() -> Result<Project, Box<dyn std::error::Error>> {
    let name = NonEmptyString::new("调律测试工程")?;
    let timebase = Timebase::new(
        BpmMilli::new(120_000)?,
        TimeSignature::new(4, BeatUnit::Quarter)?,
    );
    Ok(Project::new(name, timebase))
}

#[test]
fn builtin_presets_count_uniqueness_validation_and_monotonic_tables() -> TestResult {
    let presets = builtin_tuning_presets();
    assert_eq!(presets.len(), 24);

    let mut seen_ids = BTreeSet::new();
    let kbm = TuningKeyboardMap::linear_default();

    for scale in &presets {
        assert!(seen_ids.insert(scale.id.clone()));
        scale.validate()?;
        assert_eq!(scale.degree_labels_zh.len(), scale.degrees.len());

        let table = TuningTable128::compute(scale, &kbm, ReferencePitchPreset::Standard440)?;
        assert!((table.freq_hz(69) - 440.0).abs() <= 1e-12);
        assert!(table.max_abs_deviation_cents.is_finite());

        let mut prev_freq = 0.0_f64;
        for key in 0..=127_u8 {
            let entry = table.entries[usize::from(key)];
            assert!(entry.active);
            assert!(entry.freq_hz.is_finite() && entry.freq_hz > prev_freq);
            prev_freq = entry.freq_hz;
        }
    }

    Ok(())
}

#[test]
fn reference_pitch_presets_hit_exact_a4_frequencies() -> TestResult {
    let scale = builtin_tuning_preset(BuiltinTuningPresetId::TwelveTet);
    let kbm = TuningKeyboardMap::linear_default();

    let cases = [
        (ReferencePitchPreset::Baroque415, 415.0_f64),
        (ReferencePitchPreset::Verdi432, 432.0_f64),
        (ReferencePitchPreset::Standard440, 440.0_f64),
        (ReferencePitchPreset::Orchestral442, 442.0_f64),
        (ReferencePitchPreset::CustomMilliHz(438_500), 438.5_f64),
    ];

    for (preset, expected_hz) in cases {
        let table = TuningTable128::compute(&scale, &kbm, preset)?;
        assert!((table.freq_hz(69) - expected_hz).abs() <= 1e-12);
        assert!(table.deviation_cents(69).abs() <= 1e-12);
        assert!((table.freq_hz(81) - expected_hz * 2.0).abs() <= 1e-11);
        assert!((table.freq_hz(57) - expected_hz * 0.5).abs() <= 1e-11);
    }

    assert!(matches!(
        ReferencePitchPreset::CustomMilliHz(379_999).freq_hz(),
        Err(TuningError::InvalidReferenceFreqHz { .. })
    ));
    assert!(matches!(
        ReferencePitchPreset::CustomMilliHz(480_001).freq_hz(),
        Err(TuningError::InvalidReferenceFreqHz { .. })
    ));
    assert_eq!(
        ReferencePitchPreset::from_hz(440.0)?,
        ReferencePitchPreset::Standard440
    );
    assert_eq!(
        ReferencePitchPreset::from_hz(435.25)?,
        ReferencePitchPreset::CustomMilliHz(435_250)
    );

    Ok(())
}

#[test]
fn chinese_sanfen_sunyi_exact_ratios_and_comma() -> TestResult {
    let scale = builtin_tuning_preset(BuiltinTuningPresetId::ChineseSanfenSunyi);
    scale.validate()?;

    assert_eq!(
        scale.degrees[4],
        PitchInterval::Ratio {
            numerator: 177_147,
            denominator: 131_072,
        }
    );
    assert_eq!(
        scale.degrees[6],
        PitchInterval::Ratio {
            numerator: 3,
            denominator: 2,
        }
    );

    let kbm = TuningKeyboardMap::linear_default();
    let table = TuningTable128::compute(&scale, &kbm, ReferencePitchPreset::Standard440)?;

    let linzhong_ratio = table.freq_hz(67) / table.freq_hz(60);
    assert!((linzhong_ratio - 1.5).abs() <= 1e-12);

    let zhonglv_ratio = table.freq_hz(65) / table.freq_hz(60);
    let expected_zhonglv = 177_147.0 / 131_072.0;
    assert!((zhonglv_ratio - expected_zhonglv).abs() <= 1e-12);

    let zhonglv_cents = table.interval_cents(60, 65);
    let pure_fourth_cents = 1200.0 * (4.0_f64 / 3.0).log2();
    let pythagorean_comma_cents = 1200.0 * (531_441.0_f64 / 524_288.0).log2();
    assert!(((zhonglv_cents - pure_fourth_cents) - pythagorean_comma_cents).abs() <= 1e-10);

    Ok(())
}

#[test]
fn zhu_zaiyu_equal_matches_12tet_with_chinese_labels() -> TestResult {
    let zzy = builtin_tuning_preset(BuiltinTuningPresetId::ZhuZaiyuEqual);
    let tet = builtin_tuning_preset(BuiltinTuningPresetId::TwelveTet);
    let kbm = TuningKeyboardMap::linear_default();

    let table_zzy = TuningTable128::compute(&zzy, &kbm, ReferencePitchPreset::Standard440)?;
    let table_tet = TuningTable128::compute(&tet, &kbm, ReferencePitchPreset::Standard440)?;

    assert_eq!(zzy.degree_labels_zh[0], "黄钟");
    assert_eq!(zzy.degree_labels_zh[7], "林钟");
    assert_eq!(zzy.degree_labels_zh[11], "应钟");

    for key in 0..=127_u8 {
        assert!((table_zzy.freq_hz(key) - table_tet.freq_hz(key)).abs() <= 1e-12);
        assert!(table_zzy.deviation_cents(key).abs() <= 1e-11);
    }

    Ok(())
}

#[test]
fn bohlen_pierce_tritave_period_and_nearest_key_lookup() -> TestResult {
    let bp = builtin_tuning_preset(BuiltinTuningPresetId::BohlenPierce);
    let kbm = TuningKeyboardMap::linear_default();
    let table = TuningTable128::compute(&bp, &kbm, ReferencePitchPreset::Standard440)?;

    let tritave_ratio = table.freq_hz(73) / table.freq_hz(60);
    assert!((tritave_ratio - 3.0).abs() <= 1e-11);

    let (nearest_key, diff_cents) = table.nearest_midi_key_for_freq(440.0);
    assert_eq!(nearest_key, 69);
    assert!(diff_cents.abs() <= 1e-12);

    let shifted_hz = table.freq_hz(64) * 2.0_f64.powf(12.5 / 1200.0);
    let (found_key, found_diff) = table.nearest_midi_key_for_freq(shifted_hz);
    assert_eq!(found_key, 64);
    assert!((found_diff - 12.5).abs() <= 1e-9);

    Ok(())
}

#[test]
fn custom_keyboard_map_with_unmapped_keys_and_range() -> TestResult {
    let scale = builtin_tuning_preset(BuiltinTuningPresetId::ChinesePentatonicPure);
    let kbm = TuningKeyboardMap {
        map_size: 12,
        first_midi_key: 48,
        last_midi_key: 84,
        middle_midi_key: 60,
        reference_midi_key: 69,
        reference_freq_hz: 440.0,
        formal_octave_degree: 5,
        key_to_degree: vec![
            Some(0),
            None,
            Some(1),
            None,
            Some(2),
            None,
            None,
            Some(3),
            None,
            Some(4),
            None,
            None,
        ],
    };

    let table = TuningTable128::compute(&scale, &kbm, ReferencePitchPreset::Standard440)?;
    assert!(!table.entries[47].active);
    assert!(!table.entries[85].active);
    assert!(table.entries[60].active);
    assert!(!table.entries[61].active);
    assert!(table.entries[69].active);
    assert!((table.freq_hz(69) - 440.0).abs() <= 1e-12);
    assert!((table.freq_hz(67) / table.freq_hz(60) - 1.5).abs() <= 1e-12);
    assert!((table.freq_hz(64) / table.freq_hz(60) - 1.25).abs() <= 1e-12);
    assert!((table.freq_hz(72) / table.freq_hz(60) - 2.0).abs() <= 1e-12);

    Ok(())
}

#[test]
fn project_extra_fields_roundtrip_and_backwards_compatibility() -> TestResult {
    let mut project = make_test_project()?;
    assert!(load_from_project(&project)?.is_none());

    let mut custom_scales = BTreeMap::new();
    let custom_scale = TuningScaleDefinition {
        id: "custom_just_triad".to_owned(),
        name_zh: "自定义纯律三和弦".to_owned(),
        category: TuningCategory::CustomImported,
        description_zh: "用于测试工程持久化往返的自定义纯律音阶。".to_owned(),
        period_cents: 1200.0,
        degrees: vec![
            PitchInterval::Ratio {
                numerator: 5,
                denominator: 4,
            },
            PitchInterval::Ratio {
                numerator: 3,
                denominator: 2,
            },
            PitchInterval::Ratio {
                numerator: 2,
                denominator: 1,
            },
        ],
        degree_labels_zh: vec!["主音".to_owned(), "大三度".to_owned(), "纯五度".to_owned()],
    };
    custom_scales.insert(custom_scale.id.clone(), custom_scale);

    let state = TuningSystemState {
        schema_version: TUNING_SYSTEM_SCHEMA_VERSION,
        active_scale: builtin_tuning_preset(BuiltinTuningPresetId::ChineseSanfenSunyi),
        keyboard_map: TuningKeyboardMap::linear_default(),
        reference_pitch: ReferencePitchPreset::Verdi432,
        adaptive_just_enabled: true,
        adaptive_just_depth: 0.75,
        custom_scales,
    };

    save_to_project(&mut project, &state)?;
    assert!(
        project
            .extra_fields
            .contains_key(TUNING_SYSTEM_EXTENSION_KEY)
    );

    let restored = load_from_project(&project)?;
    assert_eq!(restored, Some(state));

    Ok(())
}

#[test]
fn validation_rejects_malformed_scales_and_states() -> TestResult {
    let mut bad_scale = builtin_tuning_preset(BuiltinTuningPresetId::TwelveTet);
    bad_scale.degrees[2] = PitchInterval::Cents(150.0);
    assert!(matches!(
        bad_scale.validate(),
        Err(TuningError::NonMonotonicDegrees { index: 2, .. })
    ));

    let mut bad_ratio = builtin_tuning_preset(BuiltinTuningPresetId::TwelveTet);
    bad_ratio.degrees[0] = PitchInterval::Ratio {
        numerator: 4,
        denominator: 4,
    };
    assert!(matches!(
        bad_ratio.validate(),
        Err(TuningError::InvalidIntervalRatio { index: 0, .. })
    ));

    let mut bad_state = TuningSystemState::standard_12tet();
    bad_state.schema_version = 99;
    let mut project = make_test_project()?;
    assert!(matches!(
        save_to_project(&mut project, &bad_state),
        Err(TuningError::UnsupportedSchemaVersion {
            found: 99,
            expected: 1,
        })
    ));

    Ok(())
}
