use super::{
    SoftLimitMode, StereoLinkMode, TransientEnvelopeConfig, TransientEnvelopeError,
    TransientShaperEnvelopeDsp,
};

fn build_dsp(config: TransientEnvelopeConfig) -> TransientShaperEnvelopeDsp {
    match TransientShaperEnvelopeDsp::new(config) {
        Ok(dsp) => dsp,
        Err(err) => {
            assert!(false, "初始化失败: {err}");
            loop {}
        }
    }
}

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    let diff = if a >= b { a - b } else { b - a };
    diff <= tol
}

#[test]
fn validates_config_boundaries_and_chinese_messages() {
    let base = TransientEnvelopeConfig::default_balanced(48000.0);
    assert!(base.validate().is_ok());

    let mut bad = base;
    bad.sample_rate_hz = 1000.0;
    assert_eq!(
        bad.validate(),
        Err(TransientEnvelopeError::InvalidSampleRate)
    );

    let mut bad_att = base;
    bad_att.attack_db = 30.0;
    assert_eq!(
        bad_att.validate(),
        Err(TransientEnvelopeError::InvalidAttackDb)
    );

    let mut bad_sus = base;
    bad_sus.sustain_db = -30.0;
    assert_eq!(
        bad_sus.validate(),
        Err(TransientEnvelopeError::InvalidSustainDb)
    );

    let mut bad_order = base;
    bad_order.fast_attack_ms = 15.0;
    bad_order.slow_attack_ms = 10.0;
    assert_eq!(
        bad_order.validate(),
        Err(TransientEnvelopeError::InvalidTimeOrdering)
    );

    let mut bad_link = base;
    bad_link.stereo_link = 1.5;
    assert_eq!(
        bad_link.validate(),
        Err(TransientEnvelopeError::InvalidStereoLink)
    );

    let variants = [
        TransientEnvelopeError::InvalidSampleRate,
        TransientEnvelopeError::InvalidAttackDb,
        TransientEnvelopeError::InvalidSustainDb,
        TransientEnvelopeError::InvalidOutputGainDb,
        TransientEnvelopeError::InvalidTimeConstant,
        TransientEnvelopeError::InvalidTimeOrdering,
        TransientEnvelopeError::InvalidSensitivity,
        TransientEnvelopeError::InvalidStereoLink,
        TransientEnvelopeError::InvalidMix,
        TransientEnvelopeError::InvalidSoftLimitCeilingDb,
        TransientEnvelopeError::InvalidSoftLimitKneeDb,
        TransientEnvelopeError::InvalidSmoothMs,
        TransientEnvelopeError::StereoLengthMismatch,
        TransientEnvelopeError::InterleavedOddLength,
    ];
    for err in variants {
        let msg = err.message_zh();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|ch| ch >= '\u{4e00}' && ch <= '\u{9fff}'));
    }
}

#[test]
fn neutral_config_remains_transparent() {
    let mut cfg = TransientEnvelopeConfig::default_balanced(48000.0);
    cfg.soft_limit_mode = SoftLimitMode::Off;
    let mut dsp = build_dsp(cfg);
    for i in 0..512 {
        let x = if i % 64 == 0 { 0.4 } else { 0.1 };
        let y = dsp.process_mono_sample(x);
        assert!(approx_eq(x, y, 1.0e-6));
    }
}

#[test]
fn attack_boost_amplifies_transient_peak() {
    let mut cfg_dry = TransientEnvelopeConfig::default_balanced(48000.0);
    cfg_dry.soft_limit_mode = SoftLimitMode::Off;
    let mut dsp_dry = build_dsp(cfg_dry);

    let mut cfg_boost = cfg_dry;
    cfg_boost.attack_db = 12.0;
    cfg_boost.sensitivity = 1.5;
    cfg_boost.smooth_ms = 0.5;
    let mut dsp_boost = build_dsp(cfg_boost);

    let mut peak_dry = 0.0_f64;
    let mut peak_boost = 0.0_f64;
    for i in 0..400 {
        let x = if i < 20 {
            0.0
        } else if i < 60 {
            0.5
        } else {
            0.05
        };
        let y_dry = dsp_dry.process_mono_sample(x);
        let y_boost = dsp_boost.process_mono_sample(x);
        if y_dry > peak_dry {
            peak_dry = y_dry;
        }
        if y_boost > peak_boost {
            peak_boost = y_boost;
        }
    }
    assert!(peak_boost > peak_dry * 1.15);
    assert!(dsp_boost.telemetry().attack_gain_db_peak > 1.0);
}

#[test]
fn sustain_tame_reduces_decay_tail() {
    let mut cfg_dry = TransientEnvelopeConfig::default_balanced(48000.0);
    cfg_dry.soft_limit_mode = SoftLimitMode::Off;
    cfg_dry.fast_release_ms = 5.0;
    cfg_dry.slow_release_ms = 180.0;
    cfg_dry.smooth_ms = 1.0;
    let mut dsp_dry = build_dsp(cfg_dry);

    let mut cfg_tame = cfg_dry;
    cfg_tame.sustain_db = -18.0;
    cfg_tame.sensitivity = 2.0;
    let mut dsp_tame = build_dsp(cfg_tame);

    let mut tail_dry = 0.0_f64;
    let mut tail_tame = 0.0_f64;
    for i in 0..6000 {
        let x = if i < 2400 { 0.8 } else { 0.1 };
        let y_dry = dsp_dry.process_mono_sample(x);
        let y_tame = dsp_tame.process_mono_sample(x);
        if i >= 3200 && i < 5200 {
            tail_dry += y_dry * y_dry;
            tail_tame += y_tame * y_tame;
        }
    }
    assert!(tail_tame < tail_dry * 0.7);
    assert!(dsp_tame.telemetry().sustain_gain_db_peak < -1.0);
}

#[test]
fn stereo_link_keeps_quiet_channel_coupled() {
    let mut cfg_linked = TransientEnvelopeConfig::drum_punch(48000.0);
    cfg_linked.soft_limit_mode = SoftLimitMode::Off;
    cfg_linked.output_gain_db = 0.0;
    cfg_linked.sustain_db = 0.0;
    cfg_linked.stereo_link = 1.0;
    cfg_linked.stereo_link_mode = StereoLinkMode::LinkedMax;
    cfg_linked.attack_db = 12.0;
    cfg_linked.smooth_ms = 0.5;
    let mut dsp_linked = build_dsp(cfg_linked);

    let mut cfg_ind = cfg_linked;
    cfg_ind.stereo_link = 0.0;
    cfg_ind.stereo_link_mode = StereoLinkMode::Independent;
    let mut dsp_ind = build_dsp(cfg_ind);

    let mut right_peak_linked = 0.0_f64;
    let mut right_peak_ind = 0.0_f64;
    for i in 0..2400 {
        let l = if i >= 2000 && i < 2120 { 0.8 } else { 0.05 };
        let r = 0.05;
        let (_, yr_link) = dsp_linked.process_stereo_sample(l, r);
        let (_, yr_ind) = dsp_ind.process_stereo_sample(l, r);
        if i >= 2000 && i < 2200 {
            if yr_link > right_peak_linked {
                right_peak_linked = yr_link;
            }
            if yr_ind > right_peak_ind {
                right_peak_ind = yr_ind;
            }
        }
    }
    assert!(right_peak_linked > right_peak_ind * 1.15);
}

#[test]
fn soft_limit_protects_extreme_output_and_counts() {
    let mut cfg = TransientEnvelopeConfig::default_balanced(48000.0);
    cfg.output_gain_db = 18.0;
    cfg.soft_limit_mode = SoftLimitMode::SoftKnee;
    cfg.soft_limit_ceiling_db = -0.3;
    cfg.soft_limit_knee_db = 3.0;
    let mut dsp = build_dsp(cfg);

    for _ in 0..256 {
        let y = dsp.process_mono_sample(1.0);
        assert!(y.is_finite());
        assert!(y <= 1.0);
        assert!(y >= -1.0);
    }
    assert!(dsp.telemetry().limited_sample_count > 0);
}

#[test]
fn sanitizes_non_finite_and_flushes_denormals() {
    let mut dsp = build_dsp(TransientEnvelopeConfig::default_balanced(48000.0));
    let (l1, r1) = dsp.process_stereo_sample(f64::NAN, f64::INFINITY);
    assert_eq!(l1, 0.0);
    assert_eq!(r1, 0.0);
    let (l2, r2) = dsp.process_stereo_sample(1.0e-30, -1.0e-30);
    assert_eq!(l2, 0.0);
    assert_eq!(r2, 0.0);
    assert_eq!(dsp.telemetry().sanitized_non_finite_count, 2);
    assert!(dsp.telemetry().flushed_denormal_count >= 2);
}

#[test]
fn block_apis_validate_lengths_and_match_sample_path() {
    let mut dsp_a = build_dsp(TransientEnvelopeConfig::drum_punch(48000.0));
    let mut dsp_b = build_dsp(TransientEnvelopeConfig::drum_punch(48000.0));

    let mut left = [0.1, 0.5, -0.3, 0.2];
    let mut right = [0.1, -0.2, 0.4, -0.1];
    let mut bad_right = [0.1, 0.2];
    assert_eq!(
        dsp_a.process_stereo_block(&mut left, &mut bad_right),
        Err(TransientEnvelopeError::StereoLengthMismatch)
    );
    let mut odd_buf = [0.1, 0.2, 0.3];
    assert_eq!(
        dsp_a.process_interleaved_stereo(&mut odd_buf),
        Err(TransientEnvelopeError::InterleavedOddLength)
    );

    let mut interleaved = [
        left[0], right[0], left[1], right[1], left[2], right[2], left[3], right[3],
    ];
    assert!(dsp_a.process_stereo_block(&mut left, &mut right).is_ok());
    assert!(dsp_b.process_interleaved_stereo(&mut interleaved).is_ok());
    for i in 0..4 {
        assert!(approx_eq(left[i], interleaved[i * 2], 1.0e-12));
        assert!(approx_eq(right[i], interleaved[i * 2 + 1], 1.0e-12));
    }
}
