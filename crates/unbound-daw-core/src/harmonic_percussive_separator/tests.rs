use super::codec::{compute_plan_digest_fnv1a64, decode_stem_sep_plan, encode_stem_sep_plan};
use super::copy::{UI_COPY_CATALOG, mask_curve_label, separation_mode_label, stem_lane_label};
use super::error::StemSepPlanError;
use super::model::{
    MAX_BAND_RULES, MaskCurveKind, STEM_SEP_PLAN_SCHEMA_VERSION, SeparationMode, StemBandRule,
    StemLaneKind, default_stem_sep_plan,
};
use super::scheduler::{HpssScheduleConfig, build_hpss_dispatch_plan, compute_soft_mask_pair};
use super::validate::validate_stem_sep_plan;

fn make_rule(id: u32, low_hz: f32, high_hz: f32) -> StemBandRule {
    StemBandRule {
        rule_id: id,
        low_hz,
        high_hz,
        harmonic_bias: 0.25,
        mid_side_balance: -0.1,
        mask_exponent: 2.0,
        enabled: true,
    }
}

#[test]
fn default_plan_is_valid_and_matches_schema() {
    let plan = default_stem_sep_plan(42);
    assert_eq!(plan.schema_version, STEM_SEP_PLAN_SCHEMA_VERSION);
    assert_eq!(plan.plan_id, 42);
    assert_eq!(validate_stem_sep_plan(&plan), Ok(()));
}

#[test]
fn validate_rejects_unsupported_schema_version() {
    let mut plan = default_stem_sep_plan(1);
    plan.schema_version = 9;
    assert_eq!(
        validate_stem_sep_plan(&plan),
        Err(StemSepPlanError::UnsupportedSchemaVersion(9))
    );
}

#[test]
fn validate_rejects_invalid_fft_and_hop_sizes() {
    let mut plan = default_stem_sep_plan(2);
    plan.fft_size = 1000;
    assert_eq!(
        validate_stem_sep_plan(&plan),
        Err(StemSepPlanError::InvalidFftSize(1000))
    );

    plan.fft_size = 2048;
    plan.hop_size = 128;
    assert_eq!(
        validate_stem_sep_plan(&plan),
        Err(StemSepPlanError::InvalidHopSize(128))
    );

    plan.hop_size = 300;
    assert_eq!(
        validate_stem_sep_plan(&plan),
        Err(StemSepPlanError::InvalidHopSize(300))
    );

    plan.hop_size = 2048;
    assert_eq!(
        validate_stem_sep_plan(&plan),
        Err(StemSepPlanError::InvalidHopSize(2048))
    );
}

#[test]
fn validate_rejects_even_or_out_of_range_median_windows() {
    let mut plan = default_stem_sep_plan(3);
    plan.harmonic_median_frames = 16;
    assert_eq!(
        validate_stem_sep_plan(&plan),
        Err(StemSepPlanError::InvalidMedianWindow)
    );

    plan.harmonic_median_frames = 1;
    assert_eq!(
        validate_stem_sep_plan(&plan),
        Err(StemSepPlanError::InvalidMedianWindow)
    );

    plan.harmonic_median_frames = 17;
    plan.percussive_median_bins = 33;
    assert_eq!(
        validate_stem_sep_plan(&plan),
        Err(StemSepPlanError::InvalidMedianWindow)
    );
}

#[test]
fn validate_rejects_out_of_range_and_non_finite_mask_and_floor() {
    let mut plan = default_stem_sep_plan(4);
    plan.mask_exponent = 0.2;
    assert_eq!(
        validate_stem_sep_plan(&plan),
        Err(StemSepPlanError::InvalidMaskExponent)
    );
    plan.mask_exponent = f32::NAN;
    assert_eq!(
        validate_stem_sep_plan(&plan),
        Err(StemSepPlanError::InvalidMaskExponent)
    );

    plan.mask_exponent = 2.0;
    plan.residual_floor_db = -100.0;
    assert_eq!(
        validate_stem_sep_plan(&plan),
        Err(StemSepPlanError::InvalidResidualFloor)
    );
    plan.residual_floor_db = f32::INFINITY;
    assert_eq!(
        validate_stem_sep_plan(&plan),
        Err(StemSepPlanError::InvalidResidualFloor)
    );
}

#[test]
fn validate_rejects_too_many_band_rules() {
    let mut plan = default_stem_sep_plan(5);
    for idx in 0..=MAX_BAND_RULES {
        let low = 40.0 + idx as f32 * 500.0;
        let high = low + 400.0;
        plan.band_rules.push(make_rule(idx as u32 + 1, low, high));
    }
    assert_eq!(
        validate_stem_sep_plan(&plan),
        Err(StemSepPlanError::TooManyBandRules(MAX_BAND_RULES + 1))
    );
}

#[test]
fn validate_rejects_invalid_band_range_and_weights() {
    let mut plan = default_stem_sep_plan(6);
    plan.band_rules.push(make_rule(10, 10.0, 200.0));
    assert_eq!(
        validate_stem_sep_plan(&plan),
        Err(StemSepPlanError::InvalidBandFrequencyRange(10))
    );

    plan.band_rules.clear();
    let mut bad_weight = make_rule(11, 100.0, 300.0);
    bad_weight.harmonic_bias = 1.5;
    plan.band_rules.push(bad_weight);
    assert_eq!(
        validate_stem_sep_plan(&plan),
        Err(StemSepPlanError::InvalidBandWeight(11))
    );
}

#[test]
fn validate_rejects_duplicate_ids_and_overlapping_bands() {
    let mut plan = default_stem_sep_plan(7);
    plan.band_rules.push(make_rule(1, 60.0, 200.0));
    plan.band_rules.push(make_rule(1, 250.0, 600.0));
    assert_eq!(
        validate_stem_sep_plan(&plan),
        Err(StemSepPlanError::DuplicateBandRuleId(1))
    );

    plan.band_rules.clear();
    plan.band_rules.push(make_rule(1, 60.0, 300.0));
    plan.band_rules.push(make_rule(2, 200.0, 500.0));
    assert_eq!(
        validate_stem_sep_plan(&plan),
        Err(StemSepPlanError::OverlappingBandRules(1, 2))
    );
}

#[test]
fn codec_round_trip_empty_single_and_max_bands() {
    let empty_plan = default_stem_sep_plan(100);
    let encoded_empty = encode_stem_sep_plan(&empty_plan);
    assert!(encoded_empty.is_ok());
    if let Ok(raw) = encoded_empty {
        assert_eq!(decode_stem_sep_plan(&raw), Ok(empty_plan));
    }

    let mut single_plan = default_stem_sep_plan(101);
    single_plan.mode = SeparationMode::HpssOnly;
    single_plan.mask_curve = MaskCurveKind::SoftRatio;
    single_plan.band_rules.push(make_rule(7, 120.0, 1200.0));
    let encoded_single = encode_stem_sep_plan(&single_plan);
    assert!(encoded_single.is_ok());
    if let Ok(raw) = encoded_single {
        assert_eq!(decode_stem_sep_plan(&raw), Ok(single_plan));
    }

    let mut max_plan = default_stem_sep_plan(102);
    max_plan.mask_curve = MaskCurveKind::BinaryClamp;
    for idx in 0..MAX_BAND_RULES {
        let low = 40.0 + idx as f32 * 1000.0;
        let high = low + 800.0;
        max_plan
            .band_rules
            .push(make_rule(idx as u32 + 1, low, high));
    }
    let encoded_max = encode_stem_sep_plan(&max_plan);
    assert!(encoded_max.is_ok());
    if let Ok(raw) = encoded_max {
        assert_eq!(decode_stem_sep_plan(&raw), Ok(max_plan));
    }
}

#[test]
fn codec_rejects_malformed_duplicate_and_unknown_fields() {
    assert_eq!(
        decode_stem_sep_plan(""),
        Err(StemSepPlanError::MalformedPayload)
    );
    assert_eq!(
        decode_stem_sep_plan("not_a_kv_pair"),
        Err(StemSepPlanError::MalformedPayload)
    );

    let plan = default_stem_sep_plan(200);
    if let Ok(raw) = encode_stem_sep_plan(&plan) {
        let dup = format!("{raw}plan_id=999\n");
        assert_eq!(
            decode_stem_sep_plan(&dup),
            Err(StemSepPlanError::MalformedPayload)
        );
        let extra = format!("{raw}unknown_field=123\n");
        assert_eq!(
            decode_stem_sep_plan(&extra),
            Err(StemSepPlanError::MalformedPayload)
        );
    } else {
        assert!(false);
    }
}

#[test]
fn digest_is_deterministic_and_sensitive_to_changes() {
    let mut plan_a = default_stem_sep_plan(300);
    plan_a.band_rules.push(make_rule(1, 50.0, 200.0));
    plan_a.band_rules.push(make_rule(2, 200.0, 1000.0));

    let plan_b = plan_a.clone();
    let digest_a = compute_plan_digest_fnv1a64(&plan_a);
    let digest_b = compute_plan_digest_fnv1a64(&plan_b);
    assert_eq!(digest_a, digest_b);

    let mut plan_c = plan_a.clone();
    plan_c.mask_exponent = 3.0;
    let digest_c = compute_plan_digest_fnv1a64(&plan_c);
    assert_ne!(digest_a, digest_c);
}

#[test]
fn dispatch_plan_generates_expected_slices_and_latency() {
    let plan = default_stem_sep_plan(400);
    let config = HpssScheduleConfig {
        sample_rate_hz: 48_000,
        total_frames: 4096,
        overlap_add_padding: false,
    };
    let dispatch = build_hpss_dispatch_plan(&plan, config);
    assert!(dispatch.is_ok());
    if let Ok(d) = dispatch {
        assert_eq!(d.fft_size, 2048);
        assert_eq!(d.hop_size, 512);
        assert_eq!(d.num_bins, 1025);
        assert_eq!(d.harmonic_radius, 8);
        assert_eq!(d.percussive_radius, 8);
        assert_eq!(d.latency_samples, 2048 + 8 * 512);
        assert_eq!(d.slices.len(), 5);
        assert_eq!(d.slices[0].start_sample, 0);
        assert_eq!(d.slices[0].valid_samples, 2048);
        assert_eq!(d.slices[4].start_sample, 2048);
        assert_eq!(d.slices[4].end_sample, 4096);
    }
}

#[test]
fn dispatch_plan_maps_active_lanes_and_frequency_bins() {
    let mut plan = default_stem_sep_plan(401);
    plan.mode = SeparationMode::HpssOnly;
    plan.band_rules.push(make_rule(10, 100.0, 1000.0));
    let config = HpssScheduleConfig {
        sample_rate_hz: 48_000,
        total_frames: 2048,
        overlap_add_padding: true,
    };
    let dispatch = build_hpss_dispatch_plan(&plan, config);
    assert!(dispatch.is_ok());
    if let Ok(d) = dispatch {
        assert_eq!(
            d.active_lanes,
            vec![StemLaneKind::HarmonicMid, StemLaneKind::PercussiveMid]
        );
        assert_eq!(d.band_dispatches.len(), 1);
        assert_eq!(d.band_dispatches[0].rule_id, 10);
        assert!(d.band_dispatches[0].start_bin < d.band_dispatches[0].end_bin);
    }

    plan.mode = SeparationMode::HpssAndMidSide;
    let combined = build_hpss_dispatch_plan(&plan, config);
    assert!(combined.is_ok());
    if let Ok(d) = combined {
        assert_eq!(d.active_lanes.len(), 4);
    }
}

#[test]
fn dispatch_plan_rejects_invalid_sample_rate_and_empty_signal() {
    let plan = default_stem_sep_plan(402);
    let bad_sr = HpssScheduleConfig {
        sample_rate_hz: 1000,
        total_frames: 1024,
        overlap_add_padding: false,
    };
    assert_eq!(
        build_hpss_dispatch_plan(&plan, bad_sr),
        Err(StemSepPlanError::InvalidSampleRate(1000))
    );

    let empty = HpssScheduleConfig {
        sample_rate_hz: 44_100,
        total_frames: 0,
        overlap_add_padding: false,
    };
    assert_eq!(
        build_hpss_dispatch_plan(&plan, empty),
        Err(StemSepPlanError::EmptyAudioSignal)
    );
}

#[test]
fn soft_mask_pair_conserves_energy_and_sanitizes_non_finite() {
    for curve in [
        MaskCurveKind::WienerPower,
        MaskCurveKind::SoftRatio,
        MaskCurveKind::BinaryClamp,
    ] {
        let (mh, mp) = compute_soft_mask_pair(3.0, 1.0, 2.0, curve, -60.0);
        assert!(mh >= 0.0 && mp >= 0.0);
        assert!(mh + mp <= 1.0 + 1.0e-6);
        assert!(mh >= mp);
    }

    let (nh, np) = compute_soft_mask_pair(
        f32::NAN,
        f32::INFINITY,
        f32::NAN,
        MaskCurveKind::WienerPower,
        -60.0,
    );
    assert!(nh.is_finite() && np.is_finite());
    assert!(nh >= 0.0 && np >= 0.0);
    assert!(nh + np <= 1.0 + 1.0e-6);
}

#[test]
fn chinese_copy_catalog_is_complete_and_non_empty() {
    assert!(!UI_COPY_CATALOG.is_empty());
    for &(key, value) in UI_COPY_CATALOG {
        assert!(!key.is_empty());
        assert!(!value.is_empty());
        assert!(
            value
                .chars()
                .any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c))
        );
    }
    assert!(!separation_mode_label(SeparationMode::HpssAndMidSide).is_empty());
    assert!(!stem_lane_label(StemLaneKind::HarmonicMid).is_empty());
    assert!(!mask_curve_label(MaskCurveKind::WienerPower).is_empty());
    let msg = format!("{}", StemSepPlanError::InvalidMedianWindow);
    assert!(msg.contains("奇数"));
}
