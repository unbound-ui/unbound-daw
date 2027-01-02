use super::{
    BallisticsCurve, BallisticsError, DetectorMode, EnvelopeBallisticsConfig, MonoEnvelopeFollower,
    StereoEnvelopeFollower, StereoLinkMode, blend_detectors, compute_crest_factor_db,
    compute_time_coeff, db_to_linear_clamped, linear_to_db_floor, sanitize_sample,
};

const SAMPLE_RATE: f64 = 48_000.0;

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    let diff = if a >= b { a - b } else { b - a };
    diff <= tol
}

#[test]
fn config_presets_are_valid() {
    assert!(
        EnvelopeBallisticsConfig::default_master_bus(SAMPLE_RATE)
            .validate()
            .is_ok()
    );
    assert!(
        EnvelopeBallisticsConfig::default_transient_peak(SAMPLE_RATE)
            .validate()
            .is_ok()
    );
    assert!(
        EnvelopeBallisticsConfig::default_vocal_rms(SAMPLE_RATE)
            .validate()
            .is_ok()
    );
}

#[test]
fn config_validation_rejects_invalid_fields() {
    let mut cfg = EnvelopeBallisticsConfig::default_master_bus(SAMPLE_RATE);

    cfg.sample_rate_hz = 1_000.0;
    assert_eq!(cfg.validate(), Err(BallisticsError::InvalidSampleRate));
    cfg.sample_rate_hz = SAMPLE_RATE;

    cfg.attack_ms = 0.0;
    assert_eq!(cfg.validate(), Err(BallisticsError::InvalidAttackTime));
    cfg.attack_ms = 10.0;

    cfg.release_ms = 9_999.0;
    assert_eq!(cfg.validate(), Err(BallisticsError::InvalidReleaseTime));
    cfg.release_ms = 120.0;

    cfg.hold_ms = -1.0;
    assert_eq!(cfg.validate(), Err(BallisticsError::InvalidHoldTime));
    cfg.hold_ms = 4.0;

    cfg.rms_window_ms = 0.1;
    assert_eq!(cfg.validate(), Err(BallisticsError::InvalidRmsWindow));
    cfg.rms_window_ms = 25.0;

    cfg.hybrid_blend = 1.5;
    assert_eq!(cfg.validate(), Err(BallisticsError::InvalidHybridBlend));
    cfg.hybrid_blend = 0.55;

    cfg.stereo_link_amount = -0.2;
    assert_eq!(cfg.validate(), Err(BallisticsError::InvalidStereoLink));
    cfg.stereo_link_amount = 0.85;

    cfg.auto_release_depth = 2.0;
    assert_eq!(
        cfg.validate(),
        Err(BallisticsError::InvalidAutoReleaseDepth)
    );
    cfg.auto_release_depth = 0.35;

    cfg.crest_compensation_db = 20.0;
    assert_eq!(
        cfg.validate(),
        Err(BallisticsError::InvalidCrestCompensation)
    );
    cfg.crest_compensation_db = 0.0;

    cfg.knee_width_db = 30.0;
    assert_eq!(cfg.validate(), Err(BallisticsError::InvalidKneeWidth));
    cfg.knee_width_db = 4.0;

    cfg.floor_db = -10.0;
    assert_eq!(cfg.validate(), Err(BallisticsError::InvalidFloorDb));
}

#[test]
fn error_messages_are_non_empty_chinese() {
    let errors = [
        BallisticsError::InvalidSampleRate,
        BallisticsError::InvalidAttackTime,
        BallisticsError::InvalidReleaseTime,
        BallisticsError::InvalidHoldTime,
        BallisticsError::InvalidRmsWindow,
        BallisticsError::InvalidHybridBlend,
        BallisticsError::InvalidStereoLink,
        BallisticsError::InvalidAutoReleaseDepth,
        BallisticsError::InvalidCrestCompensation,
        BallisticsError::InvalidKneeWidth,
        BallisticsError::InvalidFloorDb,
        BallisticsError::InvalidInputSample,
        BallisticsError::BufferLengthMismatch,
        BallisticsError::EmptyBuffer,
    ];
    for err in errors {
        let msg = err.message();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}

#[test]
fn db_and_linear_helpers_roundtrip() {
    assert!(approx_eq(db_to_linear_clamped(0.0), 1.0, 1.0e-12));
    assert!(approx_eq(db_to_linear_clamped(-20.0), 0.1, 1.0e-12));
    assert!(approx_eq(db_to_linear_clamped(6.020_599_913), 2.0, 1.0e-6));
    assert!(approx_eq(linear_to_db_floor(1.0, -120.0), 0.0, 1.0e-10));
    assert!(approx_eq(linear_to_db_floor(0.1, -120.0), -20.0, 1.0e-10));
    assert_eq!(linear_to_db_floor(0.0, -120.0), -120.0);
    assert_eq!(linear_to_db_floor(f64::NAN, -96.0), -96.0);
}

#[test]
fn time_coeff_and_crest_factor_behave_correctly() {
    let c_fast = compute_time_coeff(1.0, SAMPLE_RATE);
    let c_slow = compute_time_coeff(100.0, SAMPLE_RATE);
    assert!(c_fast > 0.0 && c_fast < c_slow && c_slow < 1.0);
    assert_eq!(compute_time_coeff(0.0, SAMPLE_RATE), 0.0);

    let sine_crest = compute_crest_factor_db(1.0, core::f64::consts::FRAC_1_SQRT_2);
    assert!(approx_eq(sine_crest, 3.0103, 0.01));
    assert_eq!(compute_crest_factor_db(0.0, 0.0), 0.0);
}

#[test]
fn detector_modes_blend_as_expected() {
    assert!(approx_eq(
        blend_detectors(1.0, 0.5, 0.5, DetectorMode::Peak),
        1.0,
        1.0e-12
    ));
    assert!(approx_eq(
        blend_detectors(1.0, 0.5, 0.5, DetectorMode::Rms),
        0.5,
        1.0e-12
    ));
    assert!(approx_eq(
        blend_detectors(1.0, 0.5, 0.4, DetectorMode::Hybrid),
        0.8,
        1.0e-12
    ));
    let weighted = blend_detectors(1.0, 0.5, 0.5, DetectorMode::PeakWeightedHybrid);
    assert!(weighted > 0.75 && weighted < 0.85);
}

#[test]
fn mono_peak_attack_hold_release_sequence() {
    let mut cfg = EnvelopeBallisticsConfig::default_transient_peak(SAMPLE_RATE);
    cfg.attack_ms = 0.5;
    cfg.hold_ms = 2.0;
    cfg.release_ms = 30.0;
    let mut follower = match MonoEnvelopeFollower::new(cfg) {
        Ok(f) => f,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut env = 0.0;
    for _ in 0..240 {
        env = follower.process_sample(0.8);
    }
    assert!(env > 0.78);
    let snap_attack = follower.snapshot();
    assert!(snap_attack.is_attacking);
    assert!(!snap_attack.is_holding);

    let env_before_hold = env;
    let mut hold_env = 0.0;
    for _ in 0..48 {
        hold_env = follower.process_sample(0.0);
    }
    assert!(approx_eq(hold_env, env_before_hold, 1.0e-12));
    assert!(follower.snapshot().is_holding);

    for _ in 0..2_000 {
        env = follower.process_sample(0.0);
    }
    assert!(env < env_before_hold * 0.4);
    assert!(follower.snapshot().is_releasing);
}

#[test]
fn mono_rms_converges_near_step_amplitude() {
    let mut cfg_no_comp = EnvelopeBallisticsConfig::default_vocal_rms(SAMPLE_RATE);
    cfg_no_comp.crest_compensation_db = 0.0;
    let mut follower = match MonoEnvelopeFollower::new(cfg_no_comp) {
        Ok(f) => f,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut last = 0.0;
    for _ in 0..30_000 {
        last = follower.process_sample(0.5);
    }
    assert!(approx_eq(last, 0.5, 0.02));
    assert!(approx_eq(follower.current_rms(), 0.5, 0.01));
}

#[test]
fn mono_hybrid_auto_release_speeds_up_for_transients() {
    let mut cfg = EnvelopeBallisticsConfig::default_master_bus(SAMPLE_RATE);
    cfg.auto_release_depth = 0.8;
    cfg.release_ms = 200.0;
    cfg.hold_ms = 0.0;
    let mut follower = match MonoEnvelopeFollower::new(cfg) {
        Ok(f) => f,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let _ = follower.process_sample(1.0);
    let snap = follower.snapshot();
    assert!(snap.effective_release_ms < cfg.release_ms);
}

#[test]
fn mono_all_ballistics_curves_produce_finite_monotonic_attack() {
    let curves = [
        BallisticsCurve::Exponential,
        BallisticsCurve::Linear,
        BallisticsCurve::LogDomain,
        BallisticsCurve::SmoothKnee,
    ];
    for curve in curves {
        let mut cfg = EnvelopeBallisticsConfig::default_master_bus(SAMPLE_RATE);
        cfg.curve = curve;
        cfg.detector_mode = DetectorMode::Peak;
        cfg.hold_ms = 0.0;
        let mut follower = match MonoEnvelopeFollower::new(cfg) {
            Ok(f) => f,
            Err(_) => {
                assert!(false);
                return;
            }
        };
        let mut prev = 0.0;
        for _ in 0..500 {
            let cur = follower.process_sample(0.9);
            assert!(cur.is_finite());
            assert!(cur >= prev);
            prev = cur;
        }
        assert!(prev > 0.0);
    }
}

#[test]
fn mono_sanitizes_nan_inf_and_counts_clips() {
    let cfg = EnvelopeBallisticsConfig::default_master_bus(SAMPLE_RATE);
    let mut follower = match MonoEnvelopeFollower::new(cfg) {
        Ok(f) => f,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    assert!(sanitize_sample(f64::NAN).1);
    assert!(sanitize_sample(f64::INFINITY).1);
    assert!(!sanitize_sample(0.25).1);

    let out_nan = follower.process_sample(f64::NAN);
    let out_inf = follower.process_sample(f64::NEG_INFINITY);
    let out_clip = follower.process_sample(1.5);
    assert!(out_nan.is_finite() && out_inf.is_finite() && out_clip.is_finite());
    assert_eq!(follower.snapshot().sanitized_input_count, 2);
    assert_eq!(follower.snapshot().clipped_input_count, 1);
    assert_eq!(
        follower.process_sample_checked(f64::NAN),
        Err(BallisticsError::InvalidInputSample)
    );
}

#[test]
fn mono_block_apis_and_bypass_and_reset() {
    let cfg = EnvelopeBallisticsConfig::default_transient_peak(SAMPLE_RATE);
    let mut follower = match MonoEnvelopeFollower::new(cfg) {
        Ok(f) => f,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let empty_in: [f64; 0] = [];
    let mut empty_out: [f64; 0] = [];
    assert_eq!(
        follower.process_block(&empty_in, &mut empty_out),
        Err(BallisticsError::EmptyBuffer)
    );
    let input = [0.2, 0.4, 0.6, 0.8];
    let mut short_out = [0.0; 2];
    assert_eq!(
        follower.process_block(&input, &mut short_out),
        Err(BallisticsError::BufferLengthMismatch)
    );

    let mut out = [0.0; 4];
    assert!(follower.process_block(&input, &mut out).is_ok());
    assert!(out[3] > out[0]);

    let mut in_place = input;
    assert!(follower.process_block_in_place(&mut in_place).is_ok());
    assert!(in_place[3] > 0.0);

    follower.set_bypass(true);
    assert!(follower.is_bypassed());
    assert!(approx_eq(follower.process_sample(-0.75), 0.75, 1.0e-12));

    follower.reset();
    assert_eq!(follower.current_envelope(), 0.0);
    assert_eq!(follower.snapshot().sanitized_input_count, 0);
}

#[test]
fn stereo_link_modes_work_as_expected() {
    let mut cfg = EnvelopeBallisticsConfig::default_transient_peak(SAMPLE_RATE);
    cfg.stereo_link_mode = StereoLinkMode::MaxPeak;
    cfg.stereo_link_amount = 1.0;
    let mut linked = match StereoEnvelopeFollower::new(cfg) {
        Ok(f) => f,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let (l, r) = linked.process_frame(1.0, 0.0);
    assert!(approx_eq(l, r, 1.0e-12));
    assert!(linked.linked_envelope() > 0.0);

    cfg.stereo_link_mode = StereoLinkMode::Unlinked;
    let mut unlinked = match StereoEnvelopeFollower::new(cfg) {
        Ok(f) => f,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let (lu, ru) = unlinked.process_frame(1.0, 0.0);
    assert!(lu > 0.0 && ru == 0.0);

    cfg.stereo_link_mode = StereoLinkMode::SumRms;
    cfg.stereo_link_amount = 1.0;
    let mut sum_rms = match StereoEnvelopeFollower::new(cfg) {
        Ok(f) => f,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let (ls, rs) = sum_rms.process_frame(1.0, 0.0);
    assert!(approx_eq(ls, rs, 1.0e-12));
    assert!(ls < l);
}

#[test]
fn stereo_block_and_interleaved_processing() {
    let cfg = EnvelopeBallisticsConfig::default_master_bus(SAMPLE_RATE);
    let mut stereo = match StereoEnvelopeFollower::new(cfg) {
        Ok(f) => f,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let l_in = [0.5, 0.6, 0.7, 0.8];
    let r_in = [0.2, 0.3, 0.4, 0.5];
    let mut l_out = [0.0; 4];
    let mut r_out = [0.0; 4];
    assert!(
        stereo
            .process_stereo_block(&l_in, &r_in, &mut l_out, &mut r_out)
            .is_ok()
    );
    assert!(l_out[3] > 0.0 && r_out[3] > 0.0);

    let interleaved_in = [0.5, 0.2, 0.6, 0.3];
    let mut interleaved_out = [0.0; 4];
    assert!(
        stereo
            .process_interleaved_stereo(&interleaved_in, &mut interleaved_out)
            .is_ok()
    );
    assert!(interleaved_out[2] > 0.0);

    let odd_in = [0.1, 0.2, 0.3];
    let mut odd_out = [0.0; 3];
    assert_eq!(
        stereo.process_interleaved_stereo(&odd_in, &mut odd_out),
        Err(BallisticsError::BufferLengthMismatch)
    );
    assert_eq!(
        stereo.process_frame_checked(0.5, f64::INFINITY),
        Err(BallisticsError::InvalidInputSample)
    );
}
