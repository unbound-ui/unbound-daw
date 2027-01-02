use super::*;

#[test]
fn math_helpers_accuracy() {
    assert!(abs_f64(exp_f64(0.0) - 1.0) < 1.0e-12);
    assert!(abs_f64(ln_f64(1.0)) < 1.0e-12);
    assert!(abs_f64(ln_f64(exp_f64(2.5)) - 2.5) < 1.0e-9);
    assert!(abs_f32(db_to_linear_f32(0.0) - 1.0) < 1.0e-5);
    assert!(abs_f32(db_to_linear_f32(6.0206) - 2.0) < 1.0e-3);
    assert!(abs_f32(db_to_linear_f32(-6.0206) - 0.5) < 1.0e-3);
    assert!(abs_f32(linear_to_db_f32(1.0)) < 1.0e-4);
    assert!(abs_f32(linear_to_db_f32(0.5) - (-6.0206)) < 1.0e-2);
    assert!(abs_f32(tanh_f32(0.0)) < 1.0e-6);
    assert!(tanh_f32(10.0) > 0.9999);
    assert!(tanh_f32(-10.0) < -0.9999);
    assert!(abs_f32(sqrt_f32(9.0) - 3.0) < 1.0e-5);
}

#[test]
fn config_validation_and_zh_errors() {
    let mut cfg = TransientShaperConfig::neutral(48000.0);
    assert!(cfg.validate().is_ok());

    cfg.sample_rate_hz = 100.0;
    assert_eq!(cfg.validate(), Err(TransientShaperError::InvalidSampleRate));
    assert!(
        TransientShaperError::InvalidSampleRate
            .message_zh()
            .contains("采样率")
    );

    cfg = TransientShaperConfig::neutral(48000.0);
    cfg.attack_gain_db = 30.0;
    assert_eq!(
        cfg.validate(),
        Err(TransientShaperError::InvalidAttackGainDb)
    );

    cfg = TransientShaperConfig::neutral(48000.0);
    cfg.sustain_gain_db = -30.0;
    assert_eq!(
        cfg.validate(),
        Err(TransientShaperError::InvalidSustainGainDb)
    );

    cfg = TransientShaperConfig::neutral(48000.0);
    cfg.attack_slow_ms = cfg.attack_fast_ms;
    assert_eq!(
        cfg.validate(),
        Err(TransientShaperError::InvalidAttackEnvTimeMs)
    );

    cfg = TransientShaperConfig::neutral(48000.0);
    cfg.sustain_slow_ms = cfg.sustain_fast_ms;
    assert_eq!(
        cfg.validate(),
        Err(TransientShaperError::InvalidSustainEnvTimeMs)
    );

    cfg = TransientShaperConfig::neutral(48000.0);
    cfg.wet_mix = 1.5;
    assert_eq!(cfg.validate(), Err(TransientShaperError::InvalidMix));
}

#[test]
fn presets_and_fingerprint_determinism() {
    let presets = [
        TransientPreset::Neutral,
        TransientPreset::SnarePunch,
        TransientPreset::KickTighten,
        TransientPreset::RoomTame,
        TransientPreset::AcousticPluck,
        TransientPreset::BusGlueTransient,
    ];
    for p in presets {
        let a = TransientShaperConfig::from_preset(p, 48000.0);
        let b = TransientShaperConfig::from_preset(p, 48000.0);
        assert!(a.is_ok());
        assert!(b.is_ok());
        if let (Ok(ca), Ok(cb)) = (a, b) {
            assert_eq!(ca.fingerprint_u64(), cb.fingerprint_u64());
        }
    }
    let neutral = TransientShaperConfig::neutral(48000.0);
    let snare = TransientShaperConfig::from_preset(TransientPreset::SnarePunch, 48000.0);
    if let Ok(snare_cfg) = snare {
        assert_ne!(neutral.fingerprint_u64(), snare_cfg.fingerprint_u64());
    } else {
        assert!(false, "预设构建失败");
    }
}

#[test]
fn neutral_and_bypass_passthrough() {
    let cfg = TransientShaperConfig::neutral(48000.0);
    let shaper_res = DualEnvelopeTransientShaper::new(cfg);
    assert!(shaper_res.is_ok());
    if let Ok(mut shaper) = shaper_res {
        let mut buf = [0.0_f32, 0.25, -0.5, 0.7, -0.3, 0.1];
        let orig = buf;
        let res = shaper.process_block_mono(&mut buf);
        assert!(res.is_ok());
        let mut i = 0;
        while i < buf.len() {
            assert!(abs_f32(buf[i] - orig[i]) < 1.0e-5);
            i += 1;
        }

        shaper.set_bypass(true);
        assert!(shaper.is_bypassed());
        let mut active_cfg = cfg;
        active_cfg.attack_gain_db = 12.0;
        active_cfg.sustain_gain_db = -12.0;
        assert!(shaper.set_config(active_cfg).is_ok());
        let out = shaper.process_frame_stereo(0.4, -0.6);
        assert!(abs_f32(out.left - 0.4) < 1.0e-6);
        assert!(abs_f32(out.right - (-0.6)) < 1.0e-6);
    }
}

#[test]
fn attack_boost_and_cut_on_transient() {
    let mut boost_cfg = TransientShaperConfig::neutral(48000.0);
    boost_cfg.attack_gain_db = 12.0;
    boost_cfg.output_protection = OutputProtection::Bypass;

    let mut cut_cfg = boost_cfg;
    cut_cfg.attack_gain_db = -12.0;

    let boost_res = DualEnvelopeTransientShaper::new(boost_cfg);
    let cut_res = DualEnvelopeTransientShaper::new(cut_cfg);
    assert!(boost_res.is_ok() && cut_res.is_ok());

    if let (Ok(mut boost), Ok(mut cut)) = (boost_res, cut_res) {
        let mut max_b = 0.0_f32;
        let mut max_c = 0.0_f32;
        let mut i = 0;
        while i < 400 {
            let x = if i < 20 {
                0.0
            } else if i < 80 {
                0.5
            } else {
                0.0
            };
            let ob = boost.process_sample_mono(x);
            let oc = cut.process_sample_mono(x);
            max_b = max_f32(max_b, abs_f32(ob));
            max_c = max_f32(max_c, abs_f32(oc));
            i += 1;
        }
        assert!(max_b > 0.55);
        assert!(max_c < 0.48);
        assert!(max_b > max_c);
        assert!(boost.metrics().max_attack_boost_db > 1.0);
        assert!(cut.metrics().max_attack_cut_db < -1.0);
    }
}

#[test]
fn sustain_boost_and_cut_on_decay() {
    let mut boost_cfg = TransientShaperConfig::neutral(48000.0);
    boost_cfg.sustain_gain_db = 10.0;
    boost_cfg.sustain_fast_ms = 5.0;
    boost_cfg.sustain_slow_ms = 120.0;
    boost_cfg.output_protection = OutputProtection::Bypass;

    let mut cut_cfg = boost_cfg;
    cut_cfg.sustain_gain_db = -12.0;

    let boost_res = DualEnvelopeTransientShaper::new(boost_cfg);
    let cut_res = DualEnvelopeTransientShaper::new(cut_cfg);
    assert!(boost_res.is_ok() && cut_res.is_ok());

    if let (Ok(mut boost), Ok(mut cut)) = (boost_res, cut_res) {
        let mut i = 0;
        let mut tail_b = 0.0_f32;
        let mut tail_c = 0.0_f32;
        while i < 8000 {
            let x = if i < 4000 { 0.8 } else { 0.05 };
            let ob = boost.process_sample_mono(x);
            let oc = cut.process_sample_mono(x);
            if i >= 5000 {
                tail_b += abs_f32(ob);
                tail_c += abs_f32(oc);
            }
            i += 1;
        }
        assert!(tail_b > tail_c);
        assert!(boost.metrics().max_sustain_boost_db > 1.0);
        assert!(cut.metrics().max_sustain_cut_db < -1.0);
    }
}

#[test]
fn stereo_link_modes_and_sidechain() {
    let modes = [
        ChannelLinkMode::Independent,
        ChannelLinkMode::LinkedMax,
        ChannelLinkMode::LinkedAverage,
        ChannelLinkMode::MidSide,
    ];
    for mode in modes {
        let mut cfg = TransientShaperConfig::neutral(48000.0);
        cfg.attack_gain_db = 8.0;
        cfg.channel_link_mode = mode;
        let shaper_res = DualEnvelopeTransientShaper::new(cfg);
        assert!(shaper_res.is_ok());
        if let Ok(mut shaper) = shaper_res {
            let mut i = 0;
            while i < 120 {
                let res = shaper.process_frame_sidechain(0.2, 0.2, 0.9, 0.0);
                assert!(res.left.is_finite() && res.right.is_finite());
                i += 1;
            }
            if mode == ChannelLinkMode::LinkedMax {
                assert!(
                    abs_f32(shaper.current_gain_linear_left() - shaper.current_gain_linear_right())
                        < 1.0e-4
                );
            }
        }
    }
}

#[test]
fn output_protection_and_non_finite_sanitization() {
    let mut cfg = TransientShaperConfig::neutral(48000.0);
    cfg.attack_gain_db = 18.0;
    cfg.output_protection = OutputProtection::HardClamp;

    let shaper_res = DualEnvelopeTransientShaper::new(cfg);
    assert!(shaper_res.is_ok());
    if let Ok(mut shaper) = shaper_res {
        let out = shaper.process_sample_mono(2.5);
        assert!(out <= 1.0 && out >= -1.0);
        let san = shaper.process_sample_mono(f32::NAN);
        assert!(san.is_finite());
        assert_eq!(shaper.metrics().non_finite_sanitized, 1);
    }

    cfg.output_protection = OutputProtection::SoftTanh;
    cfg.soft_clip_drive = 2.0;
    let soft_res = DualEnvelopeTransientShaper::new(cfg);
    assert!(soft_res.is_ok());
    if let Ok(mut shaper) = soft_res {
        let out = shaper.process_sample_mono(2.5);
        assert!(out <= 1.0 && out >= -1.0);
    }
}

#[test]
fn block_processing_and_length_errors() {
    let shaper_res =
        DualEnvelopeTransientShaper::from_preset(TransientPreset::KickTighten, 48000.0);
    assert!(shaper_res.is_ok());
    if let Ok(mut shaper) = shaper_res {
        let mut l = [0.0_f32, 0.5, 0.3, 0.1];
        let mut r = [0.0_f32, 0.5, 0.3];
        assert_eq!(
            shaper.process_block_stereo_deinterleaved(&mut l, &mut r),
            Err(TransientShaperError::InvalidBlockLength)
        );

        let mut odd = [0.0_f32, 0.2, 0.4];
        assert_eq!(
            shaper.process_block_stereo_interleaved(&mut odd),
            Err(TransientShaperError::InvalidBlockLength)
        );

        let mut interleaved = [0.0_f32, 0.0, 0.8, 0.8, 0.4, 0.4, 0.1, 0.1];
        let m = shaper.process_block_stereo_interleaved(&mut interleaved);
        assert!(m.is_ok());
        if let Ok(metrics) = m {
            assert_eq!(metrics.frames_processed, 4);
        }

        shaper.reset();
        assert_eq!(shaper.metrics().frames_processed, 0);
    }
}

#[test]
fn all_topologies_produce_finite_gains() {
    let topos = [
        EnvelopeTopology::DualDifferential,
        EnvelopeTopology::RatioNormalized,
        EnvelopeTopology::LogDomainDifferential,
    ];
    for topo in topos {
        let mut cfg = TransientShaperConfig::neutral(48000.0);
        cfg.attack_gain_db = 9.0;
        cfg.sustain_gain_db = -6.0;
        cfg.topology = topo;
        let shaper_res = DualEnvelopeTransientShaper::new(cfg);
        assert!(shaper_res.is_ok());
        if let Ok(mut shaper) = shaper_res {
            let mut i = 0;
            while i < 500 {
                let x = if i < 50 { 0.9 } else { 0.08 };
                let y = shaper.process_sample_mono(x);
                assert!(y.is_finite());
                i += 1;
            }
        }
    }
}
