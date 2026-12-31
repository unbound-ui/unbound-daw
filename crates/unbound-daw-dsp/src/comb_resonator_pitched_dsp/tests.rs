use super::*;

#[test]
fn midi_note_to_hz_matches_a4_and_octaves() {
    let a4 = match midi_note_to_hz(69.0) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let a3 = match midi_note_to_hz(57.0) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let a5 = match midi_note_to_hz(81.0) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!((a4 - 440.0).abs() < 0.05);
    assert!((a3 - 220.0).abs() < 0.05);
    assert!((a5 - 880.0).abs() < 0.1);
}

#[test]
fn rejects_invalid_parameters_with_chinese_messages() {
    assert_eq!(
        midi_note_to_hz(-1.0),
        Err(CombResonatorError::InvalidMidiNote)
    );
    assert_eq!(
        estimate_fundamental_delay_samples(100.0, 220.0),
        Err(CombResonatorError::InvalidSampleRate)
    );
    assert_eq!(
        estimate_fundamental_delay_samples(48000.0, 5.0),
        Err(CombResonatorError::InvalidPitchHz)
    );
    let mut bad = CombResonatorParams::default();
    bad.feedback = 1.0;
    assert_eq!(bad.validate(), Err(CombResonatorError::InvalidFeedback));
    assert!(!CombResonatorError::InvalidFeedback.message().is_ascii());
    assert!(!CombResonatorError::DelayOutOfRange.message().is_ascii());
    assert!(
        !CombResonatorError::BufferLengthMismatch
            .message()
            .is_ascii()
    );
}

#[test]
fn impulse_resonates_at_pitched_period_positive_and_negative() {
    let sample_rate = 48000.0;
    let pitch_hz = 480.0;
    let period = 100usize;
    let mut pos_params = CombResonatorParams::default();
    pos_params.pitch_hz = pitch_hz;
    pos_params.feedback = 0.85;
    pos_params.damping = 0.0;
    pos_params.mix = 1.0;
    pos_params.polarity = CombPolarity::Positive;

    let mut pos = match DefaultPitchedCombResonator::new(sample_rate, pos_params) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut neg_params = pos_params;
    neg_params.polarity = CombPolarity::Negative;
    let mut neg = match DefaultPitchedCombResonator::new(sample_rate, neg_params) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut pos_buf = [0.0f32; 256];
    let mut neg_buf = [0.0f32; 256];
    pos_buf[0] = 1.0;
    neg_buf[0] = 1.0;
    pos.process_mono_in_place(&mut pos_buf);
    neg.process_mono_in_place(&mut neg_buf);

    assert!(pos_buf[period] > 0.7);
    assert!(pos_buf[period * 2] > 0.5);
    assert!(neg_buf[period] > 0.7);
    assert!(neg_buf[period * 2] < -0.5);
}

#[test]
fn damping_attenuates_feedback_energy_over_time() {
    let mut bright_params = CombResonatorParams::default();
    bright_params.pitch_hz = 440.0;
    bright_params.feedback = 0.9;
    bright_params.damping = 0.05;
    bright_params.mix = 1.0;

    let mut dark_params = bright_params;
    dark_params.damping = 0.85;

    let mut bright = match DefaultPitchedCombResonator::new(48000.0, bright_params) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut dark = match DefaultPitchedCombResonator::new(48000.0, dark_params) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut bright_buf = [0.0f32; 1024];
    let mut dark_buf = [0.0f32; 1024];
    bright_buf[0] = 1.0;
    dark_buf[0] = 1.0;
    bright.process_mono_in_place(&mut bright_buf);
    dark.process_mono_in_place(&mut dark_buf);

    let mut bright_energy = 0.0f32;
    let mut dark_energy = 0.0f32;
    for i in 512..1024 {
        bright_energy += bright_buf[i] * bright_buf[i];
        dark_energy += dark_buf[i] * dark_buf[i];
    }
    assert!(dark_energy < bright_energy);
}

#[test]
fn dry_only_mix_passes_through_input_exactly() {
    let mut params = CombResonatorParams::default();
    params.mix = 0.0;
    params.output_gain = 1.0;
    let mut res = match DefaultPitchedCombResonator::new(48000.0, params) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let input_l = [0.25f32, -0.5, 0.75, 0.0];
    let input_r = [-0.1f32, 0.2, -0.3, 0.4];
    let mut out_l = [0.0f32; 4];
    let mut out_r = [0.0f32; 4];
    let res_ok = res.process_block(&input_l, &input_r, &mut out_l, &mut out_r);
    assert_eq!(res_ok, Ok(()));
    assert_eq!(out_l, input_l);
    assert_eq!(out_r, input_r);
}

#[test]
fn stereo_spread_offsets_channel_delays_and_preserves_finite_output() {
    let mut params = CombResonatorParams::default();
    params.pitch_hz = 220.0;
    params.stereo_spread = 0.8;
    params.feedback = 0.8;
    params.drive = 1.5;
    params.mix = 1.0;
    let mut res = match DefaultPitchedCombResonator::new(48000.0, params) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut l = [0.0f32; 512];
    let mut r = [0.0f32; 512];
    l[0] = 0.9;
    r[0] = 0.9;
    assert_eq!(res.process_block_in_place(&mut l, &mut r), Ok(()));
    let mut diff_sum = 0.0f32;
    for i in 0..512 {
        assert!(l[i].is_finite());
        assert!(r[i].is_finite());
        diff_sum += (l[i] - r[i]).abs();
    }
    assert!(diff_sum > 0.1);
}

#[test]
fn handles_nan_inf_and_denormal_inputs_cleanly() {
    let params = CombResonatorParams::default();
    let mut res = match DefaultPitchedCombResonator::new(48000.0, params) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let (l1, r1) = res.process_frame(f32::NAN, f32::INFINITY);
    let (l2, r2) = res.process_frame(1.0e-35, -1.0e-35);
    assert_eq!(l1, 0.0);
    assert_eq!(r1, 0.0);
    assert_eq!(l2, 0.0);
    assert_eq!(r2, 0.0);
}

#[test]
fn rt60_helper_and_delay_capacity_guard() {
    let fb_short = match rt60_ms_to_feedback(100.0, 48000.0, 100.0) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let fb_long = match rt60_ms_to_feedback(100.0, 48000.0, 1000.0) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(fb_long > fb_short);
    assert!(fb_long < 0.996);

    let mut params = CombResonatorParams::default();
    params.pitch_hz = 20.0;
    let tiny = PitchedCombResonator::<64>::new(48000.0, params);
    assert!(matches!(tiny, Err(CombResonatorError::DelayOutOfRange)));
}

#[test]
fn linear_and_cubic_interpolation_both_stay_bounded() {
    let mut lin_params = CombResonatorParams::default();
    lin_params.pitch_hz = 330.3;
    lin_params.interpolation = CombInterpolation::Linear;
    lin_params.feedback = 0.85;
    lin_params.mix = 1.0;

    let mut cub_params = lin_params;
    cub_params.interpolation = CombInterpolation::CubicHermite;

    let mut lin = match DefaultPitchedCombResonator::new(44100.0, lin_params) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut cub = match DefaultPitchedCombResonator::new(44100.0, cub_params) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut lin_buf = [0.0f32; 512];
    let mut cub_buf = [0.0f32; 512];
    lin_buf[0] = 1.0;
    cub_buf[0] = 1.0;
    lin.process_mono_in_place(&mut lin_buf);
    cub.process_mono_in_place(&mut cub_buf);

    for i in 0..512 {
        assert!(lin_buf[i].is_finite() && lin_buf[i].abs() <= 4.0);
        assert!(cub_buf[i].is_finite() && cub_buf[i].abs() <= 4.0);
    }
}

#[test]
fn buffer_length_mismatch_and_reset_work() {
    let mut res = match DefaultPitchedCombResonator::new(48000.0, CombResonatorParams::default()) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut a = [1.0f32; 4];
    let mut b = [1.0f32; 3];
    assert_eq!(
        res.process_block_in_place(&mut a, &mut b),
        Err(CombResonatorError::BufferLengthMismatch)
    );
    let _ = res.process_frame(1.0, 1.0);
    res.reset();
    let (l, r) = res.process_frame(0.0, 0.0);
    assert_eq!(l, 0.0);
    assert_eq!(r, 0.0);
}
