use std::collections::BTreeMap;

use crate::model::Project;
use crate::patch::NonEmptyString;
use crate::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

use super::{
    ADDITIVE_FORMANT_SHIFT_MAX, ADDITIVE_FORMANT_SHIFT_MIN, ADDITIVE_HARMONIC_COUNT,
    ADDITIVE_INHARM_MAX, ADDITIVE_PRISM_MAX, ADDITIVE_PRISM_MIN, AdditiveHarmonicTemplate,
    FM_ADDITIVE_EXTRA_KEY, FM_ADDITIVE_SCHEMA_VERSION, FM_CARRIER_MIX_MAX, FM_DETUNE_CENTS_MAX,
    FM_DETUNE_CENTS_MIN, FM_FEEDBACK_DAMPING_MAX, FM_FEEDBACK_DAMPING_MIN, FM_FEEDBACK_MAX,
    FM_FEEDBACK_MIN, FM_FIXED_HZ_MAX, FM_FIXED_HZ_MIN, FM_MOD_DEPTH_MAX, FM_MOD_DEPTH_MIN,
    FM_OPERATOR_COUNT, FM_POLYPHONY_MAX, FM_POLYPHONY_MIN, FM_RATIO_MAX, FM_RATIO_MIN,
    FmAdditiveModelError, FmAdditivePatch, FmAdditiveProjectState, FmModulationMode,
    FmOperatorSpec, FmRoutingMatrix, MSEG_MAX_POINTS, MSEG_MIN_POINTS, MsegChannelSpec,
    MsegLoopMode, MsegPoint, MsegTarget, OperatorFreqMode, OperatorWaveform, OversampleFactor,
    load_from_project,
};

fn make_test_project() -> Project {
    let name = NonEmptyString::new("fm_additive_test_project").expect("valid project name");
    let bpm = BpmMilli::new(120_000).expect("valid bpm");
    let sig = TimeSignature::new(4, BeatUnit::Quarter).expect("valid time signature");
    Project::new(name, Timebase::new(bpm, sig))
}

#[test]
fn operator_spec_bounds_and_nan_inf_sanitize() {
    let mut op = FmOperatorSpec {
        enabled: true,
        waveform: OperatorWaveform::BandlimitedSaw,
        mod_mode: FmModulationMode::ThruZeroLinearFm,
        freq_mode: OperatorFreqMode::FixedHz,
        ratio: 999.0,
        fixed_hz: -50.0,
        detune_cents: -9999.0,
        phase_offset_norm: -0.25,
        output_level: f32::INFINITY,
        pan: f32::NEG_INFINITY,
        self_feedback: 99.0,
        feedback_damping: 10.0,
        velocity_sensitivity: f32::NAN,
        key_tracking: 5.0,
    };
    op.sanitize();

    assert_eq!(op.ratio, FM_RATIO_MAX);
    assert_eq!(op.fixed_hz, FM_FIXED_HZ_MIN);
    assert_eq!(op.detune_cents, FM_DETUNE_CENTS_MIN);
    assert!((op.phase_offset_norm - 0.75).abs() < 1e-6);
    assert_eq!(op.output_level, 0.0);
    assert_eq!(op.pan, 0.0);
    assert_eq!(op.self_feedback, FM_FEEDBACK_MAX);
    assert_eq!(op.feedback_damping, FM_FEEDBACK_DAMPING_MAX);
    assert_eq!(op.velocity_sensitivity, 0.5);
    assert_eq!(op.key_tracking, 1.0);
    assert!(op.validate().is_ok());

    let mut op_neg = FmOperatorSpec {
        ratio: 0.0,
        fixed_hz: 99_999.0,
        detune_cents: 5000.0,
        phase_offset_norm: f32::NAN,
        self_feedback: -99.0,
        feedback_damping: -3.0,
        ..FmOperatorSpec::default()
    };
    op_neg.sanitize();

    assert_eq!(op_neg.ratio, FM_RATIO_MIN);
    assert_eq!(op_neg.fixed_hz, FM_FIXED_HZ_MAX);
    assert_eq!(op_neg.detune_cents, FM_DETUNE_CENTS_MAX);
    assert_eq!(op_neg.phase_offset_norm, 0.0);
    assert_eq!(op_neg.self_feedback, FM_FEEDBACK_MIN);
    assert_eq!(op_neg.feedback_damping, FM_FEEDBACK_DAMPING_MIN);
    assert!(op_neg.validate().is_ok());
}

#[test]
fn routing_matrix_8x8_and_carrier_mix_sanitize() {
    let mut matrix = FmRoutingMatrix::default();
    for r in 0..FM_OPERATOR_COUNT {
        for (c, cell) in matrix.mod_depths[r].iter_mut().enumerate() {
            *cell = match (r + c) % 5 {
                0 => 42.0,
                1 => -42.0,
                2 => f32::NAN,
                3 => f32::INFINITY,
                _ => f32::NEG_INFINITY,
            };
        }
        matrix.carrier_mix[r] = match r % 4 {
            0 => 3.5,
            1 => -2.0,
            2 => f32::NAN,
            _ => f32::INFINITY,
        };
    }

    assert!(matrix.validate().is_err());
    matrix.sanitize();
    assert!(matrix.validate().is_ok());

    for r in 0..FM_OPERATOR_COUNT {
        for (c, &v) in matrix.mod_depths[r].iter().enumerate() {
            assert!(v.is_finite());
            assert!((FM_MOD_DEPTH_MIN..=FM_MOD_DEPTH_MAX).contains(&v));
            match (r + c) % 5 {
                0 => assert_eq!(v, FM_MOD_DEPTH_MAX),
                1 => assert_eq!(v, FM_MOD_DEPTH_MIN),
                _ => assert_eq!(v, 0.0),
            }
        }
        let mix = matrix.carrier_mix[r];
        assert!(mix.is_finite());
        assert!((0.0..=FM_CARRIER_MIX_MAX).contains(&mix));
        if r % 4 == 0 {
            assert_eq!(mix, FM_CARRIER_MIX_MAX);
        } else {
            assert_eq!(mix, 0.0);
        }
    }
}

#[test]
fn additive_128_harmonics_clamp_and_energy_norm() {
    let mut tpl = AdditiveHarmonicTemplate {
        enabled: true,
        mix_level: 5.0,
        amplitudes: [2.5; ADDITIVE_HARMONIC_COUNT],
        phases_norm: [1.35; ADDITIVE_HARMONIC_COUNT],
        prism_amount: 9.0,
        inharmonicity: 4.0,
        formant_shift_semitones: -99.0,
        formant_q: 0.01,
        tilt_db_per_oct: f32::NAN,
        odd_even_balance: -8.0,
    };
    tpl.amplitudes[0] = f32::NAN;
    tpl.amplitudes[1] = -3.0;
    tpl.phases_norm[0] = -0.125;
    tpl.phases_norm[1] = f32::INFINITY;

    tpl.sanitize();
    assert!(tpl.validate().is_ok());
    assert_eq!(tpl.mix_level, 1.0);
    assert_eq!(tpl.amplitudes[0], 0.0);
    assert_eq!(tpl.amplitudes[1], 0.0);
    assert_eq!(tpl.amplitudes[2], 1.0);
    assert!((tpl.phases_norm[0] - 0.875).abs() < 1e-6);
    assert_eq!(tpl.phases_norm[1], 0.0);
    assert!((tpl.phases_norm[2] - 0.35).abs() < 1e-5);
    assert_eq!(tpl.prism_amount, ADDITIVE_PRISM_MAX);
    assert_eq!(tpl.inharmonicity, ADDITIVE_INHARM_MAX);
    assert_eq!(tpl.formant_shift_semitones, ADDITIVE_FORMANT_SHIFT_MIN);
    assert_eq!(tpl.tilt_db_per_oct, 0.0);
    assert_eq!(tpl.odd_even_balance, -1.0);

    tpl.prism_amount = -9.0;
    tpl.formant_shift_semitones = 99.0;
    tpl.sanitize();
    assert_eq!(tpl.prism_amount, ADDITIVE_PRISM_MIN);
    assert_eq!(tpl.formant_shift_semitones, ADDITIVE_FORMANT_SHIFT_MAX);

    tpl.normalize_energy();
    let energy = tpl.total_energy_l2();
    assert!(
        (energy - 1.0).abs() < 1e-4,
        "expected unit L2 energy, got {energy}"
    );
    for &amp in &tpl.amplitudes {
        assert!((0.0..=1.0).contains(&amp));
    }
}

#[test]
fn mseg_points_monotonic_time_and_loop_index_repair() {
    let mut ch = MsegChannelSpec {
        enabled: true,
        loop_mode: MsegLoopMode::SustainLoop,
        tempo_sync: true,
        point_count: 0,
        loop_start_idx: 20,
        loop_end_idx: 5,
        release_idx: 99,
        points: [MsegPoint::default(); MSEG_MAX_POINTS],
        target: MsegTarget::AdditiveMix,
        depth: 5.0,
    };
    ch.points[0] = MsegPoint {
        time_sec: 2.0,
        level: 2.0,
        tension: 4.0,
    };
    ch.points[1] = MsegPoint {
        time_sec: 1.0,
        level: -1.0,
        tension: -4.0,
    };

    assert!(matches!(
        ch.validate(0),
        Err(FmAdditiveModelError::InvalidMsegPoints { channel: 0, .. })
    ));

    ch.sanitize();
    assert_eq!(usize::from(ch.point_count), MSEG_MIN_POINTS);
    assert!(ch.points[1].time_sec > ch.points[0].time_sec);
    assert!(ch.loop_start_idx <= ch.loop_end_idx);
    assert!(ch.loop_end_idx < ch.point_count);
    assert!(ch.release_idx < ch.point_count);
    assert_eq!(ch.depth, 1.0);
    assert!(ch.validate(0).is_ok());

    ch.point_count = 1;
    assert!(ch.validate(1).is_err());
    ch.sanitize();
    assert_eq!(usize::from(ch.point_count), MSEG_MIN_POINTS);

    ch.point_count = 99;
    ch.loop_start_idx = 25;
    ch.loop_end_idx = 10;
    ch.release_idx = 88;
    for (i, pt) in ch.points.iter_mut().enumerate() {
        *pt = MsegPoint {
            time_sec: (MSEG_MAX_POINTS - i) as f32,
            level: 0.5,
            tension: 0.0,
        };
    }
    ch.sanitize();
    assert_eq!(usize::from(ch.point_count), MSEG_MAX_POINTS);
    assert!(ch.loop_start_idx <= ch.loop_end_idx);
    assert_eq!(ch.loop_start_idx, 10);
    assert_eq!(ch.loop_end_idx, 25);
    assert_eq!(ch.release_idx, (MSEG_MAX_POINTS - 1) as u8);
    for i in 1..MSEG_MAX_POINTS {
        assert!(ch.points[i].time_sec > ch.points[i - 1].time_sec);
    }
    assert!(ch.validate(2).is_ok());
}

#[test]
fn mseg_target_operator_index_validation() {
    let mut patch = FmAdditivePatch::default();
    patch.mseg_channels[0].target = MsegTarget::OperatorLevel(8);
    assert!(matches!(
        patch.validate(),
        Err(FmAdditiveModelError::InvalidOperatorIndex {
            channel: 0,
            index: 8,
            max_exclusive: 8
        })
    ));

    patch.mseg_channels[0].target = MsegTarget::MatrixDepth { src: 9, dst: 0 };
    assert!(matches!(
        patch.validate(),
        Err(FmAdditiveModelError::InvalidOperatorIndex {
            channel: 0,
            index: 9,
            max_exclusive: 8
        })
    ));

    patch.mseg_channels[0].target = MsegTarget::MatrixDepth { src: 2, dst: 11 };
    assert!(matches!(
        patch.validate(),
        Err(FmAdditiveModelError::InvalidOperatorIndex {
            channel: 0,
            index: 11,
            max_exclusive: 8
        })
    ));

    patch.sanitize();
    assert_eq!(
        patch.mseg_channels[0].target,
        MsegTarget::MatrixDepth { src: 2, dst: 7 }
    );
    assert!(patch.validate().is_ok());
}

#[test]
fn patch_default_is_valid_and_clean() {
    let patch = FmAdditivePatch::default();
    assert_eq!(patch.schema_version, FM_ADDITIVE_SCHEMA_VERSION);
    assert!(patch.validate().is_ok());

    let has_audible_carrier = patch
        .operators
        .iter()
        .zip(patch.matrix.carrier_mix.iter())
        .any(|(op, &mix)| op.enabled && op.output_level > 0.0 && mix > 0.0);
    assert!(has_audible_carrier);

    let mut sanitized = patch.clone();
    sanitized.sanitize();
    assert_eq!(patch, sanitized);
}

#[test]
fn project_state_deterministic_byte_roundtrip() {
    let mut patch_a = FmAdditivePatch {
        patch_id: String::from("bell_tz_fm"),
        patch_name: String::from("通零金属钟"),
        category: String::from("钟琴"),
        oversample: OversampleFactor::X4,
        polyphony_limit: 24,
        ..FmAdditivePatch::default()
    };
    patch_a.operators[1].enabled = true;
    patch_a.operators[1].mod_mode = FmModulationMode::ThruZeroLinearFm;
    patch_a.operators[1].ratio = 3.5;
    patch_a.matrix.mod_depths[1][0] = 2.25;
    patch_a.additive.enabled = true;
    patch_a.additive.mix_level = 0.45;
    patch_a.additive.amplitudes[0] = 1.0;
    patch_a.additive.amplitudes[3] = 0.4;
    patch_a.additive.amplitudes[7] = 0.2;
    patch_a.additive.prism_amount = 0.35;
    patch_a.mseg_channels[2].enabled = true;
    patch_a.mseg_channels[2].loop_mode = MsegLoopMode::FreeLoop;
    patch_a.mseg_channels[2].target = MsegTarget::MatrixDepth { src: 1, dst: 0 };

    let mut patch_b = FmAdditivePatch {
        patch_id: String::from("formant_pad"),
        oversample: OversampleFactor::X1,
        polyphony_limit: 8,
        ..FmAdditivePatch::default()
    };
    patch_b.additive.enabled = true;
    patch_b.additive.formant_shift_semitones = 6.5;

    let mut track_patches = BTreeMap::new();
    track_patches.insert(101, patch_a);
    track_patches.insert(202, patch_b);
    let state = FmAdditiveProjectState::new(track_patches);

    let mut project = make_test_project();
    state
        .save_to_project(&mut project)
        .expect("save fm additive state");

    let bytes_first =
        serde_json::to_vec(&project.extra_fields[FM_ADDITIVE_EXTRA_KEY]).expect("serialize first");
    let loaded = load_from_project(&project)
        .expect("load fm additive state")
        .expect("state should exist");
    assert_eq!(loaded, state);

    let mut project_second = make_test_project();
    loaded
        .save_to_project(&mut project_second)
        .expect("save second time");
    let bytes_second = serde_json::to_vec(&project_second.extra_fields[FM_ADDITIVE_EXTRA_KEY])
        .expect("serialize second");
    assert_eq!(bytes_first, bytes_second);
}

#[test]
fn project_state_extra_fields_isolation() {
    let mut project = make_test_project();
    project.extra_fields.insert(
        String::from("granular_morph_v1"),
        serde_json::json!({"version": 1, "active": true}),
    );
    project.extra_fields.insert(
        String::from("modular_cv_v1"),
        serde_json::json!({"nodes": 6}),
    );

    assert_eq!(load_from_project(&project).expect("empty load"), None);

    let mut track_patches = BTreeMap::new();
    track_patches.insert(1, FmAdditivePatch::default());
    let state = FmAdditiveProjectState::new(track_patches);
    state.save_to_project(&mut project).expect("save");

    assert_eq!(
        project.extra_fields.get("granular_morph_v1"),
        Some(&serde_json::json!({"version": 1, "active": true}))
    );
    assert_eq!(
        project.extra_fields.get("modular_cv_v1"),
        Some(&serde_json::json!({"nodes": 6}))
    );
    assert!(project.extra_fields.contains_key(FM_ADDITIVE_EXTRA_KEY));
}

#[test]
fn fnv1a64_checksum_tamper_detection() {
    let mut track_patches = BTreeMap::new();
    track_patches.insert(7, FmAdditivePatch::default());
    let state = FmAdditiveProjectState::new(track_patches);

    let mut project = make_test_project();
    state.save_to_project(&mut project).expect("save");

    let entry = project
        .extra_fields
        .get_mut(FM_ADDITIVE_EXTRA_KEY)
        .expect("extra key exists");
    entry["track_patches"]["7"]["matrix"]["mod_depths"][0][1] = serde_json::json!(1.75);

    let err = load_from_project(&project).expect_err("tampered payload must fail checksum");
    assert!(matches!(err, FmAdditiveModelError::ChecksumMismatch { .. }));
}

#[test]
fn unknown_schema_version_graceful_error() {
    let mut project = make_test_project();
    project.extra_fields.insert(
        FM_ADDITIVE_EXTRA_KEY.to_owned(),
        serde_json::json!({
            "schema_version": 99,
            "track_patches": {},
            "checksum_fnv1a64": 0
        }),
    );
    let err_version = load_from_project(&project).expect_err("unknown version must error");
    assert_eq!(
        err_version,
        FmAdditiveModelError::UnsupportedSchemaVersion {
            found: 99,
            expected: FM_ADDITIVE_SCHEMA_VERSION,
        }
    );

    project.extra_fields.insert(
        FM_ADDITIVE_EXTRA_KEY.to_owned(),
        serde_json::json!("corrupted_string_payload"),
    );
    let err_corrupt = load_from_project(&project).expect_err("corrupt json must error");
    assert!(matches!(err_corrupt, FmAdditiveModelError::InvalidJson(_)));
}

#[test]
fn polyphony_and_oversample_edge_cases() {
    let mut patch = FmAdditivePatch {
        polyphony_limit: 0,
        ..FmAdditivePatch::default()
    };
    assert!(matches!(
        patch.validate(),
        Err(FmAdditiveModelError::InvalidPolyphonyLimit {
            found: 0,
            min: FM_POLYPHONY_MIN,
            max: FM_POLYPHONY_MAX,
        })
    ));
    patch.sanitize();
    assert_eq!(patch.polyphony_limit, FM_POLYPHONY_MIN);

    patch.polyphony_limit = 255;
    assert!(patch.validate().is_err());
    patch.sanitize();
    assert_eq!(patch.polyphony_limit, FM_POLYPHONY_MAX);

    for factor in [
        OversampleFactor::X1,
        OversampleFactor::X2,
        OversampleFactor::X4,
    ] {
        patch.oversample = factor;
        let json = serde_json::to_string(&patch).expect("serialize patch");
        let decoded: FmAdditivePatch = serde_json::from_str(&json).expect("deserialize patch");
        assert_eq!(decoded.oversample, factor);
        assert_eq!(decoded.polyphony_limit, FM_POLYPHONY_MAX);
    }
}

fn contains_identifier_token(haystack: &str, needle: &str) -> bool {
    let bytes = haystack.as_bytes();
    let needle_bytes = needle.as_bytes();
    if needle_bytes.is_empty() || needle_bytes.len() > bytes.len() {
        return false;
    }
    let mut start = 0;
    while let Some(rel) = haystack[start..].find(needle) {
        let idx = start + rel;
        let left_ok = idx == 0 || {
            let b = bytes[idx - 1];
            !(b.is_ascii_alphanumeric() || b == b'_')
        };
        let right_idx = idx + needle_bytes.len();
        let right_ok = right_idx == bytes.len() || {
            let b = bytes[right_idx];
            !(b.is_ascii_alphanumeric() || b == b'_')
        };
        if left_ok && right_ok {
            return true;
        }
        start = idx + 1;
    }
    false
}

#[test]
fn source_hygiene_guard() {
    let module_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("fm_additive_synth_model");
    let entries = std::fs::read_dir(&module_dir).expect("read fm_additive_synth_model dir");

    let slash_slash = concat!("/", "/");
    let slash_star = concat!("/", "*");
    let star_slash = concat!("*", "/");
    let kw_u = concat!("un", "safe");
    let kw_e = concat!("ex", "tern");
    let kw_hm = concat!("Hash", "Map");
    let kw_hs = concat!("Hash", "Set");
    let call_uw = concat!(".un", "wrap(");
    let call_ex = concat!(".ex", "pect(");
    let macro_p = concat!("pa", "nic!");
    let macro_t = concat!("to", "do!");
    let macro_ui = concat!("unimple", "mented!");

    let mut checked_files = 0usize;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("rs") {
            continue;
        }
        checked_files += 1;
        let is_tests = path.file_name().and_then(|s| s.to_str()) == Some("tests.rs");
        let content = std::fs::read_to_string(&path).expect("read source file");

        assert!(
            !content.contains(slash_slash),
            "line comment found in {:?}",
            path
        );
        assert!(
            !content.contains(slash_star),
            "block comment start found in {:?}",
            path
        );
        assert!(
            !content.contains(star_slash),
            "block comment end found in {:?}",
            path
        );
        assert!(
            !contains_identifier_token(&content, kw_u),
            "forbidden kw_u in {:?}",
            path
        );
        assert!(
            !contains_identifier_token(&content, kw_e),
            "forbidden kw_e in {:?}",
            path
        );
        assert!(
            !contains_identifier_token(&content, kw_hm),
            "forbidden kw_hm in {:?}",
            path
        );
        assert!(
            !contains_identifier_token(&content, kw_hs),
            "forbidden kw_hs in {:?}",
            path
        );

        if !is_tests {
            assert!(
                !content.contains(call_uw),
                "forbidden unwrap in prod file {:?}",
                path
            );
            assert!(
                !content.contains(call_ex),
                "forbidden expect in prod file {:?}",
                path
            );
            assert!(
                !content.contains(macro_p),
                "forbidden panic! in prod file {:?}",
                path
            );
            assert!(
                !content.contains(macro_t),
                "forbidden todo! in prod file {:?}",
                path
            );
            assert!(
                !content.contains(macro_ui),
                "forbidden unimplemented! in prod file {:?}",
                path
            );
        }
    }

    assert!(
        checked_files >= 7,
        "expected at least 7 .rs files in fm_additive_synth_model, found {checked_files}"
    );
}
