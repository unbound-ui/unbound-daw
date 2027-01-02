use super::*;

#[test]
fn config_validation_rejects_invalid_ranges() {
    let base = ChorusConfig::default();
    assert!(base.validate().is_ok());

    let mut cfg = base;
    cfg.sample_rate_hz = 4_000.0;
    assert_eq!(cfg.validate(), Err(ChorusError::InvalidSampleRate));

    cfg = base;
    cfg.sample_rate_hz = f32::NAN;
    assert_eq!(cfg.validate(), Err(ChorusError::InvalidSampleRate));

    cfg = base;
    cfg.base_delay_ms = 0.5;
    assert_eq!(cfg.validate(), Err(ChorusError::InvalidBaseDelay));

    cfg = base;
    cfg.mod_depth_ms = 20.0;
    assert_eq!(cfg.validate(), Err(ChorusError::InvalidModDepth));

    cfg = base;
    cfg.lfo_rate_hz = 0.01;
    assert_eq!(cfg.validate(), Err(ChorusError::InvalidLfoRate));

    cfg = base;
    cfg.feedback = 0.99;
    assert_eq!(cfg.validate(), Err(ChorusError::InvalidFeedback));

    cfg = base;
    cfg.low_cut_hz = 5_000.0;
    assert_eq!(cfg.validate(), Err(ChorusError::InvalidLowCutHz));

    cfg = base;
    cfg.wet_mix = 1.5;
    assert_eq!(cfg.validate(), Err(ChorusError::InvalidWetMix));

    cfg = base;
    cfg.stereo_spread = -0.1;
    assert_eq!(cfg.validate(), Err(ChorusError::InvalidStereoSpread));

    cfg = base;
    cfg.cross_feedback = 1.2;
    assert_eq!(cfg.validate(), Err(ChorusError::InvalidCrossFeedback));
}

#[test]
fn error_messages_are_chinese_and_non_empty() {
    let errs = [
        ChorusError::InvalidSampleRate,
        ChorusError::InvalidBaseDelay,
        ChorusError::InvalidModDepth,
        ChorusError::InvalidLfoRate,
        ChorusError::InvalidFeedback,
        ChorusError::InvalidLowCutHz,
        ChorusError::InvalidWetMix,
        ChorusError::InvalidStereoSpread,
        ChorusError::InvalidCrossFeedback,
        ChorusError::InvalidFrameValue,
        ChorusError::ChannelLengthMismatch,
    ];
    for err in errs {
        let msg = err.message_zh();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}

#[test]
fn tri_phase_lfo_sums_to_near_zero() {
    let samples = 64usize;
    for i in 0..samples {
        let p = i as f32 / samples as f32;
        let s0 = sin_turns_core(p);
        let s1 = sin_turns_core(p + 1.0 / 3.0);
        let s2 = sin_turns_core(p + 2.0 / 3.0);
        assert!((s0 + s1 + s2).abs() < 0.01);
    }
}

#[test]
fn quadrature_lfo_satisfies_pythagorean_identity() {
    let samples = 64usize;
    for i in 0..samples {
        let p = i as f32 / samples as f32;
        let s = sin_turns_core(p);
        let c = cos_turns_core(p);
        assert!((s * s + c * c - 1.0).abs() < 0.01);
    }
}

#[test]
fn soft_clip_is_bounded_and_odd() {
    assert!((soft_clip_core(0.0)).abs() < 1.0e-6);
    assert!((soft_clip_core(1.5) + soft_clip_core(-1.5)).abs() < 1.0e-5);
    assert!(soft_clip_core(10.0) <= 1.0001);
    assert!(soft_clip_core(-10.0) >= -1.0001);
}

#[test]
fn tri_phase_and_quadrature_produce_distinct_stereo_image() {
    let mut cfg = ChorusConfig::default();
    cfg.topology = LfoPhaseTopology::TriPhase120;
    cfg.wet_mix = 1.0;
    cfg.stereo_spread = 1.0;
    let Ok(mut tri) = StereoTriQuadChorus::new(cfg) else {
        assert!(false);
        return;
    };

    cfg.topology = LfoPhaseTopology::Quadrature90;
    let Ok(mut quad) = StereoTriQuadChorus::new(cfg) else {
        assert!(false);
        return;
    };

    let mut diff_energy = 0.0_f32;
    let mut stereo_diff_tri = 0.0_f32;
    for n in 0..2_048usize {
        let x = sin_turns_core(n as f32 * 440.0 / 48_000.0) * 0.5;
        let Ok(ft) = tri.process_sample(x, x) else {
            assert!(false);
            return;
        };
        let Ok(fq) = quad.process_sample(x, x) else {
            assert!(false);
            return;
        };
        diff_energy += (ft.left - fq.left).abs() + (ft.right - fq.right).abs();
        stereo_diff_tri += (ft.left - ft.right).abs();
    }
    assert!(diff_energy > 1.0);
    assert!(stereo_diff_tri > 1.0);
}

#[test]
fn hybrid_topology_and_interpolation_modes_stay_finite() {
    let mut cfg = ChorusConfig::default();
    cfg.topology = LfoPhaseTopology::HybridTriQuad;
    cfg.waveform = LfoWaveform::SoftTriangle;
    cfg.interpolation = DelayInterpolation::Linear;
    cfg.feedback = 0.7;
    cfg.cross_feedback = 0.4;
    let Ok(mut chorus) = StereoTriQuadChorus::new(cfg) else {
        assert!(false);
        return;
    };

    for n in 0..1_024usize {
        let x = sin_turns_core(n as f32 * 220.0 / 48_000.0) * 0.7;
        let Ok(frame) = chorus.process_sample(x, -x) else {
            assert!(false);
            return;
        };
        assert!(frame.left.is_finite());
        assert!(frame.right.is_finite());
        assert!(frame.left.abs() < 2.0);
        assert!(frame.right.abs() < 2.0);
    }

    let snap = chorus.snapshot_lfo();
    assert!(snap.base_phase_rad.is_finite());
    assert!(snap.effective_delay_l_ms > 0.0);
    assert!(snap.effective_delay_r_ms > 0.0);
}

#[test]
fn low_cut_feedback_attenuates_dc_accumulation() {
    let mut cfg = ChorusConfig::default();
    cfg.low_cut_hz = 400.0;
    cfg.feedback = 0.8;
    cfg.wet_mix = 1.0;
    let Ok(mut chorus) = StereoTriQuadChorus::new(cfg) else {
        assert!(false);
        return;
    };

    for _ in 0..6_000usize {
        let Ok(frame) = chorus.process_sample(0.25, 0.25) else {
            assert!(false);
            return;
        };
        assert!(frame.left.is_finite());
        assert!(frame.right.is_finite());
        assert!(frame.left.abs() < 1.5);
    }
    let diag = chorus.diagnostics();
    assert_eq!(diag.processed_frames, 6_000);
    assert!(diag.low_cut_rms_sq <= diag.feedback_rms_sq + 0.05);
}

#[test]
fn process_block_rejects_mismatched_lengths_and_nan() {
    let Ok(mut chorus) = StereoTriQuadChorus::new(ChorusConfig::default()) else {
        assert!(false);
        return;
    };

    let mut l = [0.1_f32; 8];
    let mut r = [0.1_f32; 7];
    assert_eq!(
        chorus.process_block(&mut l, &mut r),
        Err(ChorusError::ChannelLengthMismatch)
    );
    assert_eq!(
        chorus.process_sample(f32::INFINITY, 0.0),
        Err(ChorusError::InvalidFrameValue)
    );

    let mut l_ok = [0.2_f32; 64];
    let mut r_ok = [0.2_f32; 64];
    assert!(chorus.process_block(&mut l_ok, &mut r_ok).is_ok());
    chorus.reset();
    assert_eq!(chorus.diagnostics().processed_frames, 0);
}
