use super::{
    CrossingDirection, FeedbackPolarity, LfoWaveform, QuadratureLfo, ThroughZeroAlignment,
    ThroughZeroFlanger, ThroughZeroFlangerError, ThroughZeroFlangerParams,
};

fn build_flanger(params: ThroughZeroFlangerParams) -> ThroughZeroFlanger {
    match ThroughZeroFlanger::new(params) {
        Ok(f) => f,
        Err(e) => {
            assert!(false, "初始化失败: {}", e.message_zh());
            loop {}
        }
    }
}

#[test]
fn default_params_are_valid_and_messages_are_chinese() {
    let params = ThroughZeroFlangerParams::default();
    assert_eq!(params.validate(), Ok(()));

    let all_errors = [
        ThroughZeroFlangerError::InvalidSampleRate,
        ThroughZeroFlangerError::InvalidReferenceDelay,
        ThroughZeroFlangerError::InvalidModDepth,
        ThroughZeroFlangerError::InvalidLfoRate,
        ThroughZeroFlangerError::InvalidFeedback,
        ThroughZeroFlangerError::InvalidFeedbackDamp,
        ThroughZeroFlangerError::InvalidMix,
        ThroughZeroFlangerError::InvalidStereoPhase,
        ThroughZeroFlangerError::InvalidChannelLayout,
        ThroughZeroFlangerError::NonFiniteInput,
        ThroughZeroFlangerError::DelayCapacityExceeded,
    ];
    for err in all_errors {
        let msg = err.message_zh();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
}

#[test]
fn parameter_validation_rejects_out_of_range_values() {
    let base = ThroughZeroFlangerParams::default();

    let mut p = base;
    p.sample_rate_hz = 100.0;
    assert_eq!(
        p.validate(),
        Err(ThroughZeroFlangerError::InvalidSampleRate)
    );

    p = base;
    p.reference_delay_ms = 0.05;
    assert_eq!(
        p.validate(),
        Err(ThroughZeroFlangerError::InvalidReferenceDelay)
    );

    p = base;
    p.mod_depth_ms = -0.1;
    assert_eq!(p.validate(), Err(ThroughZeroFlangerError::InvalidModDepth));

    p = base;
    p.lfo_rate_hz = 50.0;
    assert_eq!(p.validate(), Err(ThroughZeroFlangerError::InvalidLfoRate));

    p = base;
    p.feedback = 0.99;
    assert_eq!(p.validate(), Err(ThroughZeroFlangerError::InvalidFeedback));

    p = base;
    p.feedback_damp = 1.2;
    assert_eq!(
        p.validate(),
        Err(ThroughZeroFlangerError::InvalidFeedbackDamp)
    );

    p = base;
    p.wet_mix = 1.5;
    assert_eq!(p.validate(), Err(ThroughZeroFlangerError::InvalidMix));

    p = base;
    p.stereo_phase_deg = 400.0;
    assert_eq!(
        p.validate(),
        Err(ThroughZeroFlangerError::InvalidStereoPhase)
    );

    p = base;
    p.sample_rate_hz = 192_000.0;
    p.reference_delay_ms = 10.0;
    p.mod_depth_ms = 10.0;
    assert_eq!(
        p.validate(),
        Err(ThroughZeroFlangerError::DelayCapacityExceeded)
    );
}

#[test]
fn exact_reference_alignment_cancels_when_wet_inverted_at_zero_depth() {
    let params = ThroughZeroFlangerParams {
        sample_rate_hz: 48_000.0,
        reference_delay_ms: 2.0,
        mod_depth_ms: 0.0,
        lfo_rate_hz: 0.5,
        feedback: 0.0,
        feedback_damp: 0.0,
        wet_mix: 0.5,
        through_zero_invert_wet: true,
        alignment: ThroughZeroAlignment::ExactReference,
        ..ThroughZeroFlangerParams::default()
    };
    let mut flanger = build_flanger(params);
    assert_eq!(flanger.latency_samples(), 96);

    let mut max_abs = 0.0_f32;
    for i in 0..512 {
        let sample = if i == 0 {
            1.0
        } else {
            ((i as f32) * 0.13) * 0.25
        };
        let (out_l, out_r) =
            flanger.process_sample(sample.clamp(-1.0, 1.0), sample.clamp(-1.0, 1.0));
        if out_l.abs() > max_abs {
            max_abs = out_l.abs();
        }
        if out_r.abs() > max_abs {
            max_abs = out_r.abs();
        }
    }
    assert!(max_abs < 1.0e-6);
}

#[test]
fn reference_impulse_arrives_at_exact_latency() {
    let params = ThroughZeroFlangerParams {
        sample_rate_hz: 48_000.0,
        reference_delay_ms: 1.5,
        mod_depth_ms: 0.0,
        feedback: 0.0,
        wet_mix: 0.0,
        ..ThroughZeroFlangerParams::default()
    };
    let mut flanger = build_flanger(params);
    let latency = flanger.latency_samples();
    assert_eq!(latency, 72);

    let mut peak_idx = 0usize;
    let mut peak_val = 0.0_f32;
    for i in 0..200 {
        let x = if i == 0 { 1.0 } else { 0.0 };
        let (out_l, out_r) = flanger.process_sample(x, -x);
        if out_l.abs() > peak_val {
            peak_val = out_l.abs();
            peak_idx = i;
        }
        if i == latency {
            assert!((out_r + 1.0).abs() < 1.0e-6);
        }
    }
    assert_eq!(peak_idx, latency);
    assert!((peak_val - 1.0).abs() < 1.0e-6);
}

#[test]
fn quadrature_stereo_lfo_is_orthogonal() {
    let sample_rate = 48_000.0;
    let rate = 10.0;
    let total = (sample_rate / rate) as usize;
    let mut lfo = match QuadratureLfo::new(sample_rate, rate, 90.0, LfoWaveform::Sine) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "LFO 初始化失败: {}", e.message_zh());
            return;
        }
    };

    let mut dot = 0.0_f32;
    let mut max_radius_err = 0.0_f32;
    for _ in 0..total {
        let (l, r) = lfo.step();
        dot += l * r;
        let radius_err = (l * l + r * r - 1.0).abs();
        if radius_err > max_radius_err {
            max_radius_err = radius_err;
        }
    }
    assert!(dot.abs() / (total as f32) < 1.0e-3);
    assert!(max_radius_err < 1.0e-3);
}

#[test]
fn triangle_lfo_stays_within_unit_bounds() {
    let mut lfo = match QuadratureLfo::new(48_000.0, 5.0, 90.0, LfoWaveform::Triangle) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "LFO 初始化失败: {}", e.message_zh());
            return;
        }
    };
    let mut min_v = 1.0_f32;
    let mut max_v = -1.0_f32;
    for _ in 0..9600 {
        let (l, r) = lfo.step();
        assert!((-1.0001..=1.0001).contains(&l));
        assert!((-1.0001..=1.0001).contains(&r));
        if l < min_v {
            min_v = l;
        }
        if l > max_v {
            max_v = l;
        }
    }
    assert!(min_v < -0.99);
    assert!(max_v > 0.99);
}

#[test]
fn through_zero_sweep_detects_crossings_in_both_directions() {
    let params = ThroughZeroFlangerParams {
        sample_rate_hz: 48_000.0,
        reference_delay_ms: 2.0,
        mod_depth_ms: 1.5,
        lfo_rate_hz: 10.0,
        stereo_phase_deg: 90.0,
        ..ThroughZeroFlangerParams::default()
    };
    let mut flanger = build_flanger(params);
    let mut saw_pos_to_neg = false;
    let mut saw_neg_to_pos = false;
    let mut min_rel = 0.0_f32;
    let mut max_rel = 0.0_f32;

    for _ in 0..5000 {
        let _ = flanger.process_sample(0.0, 0.0);
        let info = flanger.last_frame_info();
        if info.crossing_left == CrossingDirection::PositiveToNegative {
            saw_pos_to_neg = true;
        }
        if info.crossing_left == CrossingDirection::NegativeToPositive {
            saw_neg_to_pos = true;
        }
        if info.relative_delay_left_samples < min_rel {
            min_rel = info.relative_delay_left_samples;
        }
        if info.relative_delay_left_samples > max_rel {
            max_rel = info.relative_delay_left_samples;
        }
    }
    assert!(saw_pos_to_neg);
    assert!(saw_neg_to_pos);
    assert!(min_rel < -50.0);
    assert!(max_rel > 50.0);
    assert!(flanger.last_frame_info().zero_crossings_left >= 2);
    assert!(flanger.last_frame_info().zero_crossings_right >= 2);

    flanger.reset_crossing_counters();
    assert_eq!(flanger.last_frame_info().zero_crossings_left, 0);
}

#[test]
fn positive_and_negative_feedback_produce_opposite_echo_polarity() {
    let base = ThroughZeroFlangerParams {
        sample_rate_hz: 48_000.0,
        reference_delay_ms: 0.5,
        mod_depth_ms: 0.0,
        feedback: 0.7,
        feedback_damp: 0.0,
        wet_mix: 1.0,
        through_zero_invert_wet: false,
        ..ThroughZeroFlangerParams::default()
    };

    let mut pos_params = base;
    pos_params.feedback_polarity = FeedbackPolarity::Positive;
    let mut pos_flanger = build_flanger(pos_params);

    let mut neg_params = base;
    neg_params.feedback_polarity = FeedbackPolarity::Negative;
    let mut neg_flanger = build_flanger(neg_params);

    let d = 24usize;
    let mut pos_echo2 = 0.0_f32;
    let mut neg_echo2 = 0.0_f32;
    for i in 0..80 {
        let x = if i == 0 { 0.4 } else { 0.0 };
        let (pl, _) = pos_flanger.process_sample(x, x);
        let (nl, _) = neg_flanger.process_sample(x, x);
        if i == 2 * d + 1 {
            pos_echo2 = pl;
            neg_echo2 = nl;
        }
    }
    assert!(pos_echo2 > 0.1);
    assert!(neg_echo2 < -0.1);
    assert!((pos_echo2 + neg_echo2).abs() < 1.0e-5);
}

#[test]
fn extreme_feedback_remains_finite_and_bounded() {
    let params = ThroughZeroFlangerParams {
        sample_rate_hz: 48_000.0,
        reference_delay_ms: 1.0,
        mod_depth_ms: 0.9,
        lfo_rate_hz: 2.0,
        feedback: 0.95,
        feedback_polarity: FeedbackPolarity::Positive,
        feedback_damp: 0.1,
        wet_mix: 0.8,
        ..ThroughZeroFlangerParams::default()
    };
    let mut flanger = build_flanger(params);
    for i in 0..20_000 {
        let x = if i % 64 == 0 { 0.9 } else { -0.1 };
        let (l, r) = flanger.process_sample(x, -x);
        assert!(l.is_finite());
        assert!(r.is_finite());
        assert!(l.abs() <= 2.0);
        assert!(r.abs() <= 2.0);
    }
}

#[test]
fn feedback_damping_attenuates_high_frequency_feedback_energy() {
    let make = |damp: f32| ThroughZeroFlangerParams {
        sample_rate_hz: 48_000.0,
        reference_delay_ms: 0.5,
        mod_depth_ms: 0.0,
        feedback: 0.85,
        feedback_polarity: FeedbackPolarity::Positive,
        feedback_damp: damp,
        wet_mix: 1.0,
        ..ThroughZeroFlangerParams::default()
    };
    let mut undamped = build_flanger(make(0.0));
    let mut damped = build_flanger(make(0.8));

    let mut e_undamped = 0.0_f32;
    let mut e_damped = 0.0_f32;
    for i in 0..256 {
        let x = if i < 64 {
            if i % 2 == 0 { 0.3 } else { -0.3 }
        } else {
            0.0
        };
        let (ul, _) = undamped.process_sample(x, x);
        let (dl, _) = damped.process_sample(x, x);
        if i >= 120 {
            e_undamped += ul * ul;
            e_damped += dl * dl;
        }
    }
    assert!(e_damped < e_undamped);
}

#[test]
fn checked_processing_and_block_layout_errors() {
    let mut flanger = build_flanger(ThroughZeroFlangerParams::default());
    assert_eq!(
        flanger.process_sample_checked(f32::NAN, 0.0),
        Err(ThroughZeroFlangerError::NonFiniteInput)
    );
    assert_eq!(
        flanger.process_sample_checked(0.0, f32::INFINITY),
        Err(ThroughZeroFlangerError::NonFiniteInput)
    );
    let mut left = [0.0_f32; 4];
    let mut right = [0.0_f32; 3];
    assert_eq!(
        flanger.process_stereo_block(&mut left, &mut right),
        Err(ThroughZeroFlangerError::InvalidChannelLayout)
    );
}

#[test]
fn reset_and_set_params_preserve_determinism() {
    let params = ThroughZeroFlangerParams::default();
    let mut flanger = build_flanger(params);
    let mut first_l = [0.0_f32; 64];
    let mut first_r = [0.0_f32; 64];
    for i in 0..64 {
        first_l[i] = if i == 0 { 0.7 } else { 0.0 };
        first_r[i] = if i == 0 { -0.7 } else { 0.0 };
    }
    assert_eq!(
        flanger.process_stereo_block(&mut first_l, &mut first_r),
        Ok(())
    );

    let mut bad = params;
    bad.feedback = 2.0;
    assert_eq!(
        flanger.set_params(bad),
        Err(ThroughZeroFlangerError::InvalidFeedback)
    );
    assert_eq!(flanger.params(), params);

    flanger.reset();
    let mut second_l = [0.0_f32; 64];
    let mut second_r = [0.0_f32; 64];
    second_l[0] = 0.7;
    second_r[0] = -0.7;
    assert_eq!(
        flanger.process_stereo_block(&mut second_l, &mut second_r),
        Ok(())
    );
    assert_eq!(first_l, second_l);
    assert_eq!(first_r, second_r);
    assert!(flanger.read_probe_hermite_left(10.5).is_finite());
}
