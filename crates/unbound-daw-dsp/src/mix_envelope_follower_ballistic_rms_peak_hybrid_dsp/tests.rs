use super::*;

#[test]
fn math_helpers_accuracy() {
    assert!((sqrt_f64(4.0) - 2.0).abs() < 1.0e-12);
    assert!((sqrt_f64(2.0) - SQRT_TWO).abs() < 1.0e-12);
    assert_eq!(sqrt_f64(0.0), 0.0);
    assert_eq!(sqrt_f64(-5.0), 0.0);

    assert!((exp_f64(0.0) - 1.0).abs() < 1.0e-12);
    assert!((exp_f64(1.0) - 2.718_281_828_459_045).abs() < 1.0e-11);
    assert!((exp_f64(-1.0) - 0.367_879_441_171_442_33).abs() < 1.0e-11);
    assert_eq!(exp_f64(-800.0), 0.0);

    assert!((ln_f64(1.0)).abs() < 1.0e-12);
    assert!((ln_f64(2.0) - LN_2).abs() < 1.0e-12);
    assert!((ln_f64(10.0) - LN_10).abs() < 1.0e-11);

    assert!((linear_to_db(1.0)).abs() < 1.0e-9);
    assert!((linear_to_db(0.5) - (-6.020_599_913_279_624)).abs() < 1.0e-6);
    assert!((db_to_linear(-6.020_599_913_279_624) - 0.5).abs() < 1.0e-6);
    assert!((db_to_linear(0.0) - 1.0).abs() < 1.0e-9);
    assert_eq!(linear_to_db(0.0), MIN_DB_FLOOR);
}

#[test]
fn config_validation_rejects_invalid_ranges() {
    let base = EnvelopeConfig::mastering_glue(48_000.0);
    assert!(base.validate().is_ok());

    let mut bad_sr = base;
    bad_sr.sample_rate_hz = 100.0;
    assert_eq!(
        bad_sr.validate(),
        Err(EnvelopeDetectorError::InvalidSampleRate)
    );
    assert!(bad_sr.validate().is_err());
    assert!(
        EnvelopeDetectorError::InvalidSampleRate
            .message_zh()
            .contains("采样率")
    );

    let mut bad_attack = base;
    bad_attack.attack_ms = 0.0;
    assert_eq!(
        bad_attack.validate(),
        Err(EnvelopeDetectorError::InvalidAttackMs)
    );

    let mut bad_rel_range = base;
    bad_rel_range.release_fast_ms = 400.0;
    bad_rel_range.release_slow_ms = 200.0;
    assert_eq!(
        bad_rel_range.validate(),
        Err(EnvelopeDetectorError::InvalidReleaseRange)
    );

    let mut bad_mix = base;
    bad_mix.hybrid_mix = 1.2;
    assert_eq!(
        bad_mix.validate(),
        Err(EnvelopeDetectorError::InvalidHybridMix)
    );

    let mut bad_link = base;
    bad_link.stereo_link_amount = -0.1;
    assert_eq!(
        bad_link.validate(),
        Err(EnvelopeDetectorError::InvalidStereoLink)
    );

    let mut bad_adapt = base;
    bad_adapt.adaptive_amount = f64::NAN;
    assert_eq!(
        bad_adapt.validate(),
        Err(EnvelopeDetectorError::InvalidAdaptiveAmount)
    );

    let mut bad_hold = base;
    bad_hold.hold_ms = 900.0;
    assert_eq!(
        bad_hold.validate(),
        Err(EnvelopeDetectorError::InvalidHoldMs)
    );

    let mut bad_rms = base;
    bad_rms.rms_window_ms = 0.1;
    assert_eq!(
        bad_rms.validate(),
        Err(EnvelopeDetectorError::InvalidRmsWindowMs)
    );

    let mut bad_crest = base;
    bad_crest.crest_ref_db = 40.0;
    assert_eq!(
        bad_crest.validate(),
        Err(EnvelopeDetectorError::InvalidCrestReferenceDb)
    );
}

#[test]
fn presets_are_all_valid() {
    let rates = [44_100.0, 48_000.0, 96_000.0, 192_000.0];
    for sr in rates {
        assert!(EnvelopeConfig::mastering_glue(sr).validate().is_ok());
        assert!(EnvelopeConfig::vocal_transparent(sr).validate().is_ok());
        assert!(EnvelopeConfig::drum_bus_punch(sr).validate().is_ok());
        assert!(EnvelopeConfig::broadcast_limiter(sr).validate().is_ok());
    }
}

#[test]
fn peak_vs_rms_topology_behavior() {
    let mut peak_cfg = EnvelopeConfig::drum_bus_punch(48_000.0);
    peak_cfg.topology = DetectorTopology::PeakOnly;
    peak_cfg.attack_ms = 0.5;
    peak_cfg.hold_ms = 0.0;

    let mut rms_cfg = peak_cfg;
    rms_cfg.topology = DetectorTopology::RmsOnly;
    rms_cfg.rms_window_ms = 20.0;

    let mut peak_f = match HybridBallisticEnvelopeFollower::new(peak_cfg) {
        Ok(v) => v,
        Err(_) => return,
    };
    let mut rms_f = match HybridBallisticEnvelopeFollower::new(rms_cfg) {
        Ok(v) => v,
        Err(_) => return,
    };

    let mut peak_max = 0.0;
    let mut rms_max = 0.0;
    for i in 0..480 {
        let s = if i < 8 { 1.0 } else { 0.0 };
        let ps = peak_f.process_sample(s);
        let rs = rms_f.process_sample(s);
        if ps.envelope_linear > peak_max {
            peak_max = ps.envelope_linear;
        }
        if rs.envelope_linear > rms_max {
            rms_max = rs.envelope_linear;
        }
    }
    assert!(peak_max > rms_max * 2.5);
}

#[test]
fn hold_stage_prevents_immediate_release() {
    let mut cfg = EnvelopeConfig::broadcast_limiter(48_000.0);
    cfg.attack_ms = 0.05;
    cfg.hold_ms = 5.0;
    cfg.release_fast_ms = 20.0;
    cfg.topology = DetectorTopology::PeakOnly;
    cfg.ballistic_law = BallisticLaw::AnalogRc;

    let mut follower = match HybridBallisticEnvelopeFollower::new(cfg) {
        Ok(v) => v,
        Err(_) => return,
    };

    let mut peak_after_hit = 0.0;
    for _ in 0..10 {
        peak_after_hit = follower.process_sample(1.0).envelope_linear;
    }
    assert!(peak_after_hit > 0.8);

    let mut hold_count = 0usize;
    let mut env_during_hold = peak_after_hit;
    for _ in 0..200 {
        let snap = follower.process_sample(0.0);
        if snap.hold_active {
            hold_count += 1;
            env_during_hold = snap.envelope_linear;
        }
    }
    assert!(hold_count > 100);
    assert!((env_during_hold - peak_after_hit).abs() < 0.05);
}

#[test]
fn adaptive_release_faster_on_high_crest_transient() {
    let mut cfg = EnvelopeConfig::mastering_glue(48_000.0);
    cfg.adaptive_amount = 1.0;
    cfg.release_fast_ms = 20.0;
    cfg.release_slow_ms = 800.0;
    cfg.crest_ref_db = 12.0;
    cfg.hold_ms = 0.0;
    cfg.rms_window_ms = 25.0;

    let mut trans_f = match HybridBallisticEnvelopeFollower::new(cfg) {
        Ok(v) => v,
        Err(_) => return,
    };
    let mut sus_f = match HybridBallisticEnvelopeFollower::new(cfg) {
        Ok(v) => v,
        Err(_) => return,
    };

    let mut trans_rel = 0.0;
    for i in 0..2400 {
        let s = if i == 2000 { 1.0 } else { 0.0 };
        trans_rel = trans_f.process_sample(s).effective_release_ms;
    }

    let mut sus_rel = 0.0;
    for _ in 0..2400 {
        sus_rel = sus_f.process_sample(0.5).effective_release_ms;
    }

    assert!(trans_rel < sus_rel);
}

#[test]
fn stereo_link_modes_work_as_expected() {
    let mut max_cfg = EnvelopeConfig::mastering_glue(48_000.0);
    max_cfg.attack_ms = 2.0;
    max_cfg.link_mode = StereoLinkMode::MaxLinked;
    let mut max_st = match StereoBallisticEnvelopeFollower::new(max_cfg) {
        Ok(v) => v,
        Err(_) => return,
    };
    for _ in 0..480 {
        let (ls, rs) = max_st.process_frame(0.9, 0.0);
        assert!((ls.envelope_linear - rs.envelope_linear).abs() < 1.0e-12);
    }

    let mut ind_cfg = max_cfg;
    ind_cfg.link_mode = StereoLinkMode::Independent;
    let mut ind_st = match StereoBallisticEnvelopeFollower::new(ind_cfg) {
        Ok(v) => v,
        Err(_) => return,
    };
    let (mut l_end, mut r_end) = (0.0, 0.0);
    for _ in 0..480 {
        let (ls, rs) = ind_st.process_frame(0.9, 0.0);
        l_end = ls.envelope_linear;
        r_end = rs.envelope_linear;
    }
    assert!(l_end > 0.3);
    assert!(r_end < 1.0e-6);

    let mut en_cfg = max_cfg;
    en_cfg.link_mode = StereoLinkMode::EnergyLinked;
    let mut en_st = match StereoBallisticEnvelopeFollower::new(en_cfg) {
        Ok(v) => v,
        Err(_) => return,
    };
    let (mut el_end, mut er_end) = (0.0, 0.0);
    for _ in 0..480 {
        let (ls, rs) = en_st.process_frame(0.9, 0.0);
        el_end = ls.envelope_linear;
        er_end = rs.envelope_linear;
    }
    assert!((el_end - er_end).abs() < 1.0e-12);
    assert!(el_end > 0.0 && el_end < l_end);
}

#[test]
fn multichannel_follower_links_and_validates() {
    let cfg = EnvelopeConfig::broadcast_limiter(48_000.0);
    assert_eq!(
        MultiChannelBallisticEnvelopeFollower::new(0, cfg).err(),
        Some(EnvelopeDetectorError::InvalidChannelCount)
    );
    assert_eq!(
        MultiChannelBallisticEnvelopeFollower::new(9, cfg).err(),
        Some(EnvelopeDetectorError::InvalidChannelCount)
    );
    let mut mc = match MultiChannelBallisticEnvelopeFollower::new(4, cfg) {
        Ok(v) => v,
        Err(_) => return,
    };
    let mut out = [0.0; 4];
    let bad_in = [0.5; 3];
    assert_eq!(
        mc.process_frame(&bad_in, &mut out),
        Err(EnvelopeDetectorError::InvalidFrameCount)
    );
    let inp = [0.0, 0.8, 0.0, 0.2];
    let peak = match mc.process_frame(&inp, &mut out) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert!(peak > 0.0);
    assert!((out[0] - out[1]).abs() < 1.0e-12);
    assert!((out[2] - out[3]).abs() < 1.0e-12);
}

#[test]
fn block_processing_and_non_finite_handling() {
    let cfg = EnvelopeConfig::vocal_transparent(48_000.0);
    let mut f = match HybridBallisticEnvelopeFollower::new(cfg) {
        Ok(v) => v,
        Err(_) => return,
    };

    let samples = [0.0, 0.5, f64::NAN, 0.3, f64::INFINITY, -0.4];
    let mut env = [0.0; 6];
    let tel = match f.process_block_inplace(&samples, &mut env) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_eq!(tel.processed_samples, 6);
    assert_eq!(tel.non_finite_sanitized_count, 2);
    for &e in &env {
        assert!(e.is_finite());
        assert!(e >= 0.0);
    }

    let mut short_out = [0.0; 2];
    assert_eq!(
        f.process_block_inplace(&samples, &mut short_out),
        Err(EnvelopeDetectorError::InvalidFrameCount)
    );

    let mut db_out = [0.0; 6];
    assert_eq!(
        f.process_block_strict_db(&samples, &mut db_out),
        Err(EnvelopeDetectorError::NonFiniteSample)
    );

    let clean_samples = [0.2, 0.4, 0.6, 0.4, 0.2, 0.1];
    let ok_tel = match f.process_block_strict_db(&clean_samples, &mut db_out) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_eq!(ok_tel.processed_samples, 6);
    assert_eq!(ok_tel.non_finite_sanitized_count, 0);
    for &d in &db_out {
        assert!(d.is_finite());
        assert!(d >= MIN_DB_FLOOR);
    }
}

#[test]
fn ballistic_laws_decay_monotonically_on_silence() {
    let laws = [
        BallisticLaw::AnalogRc,
        BallisticLaw::LogDomain,
        BallisticLaw::DualStageProgram,
    ];
    for law in laws {
        let mut cfg = EnvelopeConfig::mastering_glue(48_000.0);
        cfg.attack_ms = 1.0;
        cfg.ballistic_law = law;
        cfg.hold_ms = 0.0;
        let mut f = match HybridBallisticEnvelopeFollower::new(cfg) {
            Ok(v) => v,
            Err(_) => return,
        };
        let mut prev = 0.0;
        for _ in 0..9600 {
            prev = f.process_sample(0.8).envelope_linear;
        }
        assert!(prev > 0.78);
        for _ in 0..9600 {
            let cur = f.process_sample(0.0).envelope_linear;
            assert!(cur <= prev + 1.0e-12);
            prev = cur;
        }
        assert!(prev < 0.7);
    }
}

#[test]
fn error_display_matches_chinese_message() {
    let err = EnvelopeDetectorError::InvalidReleaseRange;
    assert_eq!(err.message_zh(), "快释放时间不能大于慢释放时间");
    assert_eq!(err.message_zh().contains("释放"), true);
}
