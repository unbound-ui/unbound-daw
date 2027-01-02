use std::collections::{BTreeMap, BTreeSet};

use super::{
    CrossoverOrder, LfeBassSpecError, LfeSumPolicy, Lr4CrossoverSpec, MainSpeakerId, SummationMode,
    SurroundLayout, audit_signal_sum, db_to_linear, evaluate_plan, linear_to_db,
};

#[test]
fn lr4_analog_sum_is_unit_magnitude_across_spectrum() {
    let spec = Lr4CrossoverSpec::default_80hz(48_000.0);
    for freq in [20.0, 40.0, 60.0, 80.0, 120.0, 240.0, 1_000.0] {
        let sum = spec.analog_magnitude_sum(freq);
        assert!(sum.is_ok());
        if let Ok(val) = sum {
            assert!((val - 1.0).abs() < 1.0e-12);
        }
    }
}

#[test]
fn lr4_stage_design_reports_fourth_order_characteristics() {
    let spec = Lr4CrossoverSpec {
        crossover_hz: 80.0,
        sample_rate_hz: 48_000.0,
        order: CrossoverOrder::FourthOrderLinkwitzRiley,
    };
    let design = spec.design_stages();
    assert!(design.is_ok());
    if let Ok(d) = design {
        assert_eq!(d.cascade_stages, 2);
        assert!((d.slope_db_per_octave - 24.0).abs() < 1.0e-12);
        assert!((d.crossover_gain_db - (-6.020599913279624)).abs() < 1.0e-9);
        assert!((d.stage_q - core::f64::consts::FRAC_1_SQRT_2).abs() < 1.0e-12);
        assert!(d.lowpass_stage.b0.is_finite());
        assert!(d.highpass_stage.b0.is_finite());
    }
}

#[test]
fn coherent_and_uncorrelated_attenuation_match_closed_form() {
    let mut policy = LfeSumPolicy::cinema_default(SurroundLayout::Surround51, 48_000.0);
    policy.in_band_lfe_offset_db = 0.0;
    policy.include_direct_lfe_input = false;
    policy.enabled_channels = BTreeSet::from([
        MainSpeakerId::L,
        MainSpeakerId::R,
        MainSpeakerId::Ls,
        MainSpeakerId::Rs,
    ]);

    policy.summation_mode = SummationMode::Coherent;
    let coherent = evaluate_plan(&policy);
    assert!(coherent.is_ok());
    if let Ok(plan) = coherent {
        assert_eq!(plan.redirect_channel_count, 4);
        assert!((plan.sum_attenuation_db - (-12.041199826559248)).abs() < 1.0e-9);
        assert!((plan.worst_case_coherent_peak_db - 0.0).abs() < 1.0e-9);
    }

    policy.summation_mode = SummationMode::Uncorrelated;
    let uncorrelated = evaluate_plan(&policy);
    assert!(uncorrelated.is_ok());
    if let Ok(plan) = uncorrelated {
        assert_eq!(plan.redirect_channel_count, 4);
        assert!((plan.sum_attenuation_db - (-6.020599913279624)).abs() < 1.0e-9);
        assert!((plan.expected_uncorrelated_rms_db - 0.0).abs() < 1.0e-9);
    }
}

#[test]
fn cinema_lfe_offset_applies_negative_ten_db_compensation() {
    let policy = LfeSumPolicy::cinema_default(SurroundLayout::Atmos714, 48_000.0);
    let plan = evaluate_plan(&policy);
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        assert_eq!(p.redirect_channel_count, 7);
        assert!((p.lfe_playback_compensation_db - (-10.0)).abs() < 1.0e-12);
        assert!(!p.channel_gains_db.contains_key(&MainSpeakerId::Ltf));
        assert!(p.channel_gains_db.contains_key(&MainSpeakerId::C));
    }
}

#[test]
fn hybrid_mode_matches_endpoints_at_zero_and_one() {
    let mut policy = LfeSumPolicy::cinema_default(SurroundLayout::Surround51, 48_000.0);
    policy.summation_mode = SummationMode::Hybrid;
    policy.in_band_lfe_offset_db = 0.0;
    policy.include_direct_lfe_input = false;

    policy.coherence_factor = 0.0;
    let h0 = evaluate_plan(&policy);
    policy.summation_mode = SummationMode::Uncorrelated;
    let u = evaluate_plan(&policy);
    assert!(h0.is_ok() && u.is_ok());
    if let (Ok(p0), Ok(pu)) = (h0, u) {
        assert!((p0.sum_attenuation_db - pu.sum_attenuation_db).abs() < 1.0e-12);
    }

    policy.summation_mode = SummationMode::Hybrid;
    policy.coherence_factor = 1.0;
    let h1 = evaluate_plan(&policy);
    policy.summation_mode = SummationMode::Coherent;
    let c = evaluate_plan(&policy);
    assert!(h1.is_ok() && c.is_ok());
    if let (Ok(p1), Ok(pc)) = (h1, c) {
        assert!((p1.sum_attenuation_db - pc.sum_attenuation_db).abs() < 1.0e-12);
    }
}

#[test]
fn height_channels_are_included_only_when_requested() {
    let mut policy = LfeSumPolicy::cinema_default(SurroundLayout::Atmos916, 96_000.0);
    policy.enabled_channels = SurroundLayout::Atmos916.main_channels();
    policy.include_height_channels = false;
    let bed_only = evaluate_plan(&policy);
    assert!(bed_only.is_ok());
    if let Ok(p) = bed_only {
        assert_eq!(p.redirect_channel_count, 9);
    }

    policy.include_height_channels = true;
    let full = evaluate_plan(&policy);
    assert!(full.is_ok());
    if let Ok(p) = full {
        assert_eq!(p.redirect_channel_count, 15);
    }
}

#[test]
fn deterministic_fingerprint_is_stable_across_evaluations() {
    let policy = LfeSumPolicy::cinema_default(SurroundLayout::Atmos712, 48_000.0);
    let first = evaluate_plan(&policy);
    let second = evaluate_plan(&policy);
    assert!(first.is_ok() && second.is_ok());
    if let (Ok(p1), Ok(p2)) = (first, second) {
        assert_eq!(p1.deterministic_fingerprint, p2.deterministic_fingerprint);
        assert_ne!(p1.deterministic_fingerprint, 0);
    }
}

#[test]
fn audit_signal_sum_flags_headroom_violation() {
    let mut policy = LfeSumPolicy::cinema_default(SurroundLayout::Stereo21, 48_000.0);
    policy.summation_mode = SummationMode::Coherent;
    policy.in_band_lfe_offset_db = 0.0;
    policy.include_direct_lfe_input = true;
    let plan = evaluate_plan(&policy);
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        let levels = BTreeMap::from([(MainSpeakerId::L, 1.0), (MainSpeakerId::R, 1.0)]);
        let audit = audit_signal_sum(&p, &levels, 0.5, -1.0);
        assert!(audit.is_ok());
        if let Ok(a) = audit {
            assert_eq!(a.active_redirect_channels, 2);
            assert!(a.exceeds_ceiling);
            assert!(a.headroom_margin_db < 0.0);
        }
    }
}

#[test]
fn validation_rejects_invalid_inputs_with_zh_messages() {
    let mut bad = LfeSumPolicy::cinema_default(SurroundLayout::Surround51, 48_000.0);
    bad.crossover.crossover_hz = 25.0;
    let err = evaluate_plan(&bad);
    assert_eq!(err, Err(LfeBassSpecError::InvalidCrossoverFrequency));
    if let Err(e) = err {
        assert!(!e.message_zh().is_empty());
    }

    let mut bad_ch = LfeSumPolicy::cinema_default(SurroundLayout::Stereo21, 48_000.0);
    bad_ch.enabled_channels.insert(MainSpeakerId::C);
    assert_eq!(
        evaluate_plan(&bad_ch),
        Err(LfeBassSpecError::ChannelNotInLayout {
            channel: MainSpeakerId::C
        })
    );

    let mut nan_policy = LfeSumPolicy::cinema_default(SurroundLayout::Stereo21, 48_000.0);
    nan_policy.coherence_factor = f64::NAN;
    assert_eq!(
        evaluate_plan(&nan_policy),
        Err(LfeBassSpecError::NonFiniteValue {
            field: "coherence_factor"
        })
    );
}

#[test]
fn db_and_linear_round_trip() {
    let v = -6.5;
    let lin = db_to_linear(v);
    assert!((linear_to_db(lin) - v).abs() < 1.0e-12);
}
