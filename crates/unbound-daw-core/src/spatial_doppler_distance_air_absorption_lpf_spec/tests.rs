use super::{
    AirAbsorptionConfig, AirAbsorptionLpfMode, AtmosphereCondition, BinauralDistanceTag,
    ChannelDopplerSpec, DistanceAttenuationModel, DopplerAirAbsorptionError, DopplerConfig,
    ListenerMotionState, SourceMotionState, SpatialDopplerAirAbsorptionPlan, Vec3M,
    commercial_rt_budget_for, compute_air_absorption_cutoff_hz, compute_air_absorption_db_per_m,
    compute_biquad_butterworth_lpf, compute_doppler_pitch_ratio, compute_one_pole_lpf_coeff,
    compute_propagation_delay, compute_speed_of_sound_mps, default_reference_distance_m,
    default_speed_of_sound_mps, estimate_biquad_magnitude_db, evaluate_plan, max_active_channels,
    sanitize_f64, standard_band_freqs_hz, validate_rt_budget,
};
use std::collections::{BTreeMap, BTreeSet};

fn sample_plan() -> SpatialDopplerAirAbsorptionPlan {
    let mut channels = BTreeMap::new();
    let mut active_channel_ids = BTreeSet::new();
    channels.insert(
        1,
        ChannelDopplerSpec {
            channel_id: 1,
            source: SourceMotionState {
                position_m: Vec3M::new(0.0, 10.0, 0.0),
                velocity_mps: Vec3M::new(0.0, -20.0, 0.0),
                binaural_distance_tag: BinauralDistanceTag::Mid,
            },
            prev_delay_samples: None,
        },
    );
    channels.insert(
        2,
        ChannelDopplerSpec {
            channel_id: 2,
            source: SourceMotionState {
                position_m: Vec3M::new(30.0, 40.0, 0.0),
                velocity_mps: Vec3M::new(10.0, 15.0, 0.0),
                binaural_distance_tag: BinauralDistanceTag::Far,
            },
            prev_delay_samples: Some(6_900.0),
        },
    );
    active_channel_ids.insert(1);
    active_channel_ids.insert(2);
    SpatialDopplerAirAbsorptionPlan {
        atmosphere: AtmosphereCondition::standard(),
        doppler: DopplerConfig::default_music(),
        air_absorption: AirAbsorptionConfig::default_natural(),
        distance_model: DistanceAttenuationModel::InverseDistanceClamped,
        rolloff: 1.0,
        ref_distance_m: default_reference_distance_m(),
        max_distance_m: 200.0,
        sample_rate_hz: 48_000.0,
        block_frames: 128,
        listener: ListenerMotionState::at_origin(),
        channels,
        active_channel_ids,
    }
}

#[test]
fn sanitize_flushes_denormals_and_negative_zero() {
    assert_eq!(sanitize_f64(-0.0), 0.0);
    assert!(sanitize_f64(-0.0).is_sign_positive());
    assert_eq!(sanitize_f64(1.0e-25), 0.0);
    assert_eq!(sanitize_f64(f64::NAN), 0.0);
    assert_eq!(sanitize_f64(f64::INFINITY), 0.0);
    assert!((sanitize_f64(0.5) - 0.5).abs() < 1.0e-12);
}

#[test]
fn speed_of_sound_increases_with_temperature() {
    let cold = AtmosphereCondition {
        temperature_c: 0.0,
        relative_humidity_pct: 50.0,
        pressure_kpa: 101.325,
    };
    let warm = AtmosphereCondition {
        temperature_c: 30.0,
        relative_humidity_pct: 50.0,
        pressure_kpa: 101.325,
    };
    let c_cold = compute_speed_of_sound_mps(&cold);
    let c_warm = compute_speed_of_sound_mps(&warm);
    assert!(c_cold.is_ok());
    assert!(c_warm.is_ok());
    if let (Ok(v_cold), Ok(v_warm)) = (c_cold, c_warm) {
        assert!(v_warm > v_cold);
        assert!((v_cold - 331.3).abs() < 1.0);
    }
    assert!((default_speed_of_sound_mps() - 343.0).abs() < 1.0e-9);
}

#[test]
fn air_absorption_grows_with_frequency() {
    let atm = AtmosphereCondition::standard();
    let bands = standard_band_freqs_hz();
    let mut prev = -1.0;
    for freq in bands {
        let res = compute_air_absorption_db_per_m(&atm, freq);
        assert!(res.is_ok());
        if let Ok(alpha) = res {
            assert!(alpha >= prev);
            prev = alpha;
        }
    }
}

#[test]
fn air_absorption_cutoff_decreases_with_distance() {
    let atm = AtmosphereCondition::standard();
    let cfg = AirAbsorptionConfig::default_natural();
    let near = compute_air_absorption_cutoff_hz(2.0, &atm, &cfg, 48_000.0);
    let far = compute_air_absorption_cutoff_hz(120.0, &atm, &cfg, 48_000.0);
    assert!(near.is_ok());
    assert!(far.is_ok());
    if let (Ok(fc_near), Ok(fc_far)) = (near, far) {
        assert!(fc_near >= fc_far);
        assert!(fc_far < 12_000.0);
    }
}

#[test]
fn air_absorption_off_keeps_max_cutoff() {
    let atm = AtmosphereCondition::standard();
    let cfg = AirAbsorptionConfig {
        mode: AirAbsorptionLpfMode::Off,
        ..AirAbsorptionConfig::default_natural()
    };
    let cutoff = compute_air_absorption_cutoff_hz(200.0, &atm, &cfg, 48_000.0);
    assert!(cutoff.is_ok());
    if let Ok(fc) = cutoff {
        assert!((fc - 20_000.0).abs() < 1.0e-6);
    }
}

#[test]
fn doppler_approaching_and_receding() {
    let lst = ListenerMotionState::at_origin();
    let cfg = DopplerConfig::default_music();
    let approaching = SourceMotionState {
        position_m: Vec3M::new(0.0, 20.0, 0.0),
        velocity_mps: Vec3M::new(0.0, -34.3, 0.0),
        binaural_distance_tag: BinauralDistanceTag::Mid,
    };
    let receding = SourceMotionState {
        position_m: Vec3M::new(0.0, 20.0, 0.0),
        velocity_mps: Vec3M::new(0.0, 34.3, 0.0),
        binaural_distance_tag: BinauralDistanceTag::Mid,
    };
    let r_app = compute_doppler_pitch_ratio(&lst, &approaching, 343.0, &cfg);
    let r_rec = compute_doppler_pitch_ratio(&lst, &receding, 343.0, &cfg);
    assert!(r_app.is_ok());
    assert!(r_rec.is_ok());
    if let (Ok((p_app, _, _, is_app)), Ok((p_rec, _, _, is_rec_app))) = (r_app, r_rec) {
        assert!(is_app);
        assert!(!is_rec_app);
        assert!(p_app > 1.0);
        assert!(p_rec < 1.0);
    }
}

#[test]
fn doppler_clamps_supersonic_relative_velocity() {
    let lst = ListenerMotionState::at_origin();
    let cfg = DopplerConfig::default_music();
    let supersonic = SourceMotionState {
        position_m: Vec3M::new(0.0, 10.0, 0.0),
        velocity_mps: Vec3M::new(0.0, -500.0, 0.0),
        binaural_distance_tag: BinauralDistanceTag::Near,
    };
    let res = compute_doppler_pitch_ratio(&lst, &supersonic, 343.0, &cfg);
    assert!(res.is_ok());
    if let Ok((ratio, _, _, is_app)) = res {
        assert!(is_app);
        assert!(ratio <= cfg.max_pitch_ratio + 1.0e-9);
    }
}

#[test]
fn propagation_delay_respects_slew_limit() {
    let res = compute_propagation_delay(100.0, 343.0, 48_000.0, Some(1_000.0), 64.0);
    assert!(res.is_ok());
    if let Ok((_, target, clamped)) = res {
        assert!(target > 13_000.0);
        assert!((clamped - 1_064.0).abs() < 1.0e-6);
    }
}

#[test]
fn distance_attenuation_models_are_monotonic() {
    let models = [
        DistanceAttenuationModel::InverseDistance,
        DistanceAttenuationModel::InverseDistanceClamped,
        DistanceAttenuationModel::Linear,
        DistanceAttenuationModel::Exponential,
    ];
    for model in models {
        let g1 = model.compute_gain(1.0, 1.0, 100.0, 1.0);
        let g2 = model.compute_gain(20.0, 1.0, 100.0, 1.0);
        let g3 = model.compute_gain(80.0, 1.0, 100.0, 1.0);
        assert!(g1.is_ok());
        assert!(g2.is_ok());
        assert!(g3.is_ok());
        if let (Ok(v1), Ok(v2), Ok(v3)) = (g1, g2, g3) {
            assert!(v1 >= v2 && v2 >= v3);
        }
    }
}

#[test]
fn one_pole_and_biquad_lpf_are_stable() {
    let alpha = compute_one_pole_lpf_coeff(4_000.0, 48_000.0);
    assert!(alpha.is_ok());
    if let Ok(a) = alpha {
        assert!(a > 0.0 && a < 1.0);
    }
    let bq = compute_biquad_butterworth_lpf(2_000.0, 48_000.0);
    assert!(bq.is_ok());
    if let Ok(coeffs) = bq {
        assert!(coeffs.is_stable());
        let dc = estimate_biquad_magnitude_db(&coeffs, 10.0, 48_000.0);
        let fc = estimate_biquad_magnitude_db(&coeffs, 2_000.0, 48_000.0);
        let hi = estimate_biquad_magnitude_db(&coeffs, 16_000.0, 48_000.0);
        assert!(dc.is_ok());
        assert!(fc.is_ok());
        assert!(hi.is_ok());
        if let (Ok(m_dc), Ok(m_fc), Ok(m_hi)) = (dc, fc, hi) {
            assert!(m_dc.abs() < 0.1);
            assert!((m_fc + 3.0103).abs() < 0.25);
            assert!(m_hi < -25.0);
        }
    }
}

#[test]
fn evaluate_plan_is_deterministic() {
    let plan = sample_plan();
    let s1 = evaluate_plan(&plan);
    let s2 = evaluate_plan(&plan);
    assert!(s1.is_ok());
    assert!(s2.is_ok());
    if let (Ok(snap1), Ok(snap2)) = (s1, s2) {
        assert_eq!(snap1.fingerprint_fnv1a_64, snap2.fingerprint_fnv1a_64);
        assert_eq!(snap1.results.len(), 2);
        let keys: Vec<u32> = snap1.results.keys().copied().collect();
        assert_eq!(keys, vec![1, 2]);
        if let (Some(ch1), Some(ch2)) = (snap1.results.get(&1), snap1.results.get(&2)) {
            assert!(ch1.is_approaching);
            assert!(!ch2.is_approaching);
            assert!(ch1.air_cutoff_hz >= ch2.air_cutoff_hz);
        }
    }
}

#[test]
fn evaluate_plan_rejects_empty_and_unknown_channel() {
    let mut empty_plan = sample_plan();
    empty_plan.active_channel_ids.clear();
    let err = evaluate_plan(&empty_plan);
    assert_eq!(err, Err(DopplerAirAbsorptionError::EmptyChannelMap));
    if let Err(e) = err {
        assert!(e.message_zh().contains("为空"));
    }

    let mut missing_plan = sample_plan();
    missing_plan.active_channel_ids.insert(99);
    let err2 = evaluate_plan(&missing_plan);
    assert_eq!(
        err2,
        Err(DopplerAirAbsorptionError::UnknownChannelId { channel_id: 99 })
    );
    if let Err(e) = err2 {
        assert!(e.message_zh().contains("99"));
    }
}

#[test]
fn evaluate_plan_rejects_channel_limit_exceeded() {
    let mut plan = sample_plan();
    for id in 0..=(max_active_channels() as u32) {
        plan.active_channel_ids.insert(id);
    }
    let err = evaluate_plan(&plan);
    assert!(matches!(
        err,
        Err(DopplerAirAbsorptionError::ChannelLimitExceeded { .. })
    ));
}

#[test]
fn nan_inputs_return_chinese_error() {
    let bad_atm = AtmosphereCondition {
        temperature_c: f64::NAN,
        relative_humidity_pct: 50.0,
        pressure_kpa: 101.325,
    };
    let err = compute_speed_of_sound_mps(&bad_atm);
    assert!(matches!(
        err,
        Err(DopplerAirAbsorptionError::NonFiniteValue { .. })
    ));
    if let Err(e) = err {
        assert!(e.message_zh().contains("非有限数值"));
    }
}

#[test]
fn commercial_rt_budget_matches_rfc_table() {
    let b1 = commercial_rt_budget_for(48_000, 128);
    let b2 = commercial_rt_budget_for(48_000, 64);
    let b3 = commercial_rt_budget_for(96_000, 128);
    let b4 = commercial_rt_budget_for(96_000, 64);
    assert!(b1.is_ok() && b2.is_ok() && b3.is_ok() && b4.is_ok());
    if let (Ok(r1), Ok(r2), Ok(r3), Ok(r4)) = (b1, b2, b3, b4) {
        assert_eq!(r1.callback_period_us, 2_667);
        assert_eq!(r1.spatial_subsystem_budget_us, 933);
        assert_eq!(r1.doppler_air_budget_us, 203);
        assert_eq!(r2.doppler_air_budget_us, 101);
        assert_eq!(r3.doppler_air_budget_us, 101);
        assert_eq!(r4.callback_period_us, 667);
        assert_eq!(r4.doppler_air_budget_us, 50);
        assert!(validate_rt_budget(49, &r4).is_ok());
        let over = validate_rt_budget(51, &r4);
        assert!(matches!(
            over,
            Err(DopplerAirAbsorptionError::RtBudgetExceeded { .. })
        ));
    }
}
