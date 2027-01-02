use super::{
    FeedbackTopology, FlangerPolarity, LfoShape, ThroughZeroConfig, ThroughZeroFlangerDsp, TzfError,
};

fn build_dsp(sample_rate_hz: f32, cfg: ThroughZeroConfig) -> ThroughZeroFlangerDsp {
    match ThroughZeroFlangerDsp::with_config(sample_rate_hz, cfg) {
        Ok(dsp) => dsp,
        Err(err) => {
            assert!(false, "初始化失败: {}", err.label_zh());
            loop {}
        }
    }
}

#[test]
fn validates_config_boundaries_and_zh_labels() {
    let base = ThroughZeroConfig::default();

    assert_eq!(
        ThroughZeroFlangerDsp::with_config(4000.0, base).err(),
        Some(TzfError::InvalidSampleRate)
    );
    assert_eq!(
        ThroughZeroFlangerDsp::with_config(
            48000.0,
            ThroughZeroConfig {
                rate_hz: 0.0,
                ..base
            }
        )
        .err(),
        Some(TzfError::InvalidLfoRate)
    );
    assert_eq!(
        ThroughZeroFlangerDsp::with_config(
            48000.0,
            ThroughZeroConfig {
                feedback: 0.99,
                ..base
            }
        )
        .err(),
        Some(TzfError::InvalidFeedback)
    );
    assert_eq!(
        ThroughZeroFlangerDsp::with_config(48000.0, ThroughZeroConfig { mix: 1.5, ..base }).err(),
        Some(TzfError::InvalidMix)
    );
    assert_eq!(
        ThroughZeroFlangerDsp::with_config(
            48000.0,
            ThroughZeroConfig {
                depth_ratio: -0.1,
                ..base
            }
        )
        .err(),
        Some(TzfError::InvalidDepthRatio)
    );
    assert_eq!(
        ThroughZeroFlangerDsp::with_config(
            48000.0,
            ThroughZeroConfig {
                damping: 1.2,
                ..base
            }
        )
        .err(),
        Some(TzfError::InvalidDamping)
    );
    assert_eq!(
        ThroughZeroFlangerDsp::with_config(
            48000.0,
            ThroughZeroConfig {
                stereo_phase_deg: 200.0,
                ..base
            }
        )
        .err(),
        Some(TzfError::InvalidStereoPhaseDeg)
    );
    assert!(TzfError::InvalidFeedback.label_zh().contains("反馈"));
    assert!(LfoShape::LogSwept.label_zh().contains("对数"));
    assert!(FlangerPolarity::Subtractive.label_zh().contains("抵消"));
    assert!(FeedbackTopology::CrossFeedback.label_zh().contains("交叉"));
}

#[test]
fn subtractive_through_zero_cancels_identically() {
    let cfg = ThroughZeroConfig {
        rate_hz: 0.5,
        base_delay_ms: 4.0,
        depth_ratio: 1.0,
        feedback: 0.0,
        damping: 0.0,
        mix: 1.0,
        stereo_phase_deg: 0.0,
        shape: LfoShape::Sine,
        polarity: FlangerPolarity::Subtractive,
        feedback_topology: FeedbackTopology::Standard,
        output_gain: 1.0,
        bypassed: false,
    };
    let mut dsp = build_dsp(48000.0, cfg);
    assert!(dsp.set_manual_offset_samples(Some(0.0)).is_ok());

    let mut max_residual: f32 = 0.0;
    for i in 0..512 {
        let phase = (i as f32) * 0.13;
        let x = (phase * 0.5).sin() * 0.6;
        let (out_l, out_r) = dsp.process_sample(x, x);
        if i > 220 {
            max_residual = max_residual.max(out_l.abs()).max(out_r.abs());
        }
    }
    assert!(max_residual < 1.0e-5, "过零抵消残差过大: {max_residual}");
    assert!(dsp.telemetry().at_zero_zone_left);
    assert!(dsp.telemetry().at_zero_zone_right);
}

#[test]
fn additive_through_zero_reinforces_signal() {
    let cfg = ThroughZeroConfig {
        rate_hz: 0.5,
        base_delay_ms: 4.0,
        depth_ratio: 1.0,
        feedback: 0.0,
        damping: 0.0,
        mix: 1.0,
        stereo_phase_deg: 0.0,
        shape: LfoShape::Sine,
        polarity: FlangerPolarity::Additive,
        feedback_topology: FeedbackTopology::Standard,
        output_gain: 1.0,
        bypassed: false,
    };
    let mut dsp = build_dsp(48000.0, cfg);
    assert!(dsp.set_manual_offset_samples(Some(0.0)).is_ok());

    let mut out_l = 0.0;
    let mut out_r = 0.0;
    for _ in 0..320 {
        let pair = dsp.process_sample(0.5, -0.35);
        out_l = pair.0;
        out_r = pair.1;
    }
    assert!((out_l - 0.5).abs() < 1.0e-4);
    assert!((out_r - (-0.35)).abs() < 1.0e-4);
}

#[test]
fn lfo_sweeps_through_zero_and_counts_crossings() {
    let cfg = ThroughZeroConfig {
        rate_hz: 2.0,
        base_delay_ms: 4.0,
        depth_ratio: 0.9,
        feedback: 0.35,
        damping: 0.2,
        mix: 1.0,
        stereo_phase_deg: 90.0,
        shape: LfoShape::Sine,
        polarity: FlangerPolarity::Subtractive,
        feedback_topology: FeedbackTopology::Standard,
        output_gain: 1.0,
        bypassed: false,
    };
    let mut dsp = build_dsp(48000.0, cfg);

    let mut saw_neg = false;
    let mut saw_pos = false;
    for i in 0..48000 {
        let x = ((i as f32) * 0.05).sin() * 0.25;
        let (out_l, out_r) = dsp.process_sample(x, x);
        assert!(out_l.is_finite() && out_r.is_finite());
        let d = dsp.telemetry().delta_left_samples;
        if d < -10.0 {
            saw_neg = true;
        }
        if d > 10.0 {
            saw_pos = true;
        }
    }
    assert!(saw_neg && saw_pos);
    assert!(dsp.telemetry().zero_crossings_left >= 3);
    assert!(dsp.telemetry().zero_crossings_right >= 3);
}

#[test]
fn high_feedback_comb_filter_stays_bounded_with_all_topologies() {
    let topologies = [
        FeedbackTopology::Standard,
        FeedbackTopology::Inverted,
        FeedbackTopology::CrossFeedback,
    ];
    for topo in topologies {
        let cfg = ThroughZeroConfig {
            rate_hz: 0.75,
            base_delay_ms: 3.0,
            depth_ratio: 0.8,
            feedback: 0.94,
            damping: 0.15,
            mix: 1.0,
            stereo_phase_deg: 120.0,
            shape: LfoShape::Triangle,
            polarity: FlangerPolarity::Subtractive,
            feedback_topology: topo,
            output_gain: 1.0,
            bypassed: false,
        };
        let mut dsp = build_dsp(48000.0, cfg);
        for i in 0..4096 {
            let imp = if i == 0 {
                1.0
            } else {
                0.2 * ((i as f32) * 0.09).sin()
            };
            let (out_l, out_r) = dsp.process_sample(imp, -imp);
            assert!(out_l.is_finite() && out_r.is_finite());
            assert!(out_l.abs() <= 1.2 && out_r.abs() <= 1.2);
        }
    }
}

#[test]
fn block_processing_and_nan_sanitization() {
    let mut dsp = build_dsp(48000.0, ThroughZeroConfig::default());
    let mut left = [f32::NAN, f32::INFINITY, -f32::INFINITY, 0.25];
    let mut right = [0.1, -0.2, 0.3, 0.4];
    assert!(dsp.process_block(&mut left, &mut right).is_ok());
    for s in left.iter().chain(right.iter()) {
        assert!(s.is_finite());
    }
    let mut short_r = [0.0; 2];
    assert_eq!(
        dsp.process_block(&mut left, &mut short_r).err(),
        Some(TzfError::BufferLengthMismatch)
    );
}
