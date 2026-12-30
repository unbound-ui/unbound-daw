#[path = "../src/harmonic_percussive_separator/codec.rs"]
mod codec;
#[path = "../src/harmonic_percussive_separator/copy.rs"]
mod copy;
#[path = "../src/harmonic_percussive_separator/error.rs"]
mod error;
#[path = "../src/harmonic_percussive_separator/model.rs"]
mod model;
#[path = "../src/harmonic_percussive_separator/scheduler.rs"]
mod scheduler;
#[path = "../src/harmonic_percussive_separator/validate.rs"]
mod validate;

use codec::{compute_plan_digest_fnv1a64, decode_stem_sep_plan, encode_stem_sep_plan};
use copy::{UI_COPY_CATALOG, mask_curve_label, separation_mode_label, stem_lane_label};
use error::StemSepPlanError;
use model::{
    ALLOWED_FFT_SIZES, MAX_BAND_HZ, MAX_BAND_RULES, MAX_MASK_EXPONENT, MAX_MEDIAN_WINDOW,
    MAX_RESIDUAL_FLOOR_DB, MIN_BAND_HZ, MIN_MASK_EXPONENT, MIN_MEDIAN_WINDOW,
    MIN_RESIDUAL_FLOOR_DB, MaskCurveKind, STEM_SEP_PLAN_EXTRA_FIELD_KEY,
    STEM_SEP_PLAN_SCHEMA_VERSION, SeparationMode, StemBandRule, StemLaneKind, StemSepPlan,
    default_stem_sep_plan,
};
use scheduler::{
    HpssBandDispatch, HpssDispatchPlan, HpssFrameSlice, HpssScheduleConfig,
    build_hpss_dispatch_plan, compute_soft_mask_pair,
};
use validate::{validate_band_rule, validate_stem_sep_plan};

fn make_rule(id: u32, low_hz: f32, high_hz: f32) -> StemBandRule {
    StemBandRule {
        rule_id: id,
        low_hz,
        high_hz,
        harmonic_bias: 0.25,
        mid_side_balance: -0.15,
        mask_exponent: 2.0,
        enabled: true,
    }
}

fn contains_cjk(text: &str) -> bool {
    text.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c))
}

#[test]
fn default_plan_schema_constants_and_baseline_validation() {
    assert_eq!(STEM_SEP_PLAN_EXTRA_FIELD_KEY, "stem_sep_plan_v1");
    assert_eq!(STEM_SEP_PLAN_SCHEMA_VERSION, 1);
    assert_eq!(MAX_BAND_RULES, 16);
    assert_eq!(ALLOWED_FFT_SIZES, [256, 512, 1024, 2048, 4096]);
    assert_eq!(MIN_MEDIAN_WINDOW, 3);
    assert_eq!(MAX_MEDIAN_WINDOW, 31);
    assert!((MIN_BAND_HZ - 20.0).abs() < f32::EPSILON);
    assert!((MAX_BAND_HZ - 24_000.0).abs() < f32::EPSILON);
    assert!((MIN_MASK_EXPONENT - 0.5).abs() < f32::EPSILON);
    assert!((MAX_MASK_EXPONENT - 6.0).abs() < f32::EPSILON);
    assert!((MIN_RESIDUAL_FLOOR_DB - (-96.0)).abs() < f32::EPSILON);
    assert!((MAX_RESIDUAL_FLOOR_DB - (-6.0)).abs() < f32::EPSILON);

    let plan = default_stem_sep_plan(2026);
    assert_eq!(plan.schema_version, STEM_SEP_PLAN_SCHEMA_VERSION);
    assert_eq!(plan.plan_id, 2026);
    assert_eq!(plan.mode, SeparationMode::HpssAndMidSide);
    assert_eq!(plan.mask_curve, MaskCurveKind::WienerPower);
    assert!(plan.band_rules.is_empty());
    assert_eq!(validate_stem_sep_plan(&plan), Ok(()));
}

#[test]
fn parameter_validation_accepts_all_allowed_fft_and_hop_combinations() {
    for fft_size in ALLOWED_FFT_SIZES {
        for valid_hop in [fft_size / 8, fft_size / 4, fft_size / 2] {
            let mut plan = default_stem_sep_plan(u64::from(fft_size) + u64::from(valid_hop));
            plan.fft_size = fft_size;
            plan.hop_size = valid_hop;
            assert_eq!(validate_stem_sep_plan(&plan), Ok(()));
        }

        for invalid_hop in [0_u16, fft_size / 16, fft_size, fft_size / 4 + 1] {
            let mut plan = default_stem_sep_plan(1);
            plan.fft_size = fft_size;
            plan.hop_size = invalid_hop;
            assert_eq!(
                validate_stem_sep_plan(&plan),
                Err(StemSepPlanError::InvalidHopSize(invalid_hop))
            );
        }
    }
}

#[test]
fn parameter_validation_rejects_invalid_fft_sizes_and_schema_versions() {
    for bad_schema in [0_u16, 2_u16, 99_u16, u16::MAX] {
        let mut plan = default_stem_sep_plan(1);
        plan.schema_version = bad_schema;
        assert_eq!(
            validate_stem_sep_plan(&plan),
            Err(StemSepPlanError::UnsupportedSchemaVersion(bad_schema))
        );
    }

    for bad_fft in [0_u16, 128_u16, 1000_u16, 3072_u16, 8192_u16] {
        let mut plan = default_stem_sep_plan(1);
        plan.fft_size = bad_fft;
        assert_eq!(
            validate_stem_sep_plan(&plan),
            Err(StemSepPlanError::InvalidFftSize(bad_fft))
        );
    }
}

#[test]
fn parameter_validation_checks_median_window_bounds_and_parity() {
    for valid in (MIN_MEDIAN_WINDOW..=MAX_MEDIAN_WINDOW).step_by(2) {
        let mut plan = default_stem_sep_plan(u64::from(valid));
        plan.harmonic_median_frames = valid;
        plan.percussive_median_bins = valid;
        assert_eq!(validate_stem_sep_plan(&plan), Ok(()));
    }

    for invalid in [0_u8, 1_u8, 2_u8, 4_u8, 16_u8, 30_u8, 32_u8, 33_u8, u8::MAX] {
        let mut plan_h = default_stem_sep_plan(1);
        plan_h.harmonic_median_frames = invalid;
        assert_eq!(
            validate_stem_sep_plan(&plan_h),
            Err(StemSepPlanError::InvalidMedianWindow)
        );

        let mut plan_p = default_stem_sep_plan(1);
        plan_p.percussive_median_bins = invalid;
        assert_eq!(
            validate_stem_sep_plan(&plan_p),
            Err(StemSepPlanError::InvalidMedianWindow)
        );
    }
}

#[test]
fn parameter_validation_checks_mask_exponent_and_residual_floor_boundaries() {
    for exp in [MIN_MASK_EXPONENT, 1.0, 2.0, 4.5, MAX_MASK_EXPONENT] {
        let mut plan = default_stem_sep_plan(1);
        plan.mask_exponent = exp;
        assert_eq!(validate_stem_sep_plan(&plan), Ok(()));
    }

    for bad_exp in [
        0.0,
        0.499,
        6.001,
        -1.0,
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
    ] {
        let mut plan = default_stem_sep_plan(1);
        plan.mask_exponent = bad_exp;
        assert_eq!(
            validate_stem_sep_plan(&plan),
            Err(StemSepPlanError::InvalidMaskExponent)
        );
    }

    for floor in [MIN_RESIDUAL_FLOOR_DB, -60.0, -24.0, MAX_RESIDUAL_FLOOR_DB] {
        let mut plan = default_stem_sep_plan(1);
        plan.residual_floor_db = floor;
        assert_eq!(validate_stem_sep_plan(&plan), Ok(()));
    }

    for bad_floor in [
        -96.01,
        -5.99,
        0.0,
        12.0,
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
    ] {
        let mut plan = default_stem_sep_plan(1);
        plan.residual_floor_db = bad_floor;
        assert_eq!(
            validate_stem_sep_plan(&plan),
            Err(StemSepPlanError::InvalidResidualFloor)
        );
    }
}

#[test]
fn band_rule_validation_checks_range_weights_duplicates_and_order() {
    let full_range = StemBandRule {
        rule_id: 1,
        low_hz: MIN_BAND_HZ,
        high_hz: MAX_BAND_HZ,
        harmonic_bias: -1.0,
        mid_side_balance: 1.0,
        mask_exponent: MAX_MASK_EXPONENT,
        enabled: false,
    };
    assert_eq!(validate_band_rule(&full_range), Ok(()));

    let bad_ranges = [
        (19.9, 100.0),
        (100.0, 24_001.0),
        (500.0, 500.0),
        (800.0, 400.0),
        (f32::NAN, 400.0),
        (100.0, f32::INFINITY),
    ];
    for (idx, (low, high)) in bad_ranges.into_iter().enumerate() {
        let rule = make_rule(idx as u32 + 10, low, high);
        assert_eq!(
            validate_band_rule(&rule),
            Err(StemSepPlanError::InvalidBandFrequencyRange(rule.rule_id))
        );
    }

    let mut bad_bias = make_rule(20, 100.0, 300.0);
    bad_bias.harmonic_bias = -1.01;
    assert_eq!(
        validate_band_rule(&bad_bias),
        Err(StemSepPlanError::InvalidBandWeight(20))
    );

    let mut bad_ms = make_rule(21, 100.0, 300.0);
    bad_ms.mid_side_balance = f32::NAN;
    assert_eq!(
        validate_band_rule(&bad_ms),
        Err(StemSepPlanError::InvalidBandWeight(21))
    );

    let mut bad_exp = make_rule(22, 100.0, 300.0);
    bad_exp.mask_exponent = 6.5;
    assert_eq!(
        validate_band_rule(&bad_exp),
        Err(StemSepPlanError::InvalidBandWeight(22))
    );

    let mut adjacent = default_stem_sep_plan(30);
    adjacent.band_rules.push(make_rule(1, 20.0, 250.0));
    adjacent.band_rules.push(make_rule(2, 250.0, 2_000.0));
    adjacent.band_rules.push(make_rule(3, 2_000.0, 24_000.0));
    assert_eq!(validate_stem_sep_plan(&adjacent), Ok(()));

    let mut overlap = default_stem_sep_plan(31);
    overlap.band_rules.push(make_rule(1, 60.0, 300.0));
    overlap.band_rules.push(make_rule(2, 299.5, 600.0));
    assert_eq!(
        validate_stem_sep_plan(&overlap),
        Err(StemSepPlanError::OverlappingBandRules(1, 2))
    );

    let mut reversed = default_stem_sep_plan(32);
    reversed.band_rules.push(make_rule(10, 500.0, 1_000.0));
    reversed.band_rules.push(make_rule(11, 100.0, 400.0));
    assert_eq!(
        validate_stem_sep_plan(&reversed),
        Err(StemSepPlanError::OverlappingBandRules(10, 11))
    );

    let mut duplicate = default_stem_sep_plan(33);
    duplicate.band_rules.push(make_rule(7, 80.0, 200.0));
    duplicate.band_rules.push(make_rule(7, 300.0, 800.0));
    assert_eq!(
        validate_stem_sep_plan(&duplicate),
        Err(StemSepPlanError::DuplicateBandRuleId(7))
    );

    let mut max_plan = default_stem_sep_plan(34);
    for idx in 0..MAX_BAND_RULES {
        let low = MIN_BAND_HZ + idx as f32 * 1_000.0;
        max_plan
            .band_rules
            .push(make_rule(idx as u32 + 1, low, low + 900.0));
    }
    assert_eq!(validate_stem_sep_plan(&max_plan), Ok(()));

    max_plan.band_rules.push(make_rule(99, 18_000.0, 20_000.0));
    assert_eq!(
        validate_stem_sep_plan(&max_plan),
        Err(StemSepPlanError::TooManyBandRules(MAX_BAND_RULES + 1))
    );
}

#[test]
fn codec_round_trip_preserves_modes_curves_and_boundary_values() {
    let modes = [
        SeparationMode::HpssOnly,
        SeparationMode::MidSideOnly,
        SeparationMode::HpssAndMidSide,
    ];
    let curves = [
        MaskCurveKind::WienerPower,
        MaskCurveKind::SoftRatio,
        MaskCurveKind::BinaryClamp,
    ];

    for (m_idx, mode) in modes.into_iter().enumerate() {
        for (c_idx, curve) in curves.into_iter().enumerate() {
            let plan = StemSepPlan {
                schema_version: STEM_SEP_PLAN_SCHEMA_VERSION,
                plan_id: 1000 + (m_idx * 10 + c_idx) as u64,
                mode,
                fft_size: ALLOWED_FFT_SIZES[(m_idx + c_idx) % ALLOWED_FFT_SIZES.len()],
                hop_size: ALLOWED_FFT_SIZES[(m_idx + c_idx) % ALLOWED_FFT_SIZES.len()] / 4,
                harmonic_median_frames: MIN_MEDIAN_WINDOW + (m_idx as u8) * 2,
                percussive_median_bins: MAX_MEDIAN_WINDOW - (c_idx as u8) * 2,
                mask_curve: curve,
                mask_exponent: if c_idx == 0 {
                    MIN_MASK_EXPONENT
                } else {
                    MAX_MASK_EXPONENT
                },
                residual_floor_db: if m_idx == 0 {
                    MIN_RESIDUAL_FLOOR_DB
                } else {
                    MAX_RESIDUAL_FLOOR_DB
                },
                band_rules: vec![
                    StemBandRule {
                        rule_id: 1,
                        low_hz: MIN_BAND_HZ,
                        high_hz: 400.0,
                        harmonic_bias: -1.0,
                        mid_side_balance: 0.0,
                        mask_exponent: 0.5,
                        enabled: true,
                    },
                    StemBandRule {
                        rule_id: 2,
                        low_hz: 400.0,
                        high_hz: MAX_BAND_HZ,
                        harmonic_bias: 1.0,
                        mid_side_balance: -1.0,
                        mask_exponent: 6.0,
                        enabled: false,
                    },
                ],
            };

            let encoded = encode_stem_sep_plan(&plan);
            assert!(encoded.is_ok());
            if let Ok(raw) = encoded {
                let decoded = decode_stem_sep_plan(&raw);
                assert_eq!(decoded, Ok(plan));
            }
        }
    }
}

#[test]
fn codec_accepts_canonical_bool_literals_and_rejects_corrupted_payloads() {
    let mut plan = default_stem_sep_plan(500);
    plan.band_rules.push(make_rule(1, 100.0, 500.0));
    let encoded = encode_stem_sep_plan(&plan);
    assert!(encoded.is_ok());
    let Ok(raw) = encoded else {
        return;
    };

    let with_bool_text = format!(
        "\n{}\n",
        raw.replace(",1\n", ",true\n").replace("band_0=", "\nband_0=")
    );
    assert_eq!(decode_stem_sep_plan(&with_bool_text), Ok(plan.clone()));

    let mut disabled_plan = plan.clone();
    disabled_plan.band_rules[0].enabled = false;
    let with_false = raw.replace(",1\n", ",false\n");
    assert_eq!(decode_stem_sep_plan(&with_false), Ok(disabled_plan));

    let bad_payloads = [
        String::new(),
        "garbage_without_equals".to_string(),
        format!("{raw}plan_id=999\n"),
        format!("{raw}extra_unknown=1\n"),
        raw.replace("mode=hpss_and_mid_side", "mode=invalid_mode"),
        raw.replace("mask_curve=wiener_power", "mask_curve=unknown_curve"),
        raw.replace("mask_exponent=2", "mask_exponent=NaN"),
        raw.replace("residual_floor_db=-60", "residual_floor_db=inf"),
        raw.replace("band_0=1,100,500,0.25,-0.15,2,1", "band_0=1,100,500,0.25"),
        raw.replace(
            "band_0=1,100,500,0.25,-0.15,2,1",
            "band_0=1,100,500,0.25,-0.15,2,1,extra",
        ),
        raw.replace("band_0=1,100,500,0.25,-0.15,2,1", "band_0=1,100,500,0.25,-0.15,2,yes"),
        raw.replace("plan_id=500\n", ""),
    ];
    for payload in bad_payloads {
        assert_eq!(
            decode_stem_sep_plan(&payload),
            Err(StemSepPlanError::MalformedPayload)
        );
    }

    let too_many = raw.replace("band_count=1", "band_count=17");
    assert_eq!(
        decode_stem_sep_plan(&too_many),
        Err(StemSepPlanError::TooManyBandRules(17))
    );
}

#[test]
fn digest_fnv1a64_is_deterministic_canonical_and_field_sensitive() {
    let mut base = default_stem_sep_plan(700);
    base.band_rules.push(StemBandRule {
        rule_id: 1,
        low_hz: 60.0,
        high_hz: 300.0,
        harmonic_bias: 0.0,
        mid_side_balance: 0.0,
        mask_exponent: 2.0,
        enabled: true,
    });
    let base_digest = compute_plan_digest_fnv1a64(&base);
    assert!(base_digest.is_ok());
    let Ok(expected) = base_digest else {
        return;
    };

    assert_eq!(compute_plan_digest_fnv1a64(&base), Ok(expected));

    let mut neg_zero = base.clone();
    neg_zero.band_rules[0].harmonic_bias = -0.0;
    neg_zero.band_rules[0].mid_side_balance = -0.0;
    assert_eq!(compute_plan_digest_fnv1a64(&neg_zero), Ok(expected));

    if let Ok(encoded) = encode_stem_sep_plan(&base)
        && let Ok(decoded) = decode_stem_sep_plan(&encoded)
    {
        assert_eq!(compute_plan_digest_fnv1a64(&decoded), Ok(expected));
    }

    let mut variants = Vec::new();
    let mut v1 = base.clone();
    v1.plan_id = 701;
    variants.push(v1);
    let mut v2 = base.clone();
    v2.mode = SeparationMode::MidSideOnly;
    variants.push(v2);
    let mut v3 = base.clone();
    v3.fft_size = 1024;
    v3.hop_size = 256;
    variants.push(v3);
    let mut v4 = base.clone();
    v4.harmonic_median_frames = 15;
    variants.push(v4);
    let mut v5 = base.clone();
    v5.percussive_median_bins = 15;
    variants.push(v5);
    let mut v6 = base.clone();
    v6.mask_curve = MaskCurveKind::SoftRatio;
    variants.push(v6);
    let mut v7 = base.clone();
    v7.mask_exponent = 2.5;
    variants.push(v7);
    let mut v8 = base.clone();
    v8.residual_floor_db = -54.0;
    variants.push(v8);
    let mut v9 = base.clone();
    v9.band_rules[0].enabled = false;
    variants.push(v9);

    for variant in variants {
        assert_ne!(compute_plan_digest_fnv1a64(&variant), Ok(expected));
    }
}

#[test]
fn dispatch_plan_covers_all_modes_lanes_and_bin_mapping() {
    let mut plan = default_stem_sep_plan(800);
    plan.fft_size = 1024;
    plan.hop_size = 256;
    plan.harmonic_median_frames = 11;
    plan.percussive_median_bins = 9;
    plan.residual_floor_db = -40.0;
    plan.band_rules.push(make_rule(1, 20.0, 200.0));
    plan.band_rules.push(make_rule(2, 10_000.0, 24_000.0));

    let expected_lanes = [
        (
            SeparationMode::HpssOnly,
            vec![StemLaneKind::HarmonicMid, StemLaneKind::PercussiveMid],
        ),
        (
            SeparationMode::MidSideOnly,
            vec![StemLaneKind::HarmonicMid, StemLaneKind::HarmonicSide],
        ),
        (
            SeparationMode::HpssAndMidSide,
            vec![
                StemLaneKind::HarmonicMid,
                StemLaneKind::HarmonicSide,
                StemLaneKind::PercussiveMid,
                StemLaneKind::PercussiveSide,
            ],
        ),
    ];

    for sample_rate_hz in [8_000_u32, 48_000_u32, 384_000_u32] {
        for (mode, lanes) in &expected_lanes {
            plan.mode = *mode;
            let cfg = HpssScheduleConfig {
                sample_rate_hz,
                total_frames: 2048,
                overlap_add_padding: false,
            };
            let result = build_hpss_dispatch_plan(&plan, cfg);
            assert!(result.is_ok());
            if let Ok(dispatch) = result {
                let d: HpssDispatchPlan = dispatch;
                assert_eq!(d.plan_id, 800);
                assert_eq!(d.mode, *mode);
                assert_eq!(d.active_lanes, *lanes);
                assert_eq!(d.fft_size, 1024);
                assert_eq!(d.hop_size, 256);
                assert_eq!(d.num_bins, 513);
                assert_eq!(d.harmonic_radius, 5);
                assert_eq!(d.percussive_radius, 4);
                assert_eq!(d.latency_samples, 1024 + 5 * 256);
                assert!((d.residual_floor_linear - 0.01).abs() < 1.0e-5);
                assert_eq!(d.band_dispatches.len(), 2);
                for band in d.band_dispatches {
                    let b: HpssBandDispatch = band;
                    assert!(b.start_bin <= b.end_bin);
                    assert!(b.end_bin < d.num_bins);
                    assert!(b.enabled);
                    assert!((b.harmonic_bias - 0.25).abs() < f32::EPSILON);
                    assert!((b.mid_side_balance - (-0.15)).abs() < f32::EPSILON);
                    assert!((b.mask_exponent - 2.0).abs() < f32::EPSILON);
                }
            }
        }
    }
}

#[test]
fn dispatch_plan_handles_short_signal_padding_determinism_and_errors() {
    let mut plan = default_stem_sep_plan(900);
    plan.fft_size = 512;
    plan.hop_size = 128;

    let short_no_pad = HpssScheduleConfig {
        sample_rate_hz: 44_100,
        total_frames: 1,
        overlap_add_padding: false,
    };
    let r1 = build_hpss_dispatch_plan(&plan, short_no_pad);
    let r2 = build_hpss_dispatch_plan(&plan, short_no_pad);
    assert_eq!(r1, r2);
    if let Ok(dispatch) = r1 {
        assert_eq!(dispatch.slices.len(), 1);
        let slice: HpssFrameSlice = dispatch.slices[0];
        assert_eq!(slice.frame_index, 0);
        assert_eq!(slice.start_sample, 0);
        assert_eq!(slice.end_sample, 1);
        assert_eq!(slice.valid_samples, 1);
        assert_eq!(slice.zero_pad_samples, 511);
    }

    let padded = HpssScheduleConfig {
        sample_rate_hz: 48_000,
        total_frames: 600,
        overlap_add_padding: true,
    };
    let padded_res = build_hpss_dispatch_plan(&plan, padded);
    assert!(padded_res.is_ok());
    if let Ok(dispatch) = padded_res {
        assert_eq!(dispatch.slices.len(), 5);
        assert_eq!(dispatch.slices[4].start_sample, 512);
        assert_eq!(dispatch.slices[4].valid_samples, 88);
        assert_eq!(dispatch.slices[4].zero_pad_samples, 424);
    }

    for bad_sr in [0_u32, 7_999_u32, 384_001_u32] {
        let cfg = HpssScheduleConfig {
            sample_rate_hz: bad_sr,
            total_frames: 512,
            overlap_add_padding: false,
        };
        assert_eq!(
            build_hpss_dispatch_plan(&plan, cfg),
            Err(StemSepPlanError::InvalidSampleRate(bad_sr))
        );
    }

    let empty = HpssScheduleConfig {
        sample_rate_hz: 48_000,
        total_frames: 0,
        overlap_add_padding: false,
    };
    assert_eq!(
        build_hpss_dispatch_plan(&plan, empty),
        Err(StemSepPlanError::EmptyAudioSignal)
    );

    plan.schema_version = 42;
    assert_eq!(
        build_hpss_dispatch_plan(&plan, short_no_pad),
        Err(StemSepPlanError::UnsupportedSchemaVersion(42))
    );
}

#[test]
fn soft_mask_pair_conserves_energy_and_handles_extreme_inputs() {
    let curves = [
        MaskCurveKind::WienerPower,
        MaskCurveKind::SoftRatio,
        MaskCurveKind::BinaryClamp,
    ];
    for curve in curves {
        let (mh, mp) = compute_soft_mask_pair(4.0, 1.0, 2.0, curve, -60.0);
        assert!(mh >= 0.0 && mp >= 0.0);
        assert!((mh + mp - 1.0).abs() < 1.0e-5);
        assert!(mh > mp);

        let (h_zero, p_zero) = compute_soft_mask_pair(0.0, 0.0, 2.0, curve, f32::NEG_INFINITY);
        assert_eq!((h_zero, p_zero), (0.0, 0.0));

        let (h_nan, p_nan) = compute_soft_mask_pair(
            f32::NAN,
            f32::NEG_INFINITY,
            f32::NAN,
            curve,
            f32::NAN,
        );
        assert!(h_nan.is_finite() && p_nan.is_finite());
        assert_eq!((h_nan, p_nan), (0.0, 0.0));
    }

    let (w_low, _) = compute_soft_mask_pair(3.0, 1.0, 1.0, MaskCurveKind::WienerPower, -96.0);
    let (w_high, _) = compute_soft_mask_pair(3.0, 1.0, 4.0, MaskCurveKind::WienerPower, -96.0);
    assert!(w_high > w_low);

    let (tie_w_h, tie_w_p) =
        compute_soft_mask_pair(0.0, 0.0, 2.0, MaskCurveKind::WienerPower, -60.0);
    assert!((tie_w_h - 0.5).abs() < 1.0e-5);
    assert!((tie_w_p - 0.5).abs() < 1.0e-5);

    let (tie_b_h, tie_b_p) =
        compute_soft_mask_pair(2.0, 2.0, 2.0, MaskCurveKind::BinaryClamp, -60.0);
    assert_eq!((tie_b_h, tie_b_p), (1.0, 0.0));
}

#[test]
fn chinese_copy_catalog_and_error_display_are_complete() {
    assert!(!UI_COPY_CATALOG.is_empty());
    for &(key, value) in UI_COPY_CATALOG {
        assert!(!key.is_empty());
        assert!(contains_cjk(value));
    }

    for mode in [
        SeparationMode::HpssOnly,
        SeparationMode::MidSideOnly,
        SeparationMode::HpssAndMidSide,
    ] {
        assert!(contains_cjk(separation_mode_label(mode)));
    }
    for lane in [
        StemLaneKind::HarmonicMid,
        StemLaneKind::HarmonicSide,
        StemLaneKind::PercussiveMid,
        StemLaneKind::PercussiveSide,
    ] {
        assert!(contains_cjk(stem_lane_label(lane)));
    }
    for curve in [
        MaskCurveKind::WienerPower,
        MaskCurveKind::SoftRatio,
        MaskCurveKind::BinaryClamp,
    ] {
        assert!(contains_cjk(mask_curve_label(curve)));
    }

    let errors = [
        StemSepPlanError::UnsupportedSchemaVersion(9),
        StemSepPlanError::InvalidFftSize(1000),
        StemSepPlanError::InvalidHopSize(333),
        StemSepPlanError::InvalidMedianWindow,
        StemSepPlanError::InvalidMaskExponent,
        StemSepPlanError::InvalidResidualFloor,
        StemSepPlanError::TooManyBandRules(17),
        StemSepPlanError::InvalidBandFrequencyRange(1),
        StemSepPlanError::InvalidBandWeight(2),
        StemSepPlanError::DuplicateBandRuleId(3),
        StemSepPlanError::OverlappingBandRules(4, 5),
        StemSepPlanError::InvalidSampleRate(100),
        StemSepPlanError::EmptyAudioSignal,
        StemSepPlanError::MalformedPayload,
    ];
    for err in errors {
        let rendered = format!("{err}");
        assert!(contains_cjk(&rendered));
    }
}
